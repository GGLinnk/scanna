//! Resolve manual turns in the original input order before cropping and filtering.

use anyhow::{Context, Result, ensure};
use scanna::{Page, PageSelection, PageTurn};

#[derive(Clone, Debug)]
pub(crate) struct PageRotation {
    selection: PageSelection,
    turn: PageTurn,
}

impl std::str::FromStr for PageRotation {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (pages, degrees) = value
            .split_once('=')
            .ok_or("Use LIST=90, LIST=180 or LIST=270")?;
        let turn = match degrees.trim() {
            "90" => PageTurn::Right,
            "180" => PageTurn::Half,
            "270" => PageTurn::Left,
            _ => return Err("Choose a clockwise turn of 90, 180 or 270 degrees"),
        };
        let selection = pages
            .parse()
            .map_err(|_| "Use input pages such as 1,3-5 before the equals sign")?;
        Ok(Self { selection, turn })
    }
}

impl PageRotation {
    pub(in crate::cli) fn apply(rotations: &[Self], pages: &mut [Page]) -> Result<()> {
        if rotations.is_empty() {
            return Ok(());
        }
        let mut assigned = vec![false; pages.len()];
        for item in rotations {
            for index in item
                .selection
                .indices(pages)
                .context("Invalid --page-rotate selection")?
            {
                ensure!(
                    !assigned[index],
                    "Input page {} has more than one --page-rotate setting",
                    index + 1
                );
                assigned[index] = true;
            }
        }
        for item in rotations {
            item.selection.rotate_pages(pages, item.turn)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_turn_per_original_even_if_a_list_contains_duplicates() {
        let input = "4,2-3, 2 = 270".parse::<PageRotation>().unwrap();
        assert_eq!(input.turn, PageTurn::Left);
        assert_eq!(input.selection.to_string(), "2-4");
        for invalid in ["", "2", "0=180", "1=0", "1=45", "1=90=90", "3-1=270"] {
            assert!(invalid.parse::<PageRotation>().is_err(), "{invalid}");
        }
        let original =
            Page::from_image(image::DynamicImage::new_luma8(8, 6), "Sheet".into()).unwrap();
        let mut pages = vec![original.clone(); 4];
        for invalid in ["4=90", "5=180"] {
            let entries = [input.clone(), invalid.parse().unwrap()];
            assert!(PageRotation::apply(&entries, &mut pages).is_err());
            assert!(pages.iter().all(|page| page.same_view(&original)));
        }
        PageRotation::apply(&[input], &mut pages).unwrap();
        assert!(pages[0].same_view(&original));
        assert!(pages[1..].iter().all(|page| page.dimensions() == [6, 8]));
    }
}
