//! Check actual 64-bit image directory offsets on a local disk with at least 5 GiB free.

use image::{DynamicImage, RgbImage};
use scanna::{ExportFormat, Page};
use std::io::BufReader;
use tiff::decoder::{Decoder, DecodingResult};

#[test]
#[ignore = "Requires 5 GiB of temporary storage and writes a real BigTIFF"]
fn last_page_beyond_four_gibibytes_round_trips() {
    const PAGES: usize = 344;
    const BOUNDARY: u64 = 1 << 32;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("series.tiff");
    // Incompressible pixels force the final directory beyond the classic TIFF limit.
    let mut image = RgbImage::new(2048, 2048);
    getrandom::fill(image.as_mut()).unwrap();
    let page =
        Page::from_image(DynamicImage::ImageRgb8(image.clone()), "Synthetic".into()).unwrap();
    ExportFormat::Tiff
        .write_new(&vec![page; PAGES], &path)
        .unwrap();

    let file = std::fs::File::open(path).unwrap();
    let bytes = file.metadata().unwrap().len();
    assert!(bytes > BOUNDARY);
    let mut decoder = Decoder::new(BufReader::new(file)).unwrap();
    decoder.seek_to_image(PAGES - 1).unwrap();
    let offset = decoder.ifd_pointer().unwrap().0;
    assert!(offset > BOUNDARY);
    assert!(!decoder.more_images());
    assert_eq!(decoder.dimensions().unwrap(), image.dimensions());
    let DecodingResult::U8(data) = decoder.read_image().unwrap() else {
        panic!("Expected 8-bit RGB output");
    };
    assert!(data == image.into_raw());
    println!("Verified {PAGES} pages in {bytes} bytes with final directory at {offset}.");
}
