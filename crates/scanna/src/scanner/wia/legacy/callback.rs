use super::defaults::{MAX_PAGE_BYTES, SIDES_PER_SHEET};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use windows::{
    Win32::{
        Devices::ImageAcquisition::{
            IT_MSG_DATA, IT_MSG_NEW_PAGE, IWiaDataCallback, IWiaDataCallback_Impl,
        },
        Foundation::{E_ABORT, E_INVALIDARG, E_OUTOFMEMORY},
    },
    core::{Result, implement},
};

/// A transfer owns at most one sheet with one or two memory bitmaps.
#[derive(Default)]
pub(super) struct Bands {
    pub(super) finished: Vec<Vec<u8>>,
    pub(super) published: usize,
    pub(super) issue: Option<crate::ScannerError>,
    current: Vec<u8>,
}

impl Bands {
    fn write(&mut self, offset: usize, data: &[u8]) -> Result<()> {
        let end = offset
            .checked_add(data.len())
            .filter(|n| *n <= MAX_PAGE_BYTES)
            .ok_or(E_INVALIDARG)?;
        if offset > self.current.len() || self.finished.len() + self.published >= SIDES_PER_SHEET {
            return Err(E_INVALIDARG.into());
        }
        if end > self.current.len() {
            self.current
                .try_reserve(end - self.current.len())
                .map_err(|_| E_OUTOFMEMORY)?;
            self.current.resize(end, 0);
        }
        self.current[offset..end].copy_from_slice(data);
        Ok(())
    }

    pub(super) fn complete(&mut self) {
        if !self.current.is_empty() {
            self.finished.push(std::mem::take(&mut self.current));
        }
    }
}

#[implement(IWiaDataCallback)]
pub(super) struct Callback {
    pub(super) bands: Arc<Mutex<Bands>>,
    pub(super) cancel: Arc<AtomicBool>,
    pub(super) buffer_size: u32,
    pub(super) preview: crate::ScanPreview,
    pub(super) dpi: Option<i32>,
}

