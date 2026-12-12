mod defaults;
use defaults::READER_GUIDANCE;
use scanna::DocumentError;
use std::error::Error;

#[derive(Clone, Default)]
pub(in crate::desktop) struct Status {
    pub(in crate::desktop) text: String,
    pub(in crate::desktop) details: Vec<String>,
    pub(in crate::desktop) guidance: &'static str,
    pub(in crate::desktop) success: bool,
}

impl Status {
    pub(in crate::desktop) fn message(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub(super) fn quantity(count: usize, noun: &str) -> String {
        let suffix = if count == 1 { "" } else { "s" };
        format!("{count} {noun}{suffix}")
    }

    pub(super) fn success(text: impl Into<String>) -> Self {
        Self {
            success: true,
            ..Self::message(text)
        }
    }

    pub(in crate::desktop) fn failure(text: impl Into<String>, error: &dyn Error) -> Self {
        Self {
            text: text.into(),
            details: vec![describe_error(error)],
            ..Self::default()
        }
    }

    pub(super) fn export_failure(summary: &str, error: &DocumentError, open_pages: usize) -> Self {
        let mut status = Self::failure(summary, error);
        if matches!(error, DocumentError::AfterSave { .. }) {
            status.guidance =
                "Check the saved file and the program in Profiles and devices > Automation.";
            return status;
        }
        if open_pages > 0 {
            let count = Self::quantity(open_pages, "page");
            status.text.push_str(&format!(" {count} still open."));
        }
        status.guidance = match error {
            DocumentError::RecognitionUnavailable
            | DocumentError::ExternalReader(_)
            | DocumentError::InvalidPack
            | DocumentError::ModelStorage(_)
            | DocumentError::Recognition(_)
            | DocumentError::RecognitionInput(_)
            | DocumentError::Model(_) => READER_GUIDANCE,
            #[cfg(windows)]
            DocumentError::WindowsOcr(_) => READER_GUIDANCE,
            #[cfg(target_os = "macos")]
            DocumentError::Vision(_) => READER_GUIDANCE,
            DocumentError::InvalidDestination => {
                "Check the output folder and template for a file blocking a subfolder."
            }
            DocumentError::SelectPage => {
                "Select one page or choose PDF or TIFF for multiple pages."
            }
            DocumentError::InvalidPassword => {
                "Choose Protect PDF and enter a valid password twice."
            }
            DocumentError::Write(_) | DocumentError::TemporaryFile(_) => {
                "Check available space and write access, or choose another folder."
            }
            DocumentError::Naming(_) => {
                "Check the naming model or use a filename template without recognized fields."
            }
            DocumentError::PdfSheetSize => "Choose a smaller paper size and retry the export.",
            _ => "",
        };
        status
    }
}

pub(super) fn describe_error(error: &dyn Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        message.push('\n');
        message.push_str(&error.to_string());
        source = error.source();
    }
    message
}
