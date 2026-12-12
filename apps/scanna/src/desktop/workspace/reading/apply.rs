//! Validate all selected views before changing the document or its undo history.

use super::{Operation, Reading, ReadingState, Workspace};
use crate::desktop::workspace::Status;
use eframe::egui;
use scanna::{AreaIndex, Document, TextEditError, TextReview};

#[cfg(test)]
mod tests;

struct Correction {
    document: Document,
    reviews: Vec<TextReview>,
    changed: bool,
}

impl Reading {
    fn prepare(&self, workspace: &Workspace) -> Result<Correction, (usize, TextEditError)> {
        let mut document = workspace.document.clone();
        let mut reviews = self.reviews.clone();
        let mut changed = false;
        let mut index = 0;
        for position in workspace.reading_sources() {
            let mut page = workspace.document.pages()[position].clone();
            for area in 0..page.output_views().len() {
                changed |= reviews[index]
                    .apply(&mut page, AreaIndex(area), &self.text[index])
                    .map_err(|error| (index, error))?;
                index += 1;
            }
            document.replace(position, page);
        }
        Ok(Correction {
            document,
            reviews,
            changed,
        })
    }
}

impl Workspace {
    fn reading_sources(&self) -> impl Iterator<Item = usize> + '_ {
        let marked = &self.edits.marked;
        (0..self.document.pages().len()).filter(|index| marked.is_empty() || marked.contains(index))
    }

    pub(in crate::desktop) fn apply_reading(&mut self) {
        let Some(reading) = &self.edits.reading else {
            return;
        };
        if self.worker.is_some()
            || !reading.edited
            || !reading.current(self)
            || reading.busy()
            || reading.state == ReadingState::Confirm
        {
            return;
        }
        let correction = match reading.prepare(self) {
            Ok(correction) => correction,
            Err((index, reason)) => {
                if let Some(reading) = &mut self.edits.reading {
                    reading.state = ReadingState::Ready;
                    reading.index = index;
                    reading.problem = Some(format!("Page {}. {reason}", index + 1));
                }
                return;
            }
        };
        if correction.changed {
            self.checkpoint();
            self.document = correction.document;
            self.dirty = true;
            self.status =
                Status::success("Corrections applied to text and searchable PDF exports.");
        }
        if let Some(reading) = &mut self.edits.reading {
            reading.reviews = correction.reviews;
            reading.text = reading
                .reviews
                .iter()
                .map(|review| review.layer().text())
                .collect();
            reading.edited = false;
            reading.state = ReadingState::Ready;
            reading.problem = None;
        }
    }

    pub(in crate::desktop) fn restore_reading(&mut self, ctx: &egui::Context) {
        let Some(reading) = &self.edits.reading else {
            return;
        };
        if self.worker.is_some()
            || reading.edited
            || !reading.applied()
            || reading.busy()
            || !reading.current(self)
        {
            return;
        }
        let mut pages = self.output_pages();
        for page in &mut pages {
            page.clear_text_correction(AreaIndex::default());
        }
        self.start(Operation::Recognize(pages, reading.settings.clone()), ctx);
        if let Some(reading) = &mut self.edits.reading {
            reading.state = if self.worker.is_some() {
                ReadingState::Restoring
            } else {
                ReadingState::Failed
            };
        }
    }

    pub(in crate::desktop::workspace) fn finish_reading(&mut self, reading: Box<Reading>) {
        let previous = self.edits.reading.as_ref();
        let closed = previous.is_some_and(|item| !item.visible);
        if let Some(previous) = previous.filter(|item| item.state == ReadingState::Restoring) {
            if !previous.current(self) {
                self.reading_failed();
                self.status = Status::message("Pages changed. Corrections kept.");
                return;
            }
            let mut document = self.document.clone();
            for position in self.reading_sources() {
                let mut page = self.document.pages()[position].clone();
                for area in 0..page.output_views().len() {
                    page.clear_text_correction(AreaIndex(area));
                }
                document.replace(position, page);
            }
            self.checkpoint();
            self.document = document;
            self.dirty = true;
            self.status = Status::success("Original recognition restored.");
        } else {
            self.status = Status::success("Recognition finished.");
        }
        self.edits.reading = (!closed).then_some(reading);
    }
}