impl IWiaDataCallback_Impl for Callback_Impl {
    fn BandedDataCallback(
        &self,
        message: i32,
        _status: i32,
        _percent: i32,
        offset: i32,
        length: i32,
        _reserved: i32,
        _reserved_len: i32,
        buffer: *mut u8,
    ) -> Result<()> {
        let mut bands = self
            .bands
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if bands.issue.is_some() {
            return Err(E_ABORT.into());
        }
        if message as u32 == IT_MSG_NEW_PAGE && !bands.current.is_empty() {
            if self.preview.delivers_pages() {
                // Count this face against the sheet limit before releasing its bytes.
                let bytes = std::mem::take(&mut bands.current);
                bands.published += 1;
                drop(bands);
                if let Err(error) = super::transfer::append(
                    &bytes,
                    self.dpi,
                    &self.preview,
                    &mut crate::ImportBatch::default(),
                ) {
                    self.bands
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .issue = Some(error);
                    return Err(E_ABORT.into());
                }
                return if self.cancel.load(Ordering::Acquire) {
                    Err(E_ABORT.into())
                } else {
                    Ok(())
                };
            }
            bands.complete();
        }
        if self.cancel.load(Ordering::Relaxed) {
            return Err(E_ABORT.into());
        }
        if message as u32 == IT_MSG_DATA && length != 0 {
            if offset < 0 || length < 0 || buffer.is_null() || length as u32 > self.buffer_size {
                return Err(E_INVALIDARG.into());
            }
            // WIA owns this band until the callback returns. Copy only its advertised bytes.
            let data = unsafe { std::slice::from_raw_parts(buffer, length as usize) };
            // Rewritten headers do not add bytes to the stream extent.
            let extent = offset as u64 + length as u64;
            if let Err(error) = self.preview.page_limits().check_input(extent) {
                bands.issue = Some(error.into());
                return Err(E_ABORT.into());
            }
            bands.write(offset as usize, data)?;
            self.preview.note_input();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_completed_front_is_available_before_the_next_legacy_band() {
        let bands = Arc::new(Mutex::new(Bands::default()));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(48, 24)
            .write_to(&mut bytes, image::ImageFormat::Bmp)
            .unwrap();
        let mut bitmap = bytes.into_inner();
        let (output, pages) = std::sync::mpsc::channel();
        let preview = crate::ScanPreview::new(|_| {}).into_pages(Arc::default(), move |page| {
            output.send(page).unwrap();
        });
        let callback: IWiaDataCallback = Callback {
            bands: bands.clone(),
            cancel: Arc::default(),
            buffer_size: bitmap.len() as u32,
            preview,
            dpi: Some(300),
        }
        .into();
        // Both callbacks borrow the buffer only for the duration of the call.
        unsafe {
            callback
                .BandedDataCallback(
                    IT_MSG_DATA as i32,
                    0,
                    0,
                    0,
                    bitmap.len() as i32,
                    0,
                    0,
                    bitmap.as_mut_ptr(),
                )
                .unwrap();
            assert!(pages.try_recv().is_err());
            callback
                .BandedDataCallback(
                    IT_MSG_NEW_PAGE as i32,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                )
                .unwrap();
        }
        let page = pages.try_recv().unwrap();
        assert_eq!(page.dimensions(), [48, 24]);
        assert_eq!(page.dpi(), Some([300., 300.]));
        let bands = bands.lock().unwrap();
        assert_eq!(bands.published, 1);
        assert!(bands.finished.is_empty() && bands.current.is_empty());
    }

    #[test]
    fn a_rewritten_band_fits_and_one_extra_byte_stops_before_copying() {
        let bands = Arc::new(Mutex::new(Bands::default()));
        let limit = crate::PageLimits {
            bytes: 4.try_into().unwrap(),
            ..Default::default()
        };
        let mut preview = crate::ScanPreview::new(|_| {}).with_page_limits(limit);
        preview.begin_transfer();
        let callback: IWiaDataCallback = Callback {
            bands: bands.clone(),
            cancel: Arc::default(),
            buffer_size: 4,
            preview,
            dpi: None,
        }
        .into();
        let write = |offset, data: &mut [u8]| {
            // The input slice stays valid during the callback.
            unsafe {
                callback.BandedDataCallback(
                    IT_MSG_DATA as i32,
                    0,
                    0,
                    offset,
                    data.len() as i32,
                    0,
                    0,
                    data.as_mut_ptr(),
                )
            }
        };
        write(0, &mut [1, 2, 3, 4]).unwrap();
        write(0, &mut [8]).unwrap();
        assert_eq!(write(4, &mut [9]).unwrap_err().code(), E_ABORT);
        let bands = bands.lock().unwrap();
        assert_eq!(bands.current, [8, 2, 3, 4]);
        assert_eq!(
            bands.issue.as_ref().unwrap().page_size_limit(),
            Some(crate::PageLimitExceeded::Input(limit.bytes))
        );
    }

    #[test]
    fn legacy_bands_allow_header_updates_and_keep_only_completed_faces_on_cancel() {
        let bands = Arc::new(Mutex::new(Bands::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        let callback: IWiaDataCallback = Callback {
            bands: bands.clone(),
            cancel: cancel.clone(),
            buffer_size: 64,
            preview: crate::ScanPreview::new(|_| {}),
            dpi: None,
        }
        .into();
        let send = |kind: u32, offset: i32, data: &mut [u8]| {
            // The test buffer stays valid for this synchronous COM call.
            unsafe {
                callback.BandedDataCallback(
                    kind as i32,
                    0,
                    0,
                    offset,
                    data.len() as i32,
                    0,
                    0,
                    data.as_mut_ptr(),
                )
            }
        };
        send(IT_MSG_DATA, 0, &mut [1, 2, 3]).unwrap();
        send(IT_MSG_DATA, 1, &mut [4]).unwrap();
        assert!(send(IT_MSG_DATA, 99, &mut [8]).is_err());
        assert!(send(IT_MSG_DATA, -1, &mut [1]).is_err());
        send(IT_MSG_NEW_PAGE, 0, &mut []).unwrap();
        send(IT_MSG_DATA, 0, &mut [5, 6]).unwrap();
        cancel.store(true, Ordering::Relaxed);
        assert!(send(IT_MSG_DATA, 2, &mut [7]).is_err());
        assert_eq!(bands.lock().unwrap().finished, [vec![1, 4, 3]]);
    }
}
