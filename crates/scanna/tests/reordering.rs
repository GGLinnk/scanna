//! Verify the order and identity of selected and remaining pages.

use scanna::{Document, Page, PageMove, PageNumber, PageSelection, PageSelectionError};

fn source(count: usize) -> Document {
    let mut document = Document::default();
    let pages = (0..count).map(|i| {
        let mut page =
            Page::from_image(image::DynamicImage::new_luma8(8, 12), i.to_string()).unwrap();
        if i % 2 == 0 {
            page.set_group("Invoices");
            page.rotate(true);
        }
        page
    });
    document.append(pages.collect());
    document
}

fn reference(mask: usize, count: usize, movement: PageMove) -> Vec<usize> {
    let marked = |page: usize| mask & (1 << page) != 0;
    let mut order: Vec<_> = (0..count).collect();
    match movement {
        PageMove::Earlier => {
            for i in 1..count {
                if marked(order[i]) && !marked(order[i - 1]) {
                    order.swap(i, i - 1);
                }
            }
        }
        PageMove::Later => {
            for i in (1..count).rev() {
                if !marked(order[i]) && marked(order[i - 1]) {
                    order.swap(i, i - 1);
                }
            }
        }
        PageMove::Before(number) | PageMove::After(number) => {
            if !marked(number.index()) {
                order.retain(|&page| !marked(page));
                let at = order.iter().position(|&i| i == number.index()).unwrap()
                    + usize::from(matches!(movement, PageMove::After(_)));
                order.splice(at..at, (0..count).filter(|&i| marked(i)));
            }
        }
        _ => panic!("Add a reference for the new movement"),
    }
    order
}

#[test]
fn every_small_selection_keeps_the_same_pages_and_focus() {
    let count = 6;
    let original = source(count);
    let mut moves = vec![PageMove::Earlier, PageMove::Later];
    for anchor in (1..=count).map(|n| PageNumber::new(n).unwrap()) {
        moves.extend([PageMove::Before(anchor), PageMove::After(anchor)]);
    }
    for mask in 1..(1 << count) {
        let marked = |i: usize| mask & (1 << i) != 0;
        let selection = PageSelection::from_indices((0..count).filter(|&i| marked(i))).unwrap();
        for &movement in &moves {
            let expected = reference(mask, count, movement);
            let changed = expected.iter().copied().ne(0..count);
            assert_eq!(selection.can_move(original.pages(), movement), changed);
            let mut slice = original.pages().to_vec();
            let moved = selection.reorder(&mut slice, movement).unwrap();
            assert_eq!(moved.is_some(), changed);
            let preview = selection.preview_move(original.pages(), movement).unwrap();
            assert_eq!(&preview, moved.as_ref().unwrap_or(&selection));
            for (page, &id) in slice.iter().zip(&expected) {
                assert!(page.same_view(&original.pages()[id]));
            }
            let actual = moved
                .as_ref()
                .unwrap_or(&selection)
                .indices(&slice)
                .unwrap();
            assert!(
                actual
                    .map(|i| expected[i])
                    .eq((0..count).filter(|&i| marked(i)))
            );
            for focus in 0..count {
                let mut document = original.clone();
                document.select(focus);
                assert_eq!(document.move_pages(&selection, movement).unwrap(), moved);
                assert!(document.page().unwrap().same_view(&original.pages()[focus]));
                assert!(
                    document
                        .pages()
                        .iter()
                        .zip(&slice)
                        .all(|(a, b)| a.same_view(b))
                );
            }
        }
    }
}

#[test]
fn invalid_moves_leave_the_document_intact() {
    assert!(PageNumber::new(0).is_none());
    assert!(PageNumber::from_index(usize::MAX).is_none());
    let last = PageNumber::new(usize::MAX).unwrap();
    let mut doc = source(3);
    doc.select(1);
    let original = doc.clone();
    for (list, target) in [
        ("1,2", PageMove::Before(last)),
        ("2", PageMove::After(last)),
        ("1, 4", PageMove::Later),
        ("2, 5", PageMove::Earlier),
    ] {
        let selected = list.parse::<PageSelection>().unwrap();
        assert!(!selected.can_move(doc.pages(), target));
        assert_eq!(
            selected.preview_move(doc.pages(), target),
            Err(PageSelectionError::OutOfBounds { count: 3 })
        );
        assert_eq!(
            doc.move_pages(&selected, target),
            Err(PageSelectionError::OutOfBounds { count: 3 })
        );
        assert_eq!(doc.selection(), Some(1));
        assert!(
            doc.pages()
                .iter()
                .zip(original.pages())
                .all(|(a, b)| a.same_view(b))
        );
    }
    let choice: PageSelection = "1".parse().unwrap();
    assert_eq!(
        choice.reorder(&mut [], PageMove::Later),
        Err(PageSelectionError::EmptyDocument)
    );
}
