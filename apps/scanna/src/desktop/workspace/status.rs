use std::error::Error;

#[derive(Default)]
pub(in crate::desktop) struct Status {
    pub(in crate::desktop) text: String,
    pub(in crate::desktop) details: Vec<String>,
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
            success: false,
        }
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
