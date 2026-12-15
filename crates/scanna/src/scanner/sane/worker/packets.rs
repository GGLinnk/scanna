//! The parent consumes only complete, atomically published packets.
//! A partial write stays inside the job directory until the child is reaped.

use super::{
    SanePageLimit, ScannerError,
    defaults::{FRAME, POLL},
};
use crate::scanner::ScanFrame;
use image::{DynamicImage, ImageDecoder, ImageFormat, RgbaImage, codecs::png::PngDecoder};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Instant,
};
use tempfile::NamedTempFile;

fn number(reader: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; size_of::<u32>()];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

pub(super) fn page_name(index: usize) -> String {
    format!("page-{index}")
}

pub(super) fn publish(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<&mut File>) -> io::Result<()>,
) -> io::Result<()> {
    let directory = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut stage = NamedTempFile::new_in(directory)?;
    {
        let mut writer = BufWriter::new(stage.as_file_mut());
        write(&mut writer)?;
        writer.flush()?;
    }
    stage.persist_noclobber(path).map_err(|error| error.error)?;
    Ok(())
}

pub(super) fn send_page(
    path: &Path,
    image: DynamicImage,
    dpi: Option<i32>,
) -> Result<(), ScannerError> {
    publish(path, |writer| {
        writer.write_all(&dpi.unwrap_or_default().to_le_bytes())?;
        image
            .write_to(writer, ImageFormat::Png)
            .map_err(io::Error::other)
    })
    .map_err(ScannerError::Start)
}

pub(super) fn read_page(
    path: &Path,
    limit: SanePageLimit,
    preview: &crate::ScanPreview,
) -> Result<(DynamicImage, Option<i32>), ScannerError> {
    let file = File::open(path).map_err(ScannerError::Start)?;
    let mut reader = BufReader::new(file);
    let dpi = number(&mut reader).map_err(ScannerError::Start)?;
    let dpi = i32::try_from(dpi).ok().filter(|&value| value > 0);
    let decoder = PngDecoder::new(reader).map_err(|_| ScannerError::Raster)?;
    limit.check_bytes(decoder.total_bytes())?;
    preview.check_raster(decoder.dimensions().into(), decoder.total_bytes())?;
    let image = DynamicImage::from_decoder(decoder).map_err(|_| ScannerError::Raster)?;
    Ok((image, dpi))
}

// An incomplete row can take longer than the idle limit without producing a preview.
// Coalesce real input to one empty file per parent poll, independent of the frame slot.
pub(super) fn input_notifier(path: PathBuf) -> impl Fn() {
    let last = Mutex::new(None);
    move || {
        let mut last = last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if last.is_some_and(|time: Instant| time.elapsed() < POLL) {
            return;
        }
        *last = Some(Instant::now());
        // A pending marker already covers this read.
        // Notification failure must not discard a page.
        let _ = File::create_new(&path);
    }
}

// Only one preview needs to wait for the UI, even during long feeder jobs.
pub(super) fn send_frame((frame, extent): ScanFrame) -> io::Result<()> {
    let path = Path::new(FRAME);
    if path.try_exists()? {
        return Ok(());
    }
    publish(path, |writer| {
        for value in [frame.width(), frame.height(), extent[0], extent[1]] {
            writer.write_all(&value.to_le_bytes())?;
        }
        writer.write_all(frame.as_raw())
    })
}

pub(super) fn take_frame(path: &Path) -> Option<ScanFrame> {
    let mut file = File::open(path).ok()?;
    let result = read_frame(&mut file);
    drop(file);
    let _ = fs::remove_file(path);
    result
}

