//! Attach feedback to one reading and offer local repair without changing other drafts.

use super::{Reading, ReadingState};
use scanna::TextEditError;
use std::ops::Range;

pub(super) struct Problem {
    index: usize,
    line: Option<usize>,
    message: String,
    focus: bool,
}

impl Reading {
    pub(in crate::desktop) fn report(&mut self, index: usize, reason: TextEditError) {
        let line = match reason {
            TextEditError::Control { line } | TextEditError::WordCount { line, .. } => {
                line.checked_sub(1)
            }
            _ => None,
        };
        self.state = ReadingState::Ready;
        self.index = index;
        self.problem = Some(Problem {
            index,
            line,
            message: format!("Page {}. {reason}", index + 1),
            focus: true,
        });
    }

    fn issue(&self) -> Option<&Problem> {
        self.problem
            .as_ref()
            .filter(|issue| issue.index == self.index && self.state == ReadingState::Ready)
    }

    pub(in crate::desktop) fn message(&self) -> Option<&str> {
        self.issue().map(|issue| issue.message.as_str())
    }

    pub(in crate::desktop) fn can_reset_line(&self) -> bool {
        self.issue().and_then(|issue| issue.line).is_some()
    }

    /// Convert byte offsets to editor character positions once per failed application.
    pub(in crate::desktop) fn take_focus(&mut self) -> Option<Range<usize>> {
        if !self.issue()?.focus {
            return None;
        }
        let issue = self.problem.as_mut()?;
        issue.focus = false;
        let draft = &self.text[self.index];
        let Some(row) = issue.line else {
            return Some(0..0);
        };
        let span = line_span(draft, row)?;
        let start = draft[..span.start].chars().count();
        Some(start..start + draft[span].chars().count())
    }

    /// Restore only the incompatible line and return the new caret position.
    pub(in crate::desktop) fn reset_line(&mut self) -> Option<usize> {
        let row = self.issue()?.line?;
        let draft = &mut self.text[self.index];
        let span = line_span(draft, row)?;
        let line = self.reviews[self.index].layer().lines.get(row)?;
        let original = line
            .iter()
            .map(|word| word.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let end = draft[..span.start].chars().count() + original.chars().count();
        draft.replace_range(span, &original);
        self.draft_changed();
        Some(end)
    }

    pub(in crate::desktop) fn draft_changed(&mut self) {
        if self.text[self.index] == self.reviews[self.index].layer().text() {
            self.drafts.remove(&self.index);
        } else {
            self.drafts.insert(self.index);
        }
        if self
            .problem
            .as_ref()
            .is_some_and(|issue| issue.index == self.index)
        {
            self.problem = None;
        }
        self.state = ReadingState::Ready;
    }

    pub(in crate::desktop) fn edited(&self) -> bool {
        !self.drafts.is_empty()
    }
}

fn line_span(text: &str, index: usize) -> Option<Range<usize>> {
    let start = match index {
        0 => 0,
        _ => text.match_indices('\n').nth(index - 1)?.0 + 1,
    };
    let line = text[start..].split('\n').next()?;
    let end = start + line.strip_suffix('\r').unwrap_or(line).len();
    Some(start..end)
}
