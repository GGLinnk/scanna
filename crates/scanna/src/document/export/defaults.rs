use pdf_writer::Name;

pub(super) const JPEG_QUALITY: u8 = 94;
pub(super) const BYTE_BITS: usize = u8::BITS as usize;
pub(super) const HALF: f32 = 0.5;
pub(super) const IMAGE_NAME: Name<'static> = Name(b"Scan");
pub(super) const MAX_PASSWORD_BYTES: usize = 127;
pub(super) const MAX_PASSWORD_INPUT: usize = 4096;
