mod samples;

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref};
use samples::Samples;

use super::{
    defaults::{HALF, IMAGE_NAME, OCR_FONT},
    text,
};
use crate::document::{DocumentError, LocalOcr, Page, PaperFormat};

pub(super) fn render(
    pages: &[Page],
    ocr: Option<&LocalOcr>,
    quality: Option<u8>,
) -> Result<Vec<u8>, DocumentError> {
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
        let content_ref = next.bump();
        let pixels = page.dimensions();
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

        let image_ref = next.bump();
        let image = if let Some(original) = page.original_jpeg(quality)? {
            Samples::Jpeg(original).write(&mut pdf, image_ref, pixels);
            None
        } else {
            let rendered = page.render()?;
            Samples::encode(&rendered, page.dpi(), quality)?.write(&mut pdf, image_ref, pixels);
            Some(rendered)
        };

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
        let mut fonts = text::Fonts::default();
        if let Some(engine) = ocr {
            let layer = engine.read_rendered(page, image)?;
            fonts.write(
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
        let mapped = fonts.finish(&mut pdf, &mut next);

        let mut pdf_page = pdf.page(page_ref);
        pdf_page
            .parent(page_tree)
            .media_box(Rect::new(0.0, 0.0, paper_width, paper_height))
            .contents(content_ref);
        let mut resources = pdf_page.resources();
        resources.x_objects().pair(IMAGE_NAME, image_ref);
        if let Some(font) = font {
            let mut names = resources.fonts();
            names.pair(OCR_FONT, font);
            for (name, reference) in mapped {
                names.pair(Name(name.as_bytes()), reference);
            }
        }
        resources.finish();
        pdf_page.finish();
    }
    Ok(pdf.finish())
}
