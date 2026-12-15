use super::{GroupAssignmentError, GroupName, Page, PageNumber, PageSelection};

/// A group to apply to selected pages without changing their order or views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupAssignment<'a> {
    /// Use a new or existing name with its exact spelling.
    Named(GroupName<'a>),
    /// Copy the original name of a numbered page, even if it is also a target.
    FromPage(PageNumber),
    /// Remove the selected pages from their groups.
    Ungroup,
}

impl<'a> GroupAssignment<'a> {
    /// Trims the name and treats a blank value as an explicit request to ungroup.
    pub fn from_name(name: &'a str) -> Self {
        GroupName::new(name).map_or(Self::Ungroup, Self::Named)
    }

    /// Applies disjoint assignments together and returns the number of changed pages.
    ///
    /// All references use the original input, so exchanging two groups is safe.
    /// Each changed page passes its group to every crop.
    /// [TIFF group metadata](crate::ExportSettings) still requires an explicit export choice.
    ///
    /// # Errors
    ///
    /// An invalid selection, overlapping targets or an absent or ungrouped reference rejects the entire edit.
    ///
    /// # Examples
    ///
    /// ```
    /// use scanna::{GroupAssignment, Page};
    ///
    /// let page = Page::from_image(image::DynamicImage::new_luma8(8, 8), "Invoice".into())?;
    /// let mut pages = vec![page; 3];
    /// pages[0].set_group("Café");
    /// let selected = "2-3".parse()?;
    /// let assignment = GroupAssignment::FromPage("1".parse()?);
    /// assert_eq!(GroupAssignment::apply(&mut pages, [(&selected, assignment)])?, 2);
    /// assert_eq!(pages[2].group(), Some("Café"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn apply<'s>(
        pages: &mut [Page],
        assignments: impl IntoIterator<Item = (&'s PageSelection, Self)>,
    ) -> Result<usize, GroupAssignmentError> {
        let mut assignments = assignments.into_iter().peekable();
        if assignments.peek().is_none() {
            return Ok(0);
        }
        let mut targets = vec![None; pages.len()];
        let mut names = Vec::new();
        for (selection, assignment) in assignments {
            for index in selection.indices(pages)? {
                if targets[index].replace(names.len()).is_some() {
                    return Err(GroupAssignmentError::Overlap { page: index + 1 });
                }
            }
            // Keep one name per selection until every source and destination is known.
            let name = match assignment {
                Self::Named(name) => Some(name.as_str()),
                Self::Ungroup => None,
                Self::FromPage(reference) => {
                    let index = reference.index();
                    let page = index + 1;
                    let original =
                        pages
                            .get(index)
                            .ok_or(GroupAssignmentError::MissingReference {
                                page,
                                count: pages.len(),
                            })?;
                    Some(
                        original
                            .group()
                            .ok_or(GroupAssignmentError::UngroupedReference { page })?,
                    )
                }
            };
            names.push(name.map(str::to_owned));
        }
        let mut changed = 0;
        for (page, target) in pages.iter_mut().zip(targets) {
            if let Some(index) = target {
                let name = names[index].as_deref();
                if page.group() != name {
                    page.set_group(name.unwrap_or_default());
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Vec<Page> {
        let mut pages = vec![
            Page::from_image(image::DynamicImage::new_rgb8(48, 36), "Item".into())
                .unwrap();
            4
        ];
        pages[0].set_group("Café");
        pages[1].set_group("CAFÉ");
        pages
    }

    #[test]
    fn swapping_groups_uses_the_original_names_and_preserves_every_other_view() {
        let mut pages = pages();
        let untouched = pages[3].clone();
        let edits = [
            (
                &"1".parse().unwrap(),
                GroupAssignment::FromPage("2".parse().unwrap()),
            ),
            (
                &"2-3,3".parse().unwrap(),
                GroupAssignment::FromPage("1".parse().unwrap()),
            ),
        ];
        assert_eq!(GroupAssignment::apply(&mut pages, edits), Ok(3));
        assert_eq!(
            pages.iter().map(Page::group).collect::<Vec<_>>(),
            [Some("CAFÉ"), Some("Café"), Some("Café"), None]
        );
        assert!(pages[3].same_view(&untouched));
        let target = "2-3".parse().unwrap();
        for (name, changed) in [(" Café ", 0), ("   ", 2), ("", 0), ("  Orders=2026 ", 2)] {
            assert_eq!(
                GroupAssignment::apply(&mut pages, [(&target, GroupAssignment::from_name(name))]),
                Ok(changed)
            );
        }
        assert_eq!(pages[1].group(), Some("Orders=2026"));
        assert_eq!(GroupAssignment::apply(&mut pages, []), Ok(0));
    }

    #[test]
    fn assigning_a_group_to_a_document_keeps_its_focus() {
        let mut document = crate::Document::default();
        document.append(pages());
        document.select(3);
        let target = "2-3".parse().unwrap();
        let assignment = GroupAssignment::FromPage("1".parse().unwrap());
        assert_eq!(document.assign_groups([(&target, assignment)]), Ok(2));
        assert_eq!(document.selection(), Some(3));
        assert_eq!(document.group_counts(), [("Café", 3)]);
    }

    #[test]
    fn an_invalid_late_assignment_keeps_all_the_original_names() {
        let original = pages();
        for (target, source, error) in [
            ("2", "1", GroupAssignmentError::Overlap { page: 2 }),
            (
                "3",
                "5",
                GroupAssignmentError::MissingReference { page: 5, count: 4 },
            ),
            (
                "3",
                "4",
                GroupAssignmentError::UngroupedReference { page: 4 },
            ),
            (
                "3-5",
                "1",
                GroupAssignmentError::Selection(super::super::PageSelectionError::OutOfBounds {
                    count: 4,
                }),
            ),
        ] {
            let mut pages = original.clone();
            let edits = [
                (&"1-2".parse().unwrap(), GroupAssignment::Ungroup),
                (
                    &target.parse().unwrap(),
                    GroupAssignment::FromPage(source.parse().unwrap()),
                ),
            ];
            assert_eq!(GroupAssignment::apply(&mut pages, edits), Err(error));
            assert!(
                pages
                    .iter()
                    .zip(&original)
                    .all(|(page, before)| page.same_view(before))
            );
        }
    }
}
