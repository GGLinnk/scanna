use super::PackageError;
use image::{
    Rgb, RgbImage,
    imageops::{FilterType, resize},
};

pub(super) const ASSETS: [(&str, u32); 3] = [
    (r"Assets\Square44.png", 44),
    (r"Assets\Square150.png", 150),
    (r"Assets\Store.png", 50),
];

const GRID: u32 = 256;
const BLUE: Rgb<u8> = Rgb([24, 78, 159]);
const PAPER: Rgb<u8> = Rgb([255, 255, 255]);
const LIGHT: Rgb<u8> = Rgb([109, 238, 224]);
const BODY: [u32; 4] = [32, 132, 224, 204];
const SLOT: [u32; 4] = [50, 149, 206, 164];
const LED: [u32; 4] = [177, 174, 206, 189];
const PAGE: [u32; 4] = [63, 42, 193, 122];
const TITLE: [u32; 4] = [80, 62, 148, 74];
const LINE: [u32; 4] = [80, 87, 176, 99];

pub(super) fn png(size: u32) -> Result<Vec<u8>, PackageError> {
    let mut art = RgbImage::from_pixel(GRID, GRID, BLUE);
    for ([left, top, right, bottom], color) in [
        (BODY, PAPER),
        (SLOT, BLUE),
        (LED, LIGHT),
        (PAGE, PAPER),
        (TITLE, BLUE),
        (LINE, BLUE),
    ] {
        for y in top..bottom {
            for x in left..right {
                art.put_pixel(x, y, color);
            }
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, size, size);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&resize(&art, size, size, FilterType::Lanczos3))?;
    writer.finish()?;
    Ok(bytes)
}
