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
            let (path, first) = {
                let mut streams = self
                    .streams
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if streams.issue.is_some() {
                    return Err(E_ABORT.into());
                }
                (streams.complete(), streams.next_face())
            };
            if let (Some(path), Some(first)) = (path, first) {
                let mut batch = crate::ImportBatch::default();
                let result = super::read_stream(&path, first, &self.preview, true, &mut batch);
                match result {
                    Ok(0) => {
                        // The file may remain locked until Download returns.
                        self.preview.finish_page(|| None);
                    }
                    Ok(count) => {
                        let faces = count + batch.failures.len();
                        self.streams
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .published(batch, faces);
                    }
                    Err(error) => {
                        let mut streams = self
                            .streams
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        streams.issue = Some(error);
                        streams.published(batch, 0);
                        return Err(E_ABORT.into());
                    }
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
        if streams.issue.is_some() {
            return Err(E_ABORT.into());
        }
        let path = streams.next_path();
        let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let mode = STGM_CREATE | STGM_READWRITE | STGM_SHARE_DENY_WRITE;
        // The output name is local to the job and remains alive throughout the call.
        let stream =
            unsafe { SHCreateStreamOnFileEx(PCWSTR(name.as_ptr()), mode.0, 0, true, None) }?;
        streams.begin(path.clone());
        PreviewStream::wrap(&stream, path, self.preview.clone(), self.streams.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::wia::apartment::Apartment;
    use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

    #[test]
    fn a_locked_front_stream_defers_the_back_until_both_can_be_published_in_order() {
        verify_locked_pair(false);
    }

    #[test]
    fn streaming_a_locked_pair_releases_each_decoded_side_without_a_duplicate() {
        verify_locked_pair(true);
    }

    fn verify_locked_pair(streaming: bool) {
        use std::os::windows::fs::OpenOptionsExt;
        let _apartment = Apartment::initialize().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let streams = Arc::new(Mutex::new(Streams::new(directory.path().to_owned())));
        let (send, receive) = std::sync::mpsc::channel();
        let mut preview = ScanPreview::new(|_| {}).on_page(move |page| {
            send.send(page.dimensions()).unwrap();
        });
        preview.duplex_back = Some(crate::DuplexBack::Rotate180);
        let (pass, owned) = std::sync::mpsc::channel();
        if streaming {
            preview = preview.into_pages(Arc::default(), move |page| pass.send(page).unwrap());
        }
        let callback: IWiaTransferCallback = Callback {
            streams: streams.clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            preview: preview.clone(),
        }
        .into();
        let mut locked = None;
        for width in [3, 5, 7, 9] {
            let path = streams.lock().unwrap().next_path();
            let mut image = RgbImage::new(width, 2);
            image.put_pixel(0, 0, Rgb([width as u8, 0, 0]));
            image.save(&path).unwrap();
            if width == 7 {
                locked = Some(
                    std::fs::OpenOptions::new()
                        .read(true)
                        .share_mode(0)
                        .open(&path)
                        .unwrap(),
                );
            }
            streams.lock().unwrap().begin(path);
            // The input parameters remain alive for the entire synchronous callback.
            unsafe {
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
        }
        assert_eq!(receive.try_iter().collect::<Vec<_>>(), [[3, 2], [5, 2]]);
        drop(locked);
        let (paths, decoded) = {
            let mut streams = streams.lock().unwrap();
            (streams.paths(false), std::mem::take(&mut streams.decoded))
        };
        let (batch, issue) = super::super::collect(paths, decoded, &preview, None);
        assert!(issue.is_none());
        assert!(batch.failures.is_empty());
        assert_eq!(receive.try_iter().collect::<Vec<_>>(), [[7, 2], [9, 2]]);
        let pages = if streaming {
            assert!(batch.pages.is_empty());
            owned.try_iter().collect()
        } else {
            batch.pages
        };
        for (index, page) in pages.iter().enumerate() {
            let image = page.render().unwrap().to_rgb8();
            let marker = if index % 2 == 0 {
                image.get_pixel(0, 0)
            } else {
                image.get_pixel(image.width() - 1, 1)
            };
            assert_eq!(marker.0[0], image.width() as u8);
        }
        assert!(
            pages
                .iter()
                .map(crate::Page::dimensions)
                .eq([[3, 2], [5, 2], [7, 2], [9, 2]])
        );
    }

    #[test]
    fn a_multipage_stream_stops_at_the_same_header_before_or_after_unlock() {
        use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
        use tiff::encoder::{TiffEncoder, colortype};
        let _apartment = Apartment::initialize().unwrap();
        for defer in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let streams = Arc::new(Mutex::new(Streams::new(directory.path().to_owned())));
            let path = streams.lock().unwrap().next_path();
            {
                let mut writer = TiffEncoder::new(std::fs::File::create(&path).unwrap()).unwrap();
                for shade in [40, 80, 120] {
                    writer
                        .write_image::<colortype::Gray8>(8, 6, &[shade; 48])
                        .unwrap();
                }
            }
            let locked = defer.then(|| {
                OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(&path)
                    .unwrap()
            });
            streams.lock().unwrap().begin(path);
            let limit = crate::ScanLimits {
                sides: 1.try_into().unwrap(),
                ..Default::default()
            };
            let (send, receive) = std::sync::mpsc::channel();
            let mut preview = ScanPreview::new(|_| {})
                .with_limits(limit)
                .on_page(move |page| {
                    send.send(page.decoded_bytes()).unwrap();
                });
            preview.begin_transfer();
            let callback: IWiaTransferCallback = Callback {
                streams: streams.clone(),
                cancel: Arc::default(),
                preview: preview.clone(),
            }
            .into();
            // The input parameters remain alive for the synchronous transfer callback.
            let result = unsafe {
                callback.TransferCallback(
                    0,
                    &WiaTransferParams {
                        lMessage: WIA_TRANSFER_MSG_END_OF_STREAM as i32,
                        ..Default::default()
                    },
                )
            };
            if defer {
                result.unwrap();
                assert!(receive.try_recv().is_err());
            } else {
                assert_eq!(result.unwrap_err().code(), E_ABORT);
            }
            drop(locked);
            let (paths, decoded, issue) = {
                let mut state = streams.lock().unwrap();
                (
                    state.paths(false),
                    std::mem::take(&mut state.decoded),
                    state.issue.take(),
                )
            };
            let (report, issue) = super::super::collect(paths, decoded, &preview, issue);
            assert!(report.failures.is_empty());
            assert_eq!(report.pages.len(), 1);
            assert_eq!(receive.try_iter().collect::<Vec<_>>(), [48]);
            assert_eq!(
                issue.unwrap().scan_limit(),
                Some(crate::ScanLimitExceeded::Sides(limit.sides))
            );
        }
    }

    #[test]
    fn preallocation_and_writes_never_exceed_the_input_limit() {
        let _apartment = Apartment::initialize().unwrap();
        for preallocate in [true, false] {
            let directory = tempfile::tempdir().unwrap();
            let streams = Arc::new(Mutex::new(Streams::new(directory.path().to_owned())));
            let limits = crate::PageLimits {
                bytes: 8.try_into().unwrap(),
                ..Default::default()
            };
            let mut preview = ScanPreview::new(|_| {}).with_page_limits(limits);
            preview.begin_transfer();
            let callback: IWiaTransferCallback = Callback {
                streams: streams.clone(),
                cancel: Arc::default(),
                preview,
            }
            .into();
            let name = BSTR::from("page");
            // Both the input and byte count remain live during the synchronous write.
            unsafe {
                let stream = callback.GetNextStream(0, &name, &name).unwrap();
                stream.SetSize(8).unwrap();
                let data = [0u8; 8];
                stream.Write(data.as_ptr().cast(), 8, None).ok().unwrap();
                if preallocate {
                    assert_eq!(stream.SetSize(9).unwrap_err().code(), E_ABORT);
                } else {
                    let mut written = 1;
                    assert_eq!(
                        stream.Write(data.as_ptr().cast(), 1, Some(&mut written)),
                        E_ABORT
                    );
                    assert_eq!(written, 0);
                }
            }
            let state = streams.lock().unwrap();
            assert!(state.paths(false).is_empty());
            assert_eq!(
                state.issue.as_ref().unwrap().page_size_limit(),
                Some(crate::PageLimitExceeded::Input(limits.bytes))
            );
        }
    }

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
