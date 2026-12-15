use super::{
    callback::{Bands, Callback},
    capabilities, connect, defaults, driver_error,
    mode::Mode,
    properties,
};
use crate::{
    document::{DocumentError, ImportBatch, Page},
    scanner::{
        Acquisition, ScanPreview, ScanRequest, ScannerError,
        wia::{apartment::Apartment, transfer::settings},
    },
};
use image::{DynamicImage, ImageDecoder, codecs::bmp::BmpDecoder};
use std::{
    io::Cursor,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::{
    Win32::{
        Devices::ImageAcquisition::{
            IWiaDataCallback, IWiaDataTransfer, IWiaPropertyStorage, TYMED_CALLBACK,
            WIA_DATA_TRANSFER_INFO, WIA_DPS_DOCUMENT_HANDLING_SELECT, WIA_DPS_PAGES,
            WIA_ERROR_PAPER_EMPTY, WIA_IPA_BUFFER_SIZE, WIA_IPA_TYMED,
        },
        Foundation::ERROR_CANCELLED,
    },
    core::{BSTR, Interface},
};

fn select(storage: &IWiaPropertyStorage, mode: Mode) -> Result<(), ScannerError> {
    if !mode.available(capabilities(storage)) {
        return Err(ScannerError::SourceMissing);
    }
    let id = WIA_DPS_DOCUMENT_HANDLING_SELECT;
    if let Ok(current) = properties::integer(storage, id) {
        let current = current as u32;
        if !mode.matches(current) {
            properties::write_int(storage, id, mode.selection(current) as i32)
                .map_err(driver_error("set the legacy scan source"))?;
            let actual = properties::integer(storage, id)
                .map_err(driver_error("verify the legacy source"))?;
            if !mode.matches(actual as u32) {
                return Err(ScannerError::SourceMissing);
            }
        }
    } else if mode != Mode::Platen {
        return Err(ScannerError::SourceMissing);
    }
    if let Some(sides) = mode.faces_per_sheet()
        && properties::integer(storage, WIA_DPS_PAGES).ok() != Some(sides)
    {
        properties::write_int(storage, WIA_DPS_PAGES, sides)
            .map_err(driver_error("limit the legacy feeder to one sheet"))?;
        if properties::integer(storage, WIA_DPS_PAGES).ok() != Some(sides) {
            return Err(ScannerError::PageLimit);
        }
    }
    Ok(())
}

fn decode(data: &[u8], index: usize, preview: &ScanPreview) -> Result<Page, ScannerError> {
    preview.page_limits().check_input(data.len() as u64)?;
    let name = format!("Scan {index:03}");
    if data.starts_with(b"BM") {
        return Page::from_encoded_checked(data, name, |size| preview.check_size(size));
    }
    let mut decoder =
        BmpDecoder::new_without_file_header(Cursor::new(data)).map_err(DocumentError::Decode)?;
    decoder
        .set_limits(image::Limits::default())
        .map_err(DocumentError::Decode)?;
    preview.check_raster(decoder.dimensions().into(), decoder.total_bytes())?;
    let pixels = DynamicImage::from_decoder(decoder).map_err(DocumentError::Decode)?;
    Ok(Page::from_image(pixels, name)?)
}

pub(super) fn append(
    bytes: &[u8],
    dpi: Option<i32>,
    preview: &ScanPreview,
    batch: &mut ImportBatch,
) -> Result<(), ScannerError> {
    let mut page = decode(bytes, preview.received(batch) + 1, preview)?;
    page.set_dpi(dpi.map(|value| [value as f32; 2]));
    preview.finish_page(|| Some((page.preview(), page.dimensions())));
    preview.accept(batch, page)
}

pub(in crate::scanner::wia) fn acquire(
    request: ScanRequest,
    cancel: Arc<AtomicBool>,
    preview: ScanPreview,
) -> Result<Acquisition, ScannerError> {
    let (mode, path) = Mode::parse(&request.source_id).ok_or(ScannerError::SourceMissing)?;
    request.verify_feed(mode != Mode::Platen, mode == Mode::Duplex)?;
    if request.preview && mode != Mode::Platen {
        return Err(ScannerError::SourceMissing);
    }
    let _apartment = Apartment::initialize()?;
    let root = connect(&request.scanner_id)?;
    let device = root
        .cast()
        .map_err(driver_error("read legacy device properties"))?;
    select(&device, mode)?;
    // The full path was supplied by this device during source enumeration.
    let item = unsafe { root.FindItemByName(0, &BSTR::from(path)) }
        .map_err(driver_error("open the legacy scan source"))?;
    let props = item
        .cast()
        .map_err(driver_error("read legacy scan settings"))?;
    properties::write_int(&props, WIA_IPA_TYMED, TYMED_CALLBACK as i32)
        .map_err(driver_error("configure a legacy banded transfer"))?;
    settings::memory(&props, &request)?;
    let transfer: IWiaDataTransfer = item
        .cast()
        .map_err(driver_error("open the legacy scan stream"))?;
    let buffer_size = properties::integer(&props, WIA_IPA_BUFFER_SIZE)
        .ok()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 0)
        .unwrap_or(defaults::BUFFER_BYTES)
        .min(defaults::MAX_BUFFER_BYTES);
    let mut batch = ImportBatch::default();
    let mut canceled = cancel.load(Ordering::Relaxed);
    let mut issue = None;
    'sheets: while !canceled {
        let bands = Arc::new(Mutex::new(Bands::default()));
        let callback: IWiaDataCallback = Callback {
            bands: bands.clone(),
            cancel: cancel.clone(),
            buffer_size,
            preview: preview.clone(),
            dpi: request.resolution,
        }
        .into();
        let mut info = WIA_DATA_TRANSFER_INFO {
            ulSize: size_of::<WIA_DATA_TRANSFER_INFO>() as u32,
            ulBufferSize: buffer_size,
            ..Default::default()
        };
        // The transfer info and callback live until the synchronous WIA call returns.
        let result = unsafe { transfer.idtGetBandedData(&mut info, &callback) };
        canceled = cancel.load(Ordering::Relaxed)
            || result
                .as_ref()
                .is_err_and(|e| e.code() == ERROR_CANCELLED.to_hresult());
        let (faces, published) = {
            let mut bands = bands
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            issue = bands.issue.take();
            if issue.is_some() {
                canceled = cancel.load(Ordering::Acquire);
            }
            if result.is_ok() && !canceled && issue.is_none() {
                bands.complete();
            }
            (std::mem::take(&mut bands.finished), bands.published)
        };
        let received = faces.len() + published;
        for bytes in faces {
            if let Err(error) = append(&bytes, request.resolution, &preview, &mut batch) {
                issue = Some(error);
                break 'sheets;
            }
        }
        canceled |= cancel.load(Ordering::Relaxed);
        if canceled || issue.is_some() {
            break;
        }
        if let Err(error) = result {
            issue = if error.code() == WIA_ERROR_PAPER_EMPTY {
                (preview.received(&batch) == 0).then_some(ScannerError::FeederEmpty)
            } else {
                Some(driver_error("finish a legacy transfer")(error))
            };
            break;
        }
        if received == 0 {
            issue = Some(ScannerError::EmptyScan);
            break;
        }
        if mode == Mode::Duplex && received == 1 {
            issue = Some(ScannerError::IncompleteDuplex);
            break;
        }
        if mode == Mode::Platen || request.at_limit(preview.received(&batch)) {
            break;
        }
    }
    Ok(Acquisition {
        batch,
        issue,
        canceled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_bitmaps_decode_without_a_file_header() {
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(48, 24)
            .write_to(&mut bytes, image::ImageFormat::Bmp)
            .unwrap();
        let image = bytes.into_inner();
        let mut preview = ScanPreview::new(|_| {});
        preview.begin_transfer();
        let limits = crate::ScanLimits::current();
        preview
            .record_decoded(limits.bytes() - 48 * 24 * 3)
            .unwrap();
        for data in [&image[..], &image[14..]] {
            assert_eq!(decode(data, 1, &preview).unwrap().dimensions(), [48, 24]);
        }
        assert!(decode(&image[14..20], 1, &preview).is_err());
        preview.record_decoded(1).unwrap();
        for data in [&image[..], &image[14..]] {
            let failure = decode(data, 1, &preview).err().unwrap();
            assert_eq!(
                failure.scan_limit(),
                Some(crate::ScanLimitExceeded::Decoded(limits.mebibytes))
            );
        }
    }
}
