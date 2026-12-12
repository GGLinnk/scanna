use pdf_writer::Name;

pub(super) const FIRST_COPY: usize = 2;
pub(super) const JPEG_QUALITY: u8 = 94;
pub(super) const BYTE_BITS: usize = u8::BITS as usize;
pub(super) const HALF: f32 = 0.5;
pub(super) const OCR_FONT: Name<'static> = Name(b"OCR");
pub(super) const COURIER_ADVANCE: f32 = 0.6;
pub(super) const DESCENT: f32 = 0.18;
// Printable, equal-width codes without a space or a control character.
pub(super) const FIRST_CODE: u8 = b'!';
pub(super) const CODES_PER_FONT: usize = (b'~' - FIRST_CODE + 1) as usize;
pub(super) const IMAGE_NAME: Name<'static> = Name(b"Scan");
pub(super) const MAX_PASSWORD_BYTES: usize = 127;
pub(super) const MAX_PASSWORD_INPUT: usize = 4096;
