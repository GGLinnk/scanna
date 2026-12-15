use crate::document::PageSelectionError;

/// A group assignment that cannot be applied to the original page list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GroupAssignmentError {
    /// At least one target is absent.
    #[error(transparent)]
    Selection(#[from] PageSelectionError),

    /// Two assignments target the same one-based page number.
    #[error("Input page {page} has more than one group assignment")]
    Overlap {
        /// The first conflicting page in the later selection.
        page: usize,
    },

    /// A page used as a group reference is missing.
    #[error("Group reference page {page} is outside the document of {count} pages")]
    MissingReference {
        /// The requested one-based page number.
        page: usize,
        /// Number of original pages.
        count: usize,
    },

    /// Copying from an ungrouped page would silently clear the target group.
    #[error("Input page {page} has no group to copy")]
    UngroupedReference {
        /// The requested one-based page number.
        page: usize,
    },
}