fn read_frame(reader: &mut impl Read) -> Option<ScanFrame> {
    let width = number(reader).ok()?;
    let height = number(reader).ok()?;
    let extent = [number(reader).ok()?, number(reader).ok()?];
    if extent.contains(&0)
        || (width, height) != crate::scanner::acquisition::preview::dimensions(extent[0], extent[1])
    {
        return None;
    }
    let mut frame = RgbaImage::new(width, height);
    reader.read_exact(frame.as_mut()).ok()?;
    Some((frame, extent))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

    #[test]
    fn input_before_a_complete_row_never_publishes_a_frame_or_page() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let path = root.join(super::super::defaults::INPUT);
        let preview = crate::ScanPreview::new(|_| panic!("No complete row"))
            .on_page(|_| panic!("No complete page"))
            .on_input(input_notifier(path.clone()));
        assert!(!path.exists());
        preview.update(|| None);
        for _ in 0..100 {
            preview.note_input();
        }
        assert_eq!(path.metadata().unwrap().len(), 0);
        assert_eq!(root.read_dir().unwrap().count(), 1);
        fs::remove_file(&path).unwrap();
        std::thread::sleep(POLL);
        assert!(!path.exists());
        preview.note_input();
        assert!(path.exists());
    }

    #[test]
    fn packets_keep_sixteen_bit_samples_and_the_negotiated_resolution() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(page_name(0));
        let image = DynamicImage::ImageRgb16(ImageBuffer::from_pixel(12, 9, Rgb([17, 512, 65001])));
        send_page(&path, image.clone(), Some(600)).unwrap();
        let (decoded, dpi) = read_page(
            &path,
            SanePageLimit::DEFAULT,
            &crate::ScanPreview::new(|_| {}),
        )
        .unwrap();
        assert_eq!(dpi, Some(600));
        assert_eq!(decoded, image);
        let limits = crate::PageLimits {
            pixels: 107.try_into().unwrap(),
            ..Default::default()
        };
        let mut preview = crate::ScanPreview::new(|_| {}).with_page_limits(limits);
        preview.begin_transfer();
        let error = read_page(&path, SanePageLimit::DEFAULT, &preview).unwrap_err();
        assert_eq!(
            error.page_size_limit(),
            Some(crate::PageLimitExceeded::Pixels(limits.pixels))
        );
        assert!(send_page(&path, DynamicImage::new_luma8(2, 2), None).is_err());
        assert_eq!(
            read_page(
                &path,
                SanePageLimit::DEFAULT,
                &crate::ScanPreview::new(|_| {})
            )
            .unwrap()
            .0,
            image
        );
    }

    #[test]
    fn a_compact_packet_still_has_to_fit_after_decoding() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(page_name(0));
        let limit = SanePageLimit {
            mebibytes: 1.try_into().unwrap(),
        };
        send_page(&path, DynamicImage::new_luma16(1024, 513), None).unwrap();
        assert!(path.metadata().unwrap().len() < limit.bytes());
        let issue = read_page(&path, limit, &crate::ScanPreview::new(|_| {})).unwrap_err();
        assert_eq!(issue.sane_page_limit(), Some(limit));
        let larger = SanePageLimit {
            mebibytes: 2.try_into().unwrap(),
        };
        assert_eq!(
            read_page(&path, larger, &crate::ScanPreview::new(|_| {}))
                .unwrap()
                .0
                .width(),
            1024
        );
        let mut preview = crate::ScanPreview::new(|_| {}).with_limits(crate::ScanLimits {
            mebibytes: larger.mebibytes,
            ..Default::default()
        });
        preview.begin_transfer();
        preview.record_decoded(limit.bytes()).unwrap();
        let issue = read_page(&path, larger, &preview).unwrap_err();
        assert_eq!(
            issue.scan_limit(),
            Some(crate::ScanLimitExceeded::Decoded(larger.mebibytes))
        );
    }

    #[test]
    fn incomplete_payloads_never_appear_as_completed_pages() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(page_name(0));
        let error = publish(&path, |writer| {
            writer.write_all(b"partial image")?;
            Err(io::ErrorKind::WriteZero.into())
        });
        assert!(error.is_err());
        assert!(directory.path().read_dir().unwrap().next().is_none());
        fs::write(&path, b"damaged").unwrap();
        assert!(
            read_page(
                &path,
                SanePageLimit::DEFAULT,
                &crate::ScanPreview::new(|_| {})
            )
            .is_err()
        );
    }

    #[test]
    fn frame_dimensions_are_checked_before_allocating_the_preview() {
        let mut bytes = Vec::new();
        for n in [2_u32, 1, 2, 1] {
            bytes.extend_from_slice(&n.to_le_bytes());
        }
        let pixels = [0, 40, 255, 255, 10, 128, 45, 255];
        bytes.extend_from_slice(&pixels);
        let (image, extent) = read_frame(&mut bytes.as_slice()).unwrap();
        assert_eq!(extent, [2, 1]);
        assert_eq!(image.as_raw(), &pixels);
        bytes.pop();
        assert!(read_frame(&mut bytes.as_slice()).is_none());
        bytes[..size_of::<u32>()].fill(u8::MAX);
        assert!(read_frame(&mut bytes.as_slice()).is_none());
    }
}
