use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};

use super::{format::encode_jpeg, text};
use crate::document::{DocumentError, LocalOcr, Page, PaperFormat};

const HALF: f32 = 0.5;
const CHANNEL_BITS: i32 = u8::BITS as i32;
const IMAGE_NAME: Name<'static> = Name(b"Scan");

pub(super) fn render(pages: &[Page], ocr: Option<&LocalOcr>) -> Result<Vec<u8>, DocumentError> {
    let mut next = Ref::new(1);
    let catalog = next.bump();
    let page_tree = next.bump();
    let page_refs: Vec<_> = pages.iter().map(|_| next.bump()).collect();
    let mut pdf = Pdf::new();
    let font = ocr.map(|_| {
        let reference = next.bump();
        pdf.type1_font(reference)
            .base_font(Name(b"Courier"))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
        reference
    });
    pdf.catalog(catalog).pages(page_tree);
    pdf.pages(page_tree)
        .kids(page_refs.iter().copied())
        .count(page_refs.len() as i32);

    for (page, page_ref) in pages.iter().zip(page_refs) {
        let image = page.render()?;
        let mut bytes = Vec::new();
        encode_jpeg(&image, &mut bytes)?;
        let image_ref = next.bump();
        let content_ref = next.bump();
        let pixels = [image.width(), image.height()];
        let [width, height] = PaperFormat::Original.pdf_points(pixels, page.dpi());
        let [paper_width, paper_height] = page.paper_format().pdf_points(pixels, page.dpi());
        if [paper_width, paper_height]
            .iter()
            .any(|side| !side.is_finite() || *side <= 0.0 || *side > PaperFormat::MAX_PDF_POINTS)
        {
            return Err(DocumentError::PdfSheetSize);
        }
        let scale = (paper_width / width).min(paper_height / height);
        let (draw_width, draw_height) = (width * scale, height * scale);

        let mut image_object = pdf.image_xobject(image_ref, &bytes);
        image_object.filter(Filter::DctDecode);
        image_object.width(image.width() as i32);
        image_object.height(image.height() as i32);
        image_object.color_space().device_rgb();
        image_object.bits_per_component(CHANNEL_BITS);
        image_object.finish();

        let mut pdf_page = pdf.page(page_ref);
        pdf_page
            .parent(page_tree)
            .media_box(Rect::new(0.0, 0.0, paper_width, paper_height))
            .contents(content_ref);
        let mut resources = pdf_page.resources();
        resources.x_objects().pair(IMAGE_NAME, image_ref);
        if let Some(font) = font {
            resources.fonts().pair(text::FONT, font);
        }
        resources.finish();
        pdf_page.finish();

        let mut content = Content::new();
        content.save_state().transform([
            draw_width,
            0.0,
            0.0,
            draw_height,
            (paper_width - draw_width) * HALF,
            (paper_height - draw_height) * HALF,
        ]);
        content.x_object(IMAGE_NAME).restore_state();
        if let Some(engine) = ocr {
            let layer = engine.read_image(image)?;
            text::write(
                &mut content,
                &layer,
                [
                    (paper_width - draw_width) * HALF,
                    (paper_height - draw_height) * HALF,
                    draw_width,
                    draw_height,
                ],
            );
        }
        pdf.stream(content_ref, &content.finish());
    }
    Ok(pdf.finish())
}
