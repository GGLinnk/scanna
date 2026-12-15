//! Assign imported pages before selection, side filtering and region expansion.

use anyhow::{Result, ensure};
use scanna::{GroupAssignment, Page, PageNumber, PageSelection};
use std::str::FromStr;

#[derive(Clone, Debug)]
pub(crate) struct PageGroup<T> {
    selection: PageSelection,
    value: T,
}

impl<T: FromStr> FromStr for PageGroup<T> {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (selection, group) = value.split_once('=').ok_or("Use LIST=VALUE")?;
        Ok(Self {
            selection: selection
                .parse()
                .map_err(|_| "Use input pages such as 1,3-5 before the equals sign")?,
            value: group
                .trim()
                .parse()
                .map_err(|_| "Use one positive group reference page after the equals sign")?,
        })
    }
}

pub(in crate::cli) fn assign_input_groups(
    pages: &mut [Page],
    input: &[String],
    named: &[PageGroup<String>],
    references: &[PageGroup<PageNumber>],
) -> Result<()> {
    if !input.is_empty() {
        ensure!(
            input.len() == pages.len(),
            "Supply one --input-group per imported page"
        );
        for (page, group) in pages.iter_mut().zip(input) {
            page.set_group(group);
        }
    }
    let names = named
        .iter()
        .map(|item| (&item.selection, GroupAssignment::from_name(&item.value)));
    let copies = references
        .iter()
        .map(|item| (&item.selection, GroupAssignment::FromPage(item.value)));
    GroupAssignment::apply(pages, names.chain(copies))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_retain_internal_delimiters_and_references_require_one_page() {
        let edit = "2, 4-5 = Café, Lyon = Juin "
            .parse::<PageGroup<String>>()
            .unwrap();
        assert_eq!(edit.selection.to_string(), "2, 4-5");
        assert_eq!(edit.value, "Café, Lyon = Juin");
        assert!("1=".parse::<PageGroup<String>>().unwrap().value.is_empty());
        for value in ["", "2", "0=4", "1=", "1=0", "1=2,3", "2-1=3", "1=2=3"] {
            assert!(value.parse::<PageGroup<PageNumber>>().is_err(), "{value}");
        }
    }

    #[test]
    fn references_use_input_labels_before_renaming_and_clearing() {
        let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Page".into()).unwrap();
        let mut pages = vec![page; 3];
        assign_input_groups(
            &mut pages,
            &["Été".into(), "Maps".into(), "Receipts".into()],
            &["1=June".parse().unwrap(), "3=".parse().unwrap()],
            &["2=1".parse().unwrap()],
        )
        .unwrap();
        assert_eq!(
            pages.iter().map(Page::group).collect::<Vec<_>>(),
            [Some("June"), Some("Été"), None]
        );
    }
}
