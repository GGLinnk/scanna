//! An uncommitted group choice shared by file capture and the next scan window.

use scanna::{CaptureGroup, GroupName, ScanProfile};

#[derive(Default)]
pub(in crate::desktop) struct GroupDraft {
    pub name: String,
    pub from_file: bool,
}

impl GroupDraft {
    pub fn new(profile: &ScanProfile, file: bool) -> Self {
        match profile.capture_group() {
            CaptureGroup::Named(_) => Self {
                name: profile.group.clone(),
                from_file: false,
            },
            mode => Self {
                name: String::new(),
                from_file: file && mode == CaptureGroup::FromSource,
            },
        }
    }

    pub fn choice(&self) -> CaptureGroup<'_> {
        if self.from_file {
            CaptureGroup::FromSource
        } else {
            GroupName::new(&self.name).map_or(CaptureGroup::Ungrouped, CaptureGroup::Named)
        }
    }
}
