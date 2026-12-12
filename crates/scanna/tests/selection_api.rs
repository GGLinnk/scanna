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
