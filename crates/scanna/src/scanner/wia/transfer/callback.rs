use std::{
    os::windows::ffi::OsStrExt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use windows::{
    Win32::{
        Devices::ImageAcquisition::{
            IWiaTransferCallback, IWiaTransferCallback_Impl, WIA_TRANSFER_MSG_DEVICE_STATUS,
            WIA_TRANSFER_MSG_END_OF_STREAM, WiaTransferParams,
        },
        Foundation::{E_ABORT, S_FALSE},
        System::Com::{IStream, STGM_CREATE, STGM_READWRITE, STGM_SHARE_DENY_WRITE},
        UI::Shell::SHCreateStreamOnFileEx,
    },
    core::{BSTR, PCWSTR, Result, implement},
};

use super::{preview_stream::PreviewStream, progress::Streams};
use crate::scanner::ScanPreview;

#[implement(IWiaTransferCallback)]
pub(super) struct Callback {
    pub(super) streams: Arc<Mutex<Streams>>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) preview: ScanPreview,
}

impl IWiaTransferCallback_Impl for Callback_Impl {
    fn TransferCallback(&self, _flags: i32, params: *const WiaTransferParams) -> Result<()> {
        // WIA supplies the parameters for the duration of this callback.
        let params = unsafe { params.as_ref() };
        if params.is_some_and(|params| params.lMessage == WIA_TRANSFER_MSG_END_OF_STREAM as i32) {
            let path = self
                .streams
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .complete();
            if let Some(path) = path {
                if self.preview.observes_pages() {
                    let batch = crate::document::ImportBatch::from_paths(vec![path.clone()]);
                    if batch.failures.is_empty() && !batch.pages.is_empty() {
                        for page in &batch.pages {
                            self.preview.completed(page);
                        }
                        self.preview.finish_page(|| {
                            batch.pages.last().map(|p| (p.preview(), p.dimensions()))
                        });
                        self.streams
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .decoded
                            .insert(path, batch);
                    } else {
                        // A driver may retain an exclusive file lock until Download returns.
                        self.preview.finish_page(|| None);
                    }
                } else {
                    self.preview.finish_page(|| {
                        let image = image::ImageReader::open(path)
                            .ok()?
                            .with_guessed_format()
                            .ok()?
                            .decode()
                            .ok()?;
                        Some(crate::scanner::acquisition::preview::sample_page(&image))
                    });
                }
            }
        }
        if self.cancel.load(Ordering::Relaxed) {
            return Err(S_FALSE.into());
        }
        if let Some(params) = params
            && params.lMessage == WIA_TRANSFER_MSG_DEVICE_STATUS as i32
        {
            return params.hrErrorStatus.ok();
        }
        Ok(())
    }

    fn GetNextStream(&self, _flags: i32, _name: &BSTR, _full_name: &BSTR) -> Result<IStream> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(E_ABORT.into());
        }
        let mut streams = self
            .streams
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let path = streams.next_path();
        let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let mode = STGM_CREATE | STGM_READWRITE | STGM_SHARE_DENY_WRITE;
        // The output name is local to the job and remains alive throughout the call.
        let stream =
            unsafe { SHCreateStreamOnFileEx(PCWSTR(name.as_ptr()), mode.0, 0, true, None) }?;
        streams.begin(path.clone());
        PreviewStream::wrap(&stream, path, self.preview.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::wia::apartment::Apartment;
    use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

    #[test]
    fn publishes_real_pixels_while_driver_still_owns_preallocated_stream() {
        let _apartment = Apartment::initialize().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        let callback: IWiaTransferCallback = Callback {
            streams: Arc::new(Mutex::new(Streams::new(directory.path().to_owned()))),
            cancel: Arc::new(AtomicBool::new(false)),
            preview: ScanPreview::new(move |image| send.send(image).unwrap()),
        }
        .into();
        let name = BSTR::from("page");
        let image = RgbImage::from_fn(3, 5, |x, y| Rgb([x as u8, y as u8, 201]));
        let mut encoded = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(image)
            .write_to(&mut encoded, ImageFormat::Bmp)
            .unwrap();
        let bytes = encoded.into_inner();
        let offset = u32::from_le_bytes(bytes[10..14].try_into().unwrap()) as usize;
        let band = &bytes[..offset + (bytes.len() - offset) / 5];
        unsafe {
            let stream = callback.GetNextStream(0, &name, &name).unwrap();
            stream.SetSize(bytes.len() as u64).unwrap();
            stream
                .Write(band.as_ptr().cast(), band.len() as u32, None)
                .ok()
                .unwrap();
            let (preview, extent) = receive
                .try_recv()
                .expect("the first scan band is visible before end-of-stream");
            assert_eq!(extent, [3, 5]);
            assert_eq!(preview.get_pixel(2, 4).0, [2, 4, 201, 255]);
            assert_eq!(preview.get_pixel(2, 3).0, [0; 4]);
        }
    }

    #[test]
    fn callback_writes_to_a_local_stream_and_stops_creating_streams_after_cancel() {
        let _apartment = Apartment::initialize().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let streams = Arc::new(Mutex::new(Streams::new(directory.path().to_path_buf())));
        let cancel = Arc::new(AtomicBool::new(false));
        let callback: IWiaTransferCallback = Callback {
            streams: streams.clone(),
            cancel: cancel.clone(),
            preview: ScanPreview::new(|_| {}),
        }
        .into();
        let name = BSTR::from("page");
        let contents = b"scanner stream content";
        // The interface and input buffer remain valid throughout the callbacks.
        unsafe {
            let stream = callback.GetNextStream(0, &name, &name).unwrap();
            let mut written = 0;
            stream
                .Write(
                    contents.as_ptr().cast(),
                    contents.len() as u32,
                    Some(&mut written),
                )
                .ok()
                .unwrap();
            assert_eq!(written as usize, contents.len());
            drop(stream);
            callback
                .TransferCallback(
                    0,
                    &WiaTransferParams {
                        lMessage: WIA_TRANSFER_MSG_END_OF_STREAM as i32,
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        let paths = streams.lock().unwrap().paths(false);
        assert_eq!(paths.len(), 1);
        assert_eq!(std::fs::read(&paths[0]).unwrap(), contents);
        cancel.store(true, Ordering::Relaxed);
        let error = unsafe { callback.GetNextStream(0, &name, &name) }.unwrap_err();
        assert_eq!(error.code(), E_ABORT);
    }
}
