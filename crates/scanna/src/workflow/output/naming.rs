//! Filename expansion keeps scanner and OCR data separate from path syntax.

mod defaults;
mod suggestion;
mod template_error;
pub use template_error::TemplateError;

use defaults::{MAX_COUNTER_WIDTH, MAX_STEM_BYTES, OCR_FIELDS, YEAR_DIGITS};
pub use suggestion::Suggestion;
use time::{Date, Month, OffsetDateTime, format_description::parse_strftime_borrowed};

pub(super) fn needs_text(template: &str) -> bool {
    template.contains("{doc_date:") || OCR_FIELDS.iter().any(|key| template.contains(key))
}

fn parse_date(token: &str) -> Option<Date> {
    let mut parts = token.trim_matches(['.', '-', '/']).split(['.', '-', '/']);
    let (a, b, c) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || a.len().max(c.len()) != YEAR_DIGITS {
        return None;
    }
    let (year, day) = if a.len() == YEAR_DIGITS {
        (a, c)
    } else {
        (c, a)
    };
    Date::from_calendar_date(
        year.parse().ok()?,
        Month::try_from(b.parse::<u8>().ok()?).ok()?,
        day.parse().ok()?,
    )
    .ok()
}

// Date fields stay within one path component even if a directive expands to a slash.
fn timestamp(
    key: &str,
    now: OffsetDateTime,
    document_date: Option<&str>,
) -> Result<String, TemplateError> {
    let (field, mask) = match key.split_once(':') {
        Some((name @ ("date" | "time" | "datetime" | "doc_date"), mask)) => {
            if !mask.contains('%') {
                return Err(TemplateError::MissingDirective { field: name.into() });
            }
            (name, mask)
        }
        None if matches!(key, "date" | "doc_date") => (key, "%F"),
        None if key == "time" => (key, "%H-%M-%S"),
        None if key == "datetime" => (key, "%F %H-%M-%S"),
        _ => return Err(TemplateError::UnknownField { field: key.into() }),
    };
    let instant = if field == "doc_date" {
        document_date
            .and_then(parse_date)
            .map_or(now, |date| now.replace_date(date))
    } else {
        now
    };
    let format = parse_strftime_borrowed(mask).map_err(|source| TemplateError::DateSyntax {
        field: key.into(),
        source,
    })?;
    instant
        .format(&format)
        .map_err(|source| TemplateError::DateValue {
            field: key.into(),
            source,
        })
}

pub(super) fn validate(template: &str) -> Result<(), TemplateError> {
    if template.is_empty() {
        return Err(TemplateError::Empty);
    }
    let mut parts = template.split('/').enumerate().peekable();
    while let Some((index, segment)) = parts.next() {
        let part = index + 1;
        if segment.is_empty() {
            return Err(TemplateError::MissingName { part });
        }
        if segment.trim_matches([' ', '.']).is_empty() {
            return Err(TemplateError::DotsOrSpaces { part });
        }
        if let Some(character) = segment
            .chars()
            .find(|c| c.is_control() || r#"\*?"<>|"#.contains(*c))
        {
            return Err(TemplateError::Character { part, character });
        }
        let literal = match expand(segment, None) {
            Err(TemplateError::MissingClose) if parts.peek().is_some() => {
                return Err(TemplateError::SeparatorInField);
            }
            result => result?,
        };
        if literal.contains(':') {
            return Err(TemplateError::Character {
                part,
                character: ':',
            });
        }
    }
    Ok(())
}

// Validation walks the same fields as rendering but leaves only literal text for path checks.
fn value(key: &str, data: Option<(&Fields<'_>, usize)>) -> Result<String, TemplateError> {
    if let Some(digits) = key.strip_prefix("counter:") {
        let width = digits.parse().map_err(TemplateError::CounterNumber)?;
        if !(1..=MAX_COUNTER_WIDTH).contains(&width) {
            return Err(TemplateError::CounterWidth { width });
        }
        return Ok(data
            .map(|(_, counter)| format!("{counter:0width$}"))
            .unwrap_or_default());
    }
    let fields = data.map(|(fields, _)| fields);
    let text = match key {
        "" => return Err(TemplateError::EmptyField),
        "year" => fields.map(|f| f.now.year().to_string()),
        "month" => fields.map(|f| format!("{:02}", u8::from(f.now.month()))),
        "day" => fields.map(|f| format!("{:02}", f.now.day())),
        "group" => fields.map(|f| f.group.unwrap_or("Scanna").to_string()),
        "pages" => fields.map(|f| f.page_count.to_string()),
        "page" => fields.map(|f| f.first_page.to_string()),
        "counter" => data.map(|(_, counter)| format!("{counter:04}")),
        "profile" => fields.map(|f| f.profile.to_string()),
        "scanner" => fields.map(|f| f.scanner.to_string()),
        "title" => fields.map(|f| f.suggestion.title.clone()),
        "sender" => fields.map(|f| f.suggestion.sender.clone()),
        "type" => fields.map(|f| f.suggestion.kind.clone()),
        "suggested" => fields.map(|f| f.suggestion.filename()),
        _ => {
            let now = fields.map_or(OffsetDateTime::UNIX_EPOCH, |f| f.now);
            let date = fields.and_then(|f| f.suggestion.date.as_deref());
            let text = timestamp(key, now, date)?;
            fields.map(|_| text)
        }
    };
    Ok(text.unwrap_or_default())
}

fn expand(pattern: &str, data: Option<(&Fields<'_>, usize)>) -> Result<String, TemplateError> {
    let mut result = String::new();
    let mut tail = pattern;
    while let Some((before, after)) = tail.split_once('{') {
        if before.contains('}') {
            return Err(TemplateError::UnexpectedClose);
        }
        result.push_str(before);
        let (key, rest) = after.split_once('}').ok_or(TemplateError::MissingClose)?;
        if key.contains('{') {
            return Err(TemplateError::NestedField);
        }
        result.push_str(&value(key, data)?);
        tail = rest;
    }
    if tail.contains('}') {
        return Err(TemplateError::UnexpectedClose);
    }
    result.push_str(tail);
    Ok(result)
}

fn clean(value: &str) -> String {
    let clean: String = value[..value.floor_char_boundary(MAX_STEM_BYTES)]
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = clean.trim_matches([' ', '.']);
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    let numbered = base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"));
    if name.is_empty() {
        "Scanna".into()
    } else if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || numbered.is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
    {
        format!("_{name}")
    } else {
        name.to_string()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Fields<'a> {
    pub group: Option<&'a str>,
    pub page_count: usize,
    pub suggestion: &'a Suggestion,
    pub now: OffsetDateTime,
    pub profile: &'a str,
    pub scanner: &'a str,
    pub first_page: usize,
}

impl Fields<'_> {
    pub fn render(&self, pattern: &str, counter: usize, leaf: bool) -> String {
        let rendered = expand(pattern, Some((self, counter))).unwrap_or_default();
        let name = clean(&rendered);
        if leaf
            && ((pattern.contains("{counter") && rendered.len() > MAX_STEM_BYTES)
                || (counter > 1 && !pattern.contains("{counter")))
        {
            format!("{name} {counter:04}")
        } else {
            name
        }
    }
}
