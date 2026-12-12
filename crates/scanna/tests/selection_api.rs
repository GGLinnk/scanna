//! Check that a client can handle every page list error independently of grouping.

use scanna::{PageSelection, PageSelectionError};

fn explain(error: PageSelectionError) -> String {
    match error {
        PageSelectionError::InvalidEntry => "number".into(),
        PageSelectionError::Descending => "order".into(),
        PageSelectionError::EmptyDocument => "document".into(),
        PageSelectionError::OutOfBounds { count } => format!("maximum {count}"),
    }
}

#[test]
fn the_page_list_contract_stays_exhaustive_for_existing_clients() {
    assert_eq!(explain("0".parse::<PageSelection>().unwrap_err()), "number");
    assert_eq!(
        explain("3-2".parse::<PageSelection>().unwrap_err()),
        "order"
    );
    let selection: PageSelection = "1, 3-5".parse().unwrap();
    let result = selection.indices(&[]).map(Iterator::count);
    assert_eq!(explain(result.unwrap_err()), "document");
    assert_eq!(
        explain(PageSelectionError::OutOfBounds { count: 4 }),
        "maximum 4"
    );
}

#[test]
fn group_sizes_and_selections_follow_the_pages_and_keep_similar_names_separate() {
    let mut document = scanna::Document::default();
    let page =
        scanna::Page::from_image(image::DynamicImage::new_luma8(8, 8), "Input".into()).unwrap();
    document.append(vec![page; 7]);
    document.assign_group(&[0, 3, 5], " Café ");
    document.assign_group(&[2, 4], "café");
    document.assign_group(&[1], "Tickets, office");
    assert_eq!(
        document.group_counts(),
        [("Café", 3), ("Tickets, office", 1), ("café", 2)]
    );
    let pages = document.pages();
    let selected = PageSelection::for_group(pages, "Café").unwrap();
    assert_eq!(selected.to_string(), "1, 4, 6");
    assert_eq!(
        PageSelection::for_group(pages, "café").unwrap().to_string(),
        "3, 5"
    );
    for absent in ["", " ", "CAFE", "Caf", "Tickets"] {
        assert!(PageSelection::for_group(pages, absent).is_none());
    }
    assert!(PageSelection::for_group(&[], "Café").is_none());
    document.reorder(0, 6);
    assert_eq!(document.groups(), ["Tickets, office", "café", "Café"]);
    document.assign_group(&[2, 4, 6], "");
    assert!(PageSelection::for_group(document.pages(), "Café").is_none());
    assert_eq!(
        document.group_counts(),
        [("Tickets, office", 1), ("café", 2)]
    );
}
