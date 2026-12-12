//! Filename expansion keeps scanner and OCR data separate from path syntax.

use time::{Date, Month, OffsetDateTime, format_description::parse_strftime_borrowed};

const MAX_COUNTER_WIDTH: usize = 12;
const YEAR_DIGITS: usize = 4;
const MAX_STEM_BYTES: usize = 180;
const OCR_FIELDS: [&str; 5] = ["{title}", "{type}", "{sender}", "{doc_date}", "{suggested}"];

pub(super) fn needs_text(template: &str) -> bool {
    template.contains("{doc_date:") || OCR_FIELDS.iter().any(|key| template.contains(key))
}

/// Local suggestions for organizing scanned documents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Suggestion {
    /// First nonempty line of recognized text.
    pub title: String,
    /// First likely sender, with the title as a fallback.
    pub sender: String,
    /// Document category inferred from the opening lines.
    pub kind: String,
    /// First valid ISO or day-first numeric date in the document.
    pub date: Option<String>,
}

impl Suggestion {
    /// Suggests a name without sending page content to a remote service.
    pub fn from_text(text: &str) -> Self {
        let lines: Vec<_> = text
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .take(32)
            .collect();
        let title = lines.first().copied().unwrap_or("Scanna");
        let body = lines.join(" ").to_lowercase();
        let types = [
            (
                "Invoice",
                &["invoice", "facture", "rechnung", "factura"][..],
            ),
            (
                "Receipt",
                &["receipt", "reçu", "ticket de caisse", "quittung"],
            ),
            ("Statement", &["statement", "relevé", "kontoauszug"]),
            ("Contract", &["contract", "contrat", "vertrag"]),
            ("Quote", &["quotation", "quote", "devis"]),
            ("Letter", &["dear ", "madame", "monsieur"]),
        ];
        let matched = types
            .iter()
            .find(|(_, words)| words.iter().any(|word| body.contains(word)));
        let sender = lines
            .iter()
            .copied()
            .find(|line| {
                line.chars().filter(|c| c.is_alphabetic()).count() >= 3
                    && !matched.is_some_and(|(_, words)| {
                        words.iter().any(|word| line.to_lowercase().contains(word))
                    })
            })
            .unwrap_or(title);
        Self {
            title: title.into(),
            sender: sender.into(),
            kind: matched.map_or("Document", |(name, _)| *name).into(),
            date: body
                .split(|c: char| !c.is_ascii_digit() && !matches!(c, '-' | '/' | '.'))
                .find_map(parse_date)
                .map(|date| date.to_string()),
        }
    }

    /// Combines the available date, sender and document category.
    pub fn filename(&self) -> String {
        let date = self.date.as_deref().unwrap_or("");
        clean(&format!("{date} {} {}", self.sender, self.kind))
    }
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
fn timestamp(key: &str, now: OffsetDateTime, document_date: Option<&str>) -> Option<String> {
    let (field, mask) = match key.split_once(':') {
        Some((name @ ("date" | "time" | "datetime" | "doc_date"), mask))
            if mask.contains('%') && !mask.contains('{') =>
        {
            (name, mask)
        }
        None => (
            key,
            match key {
                "date" | "doc_date" => "%F",
                "time" => "%H-%M-%S",
                "datetime" => "%F %H-%M-%S",
                _ => return None,
            },
        ),
        _ => return None,
    };
    let instant = if field == "doc_date" {
        document_date
            .and_then(parse_date)
            .map_or(now, |date| now.replace_date(date))
    } else {
        now
    };
    instant.format(&parse_strftime_borrowed(mask).ok()?).ok()
}

pub(super) fn valid(template: &str) -> bool {
    template.split('/').all(|segment| {
        let valid = !segment.trim_matches([' ', '.']).is_empty()
            && !segment.contains(['\\', '*', '?', '"', '<', '>', '|'])
            && !segment.chars().any(char::is_control);
        valid
            && expand(segment, |key| match key {
                "year" | "month" | "day" | "group" | "pages" | "page" | "title" | "counter"
                | "type" | "sender" | "suggested" | "scanner" | "profile" => Some(String::new()),
                _ if width(key).is_some() => Some(String::new()),
                _ => timestamp(key, OffsetDateTime::UNIX_EPOCH, None).map(|_| String::new()),
            })
            .is_some_and(|name| !name.contains(':'))
    })
}

fn width(key: &str) -> Option<usize> {
    key.strip_prefix("counter:")?
        .parse()
        .ok()
        .filter(|n| (1..=MAX_COUNTER_WIDTH).contains(n))
}

fn expand(pattern: &str, mut lookup: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let mut result = String::new();
    let mut tail = pattern;
    while let Some((before, after)) = tail.split_once('{') {
        if before.contains('}') {
            return None;
        }
        result.push_str(before);
        let (key, rest) = after.split_once('}')?;
        result.push_str(&lookup(key)?);
        tail = rest;
    }
    if tail.contains('}') {
        return None;
    }
    result.push_str(tail);
    Some(result)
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
        let now = self.now;
        let info = self.suggestion;
        let padded = format!("{counter:04}");
        let rendered = expand(pattern, |key| {
            Some(match key {
                "year" => now.year().to_string(),
                "month" => format!("{:02}", u8::from(now.month())),
                "day" => format!("{:02}", now.day()),
                "group" => self.group.unwrap_or("Scanna").to_string(),
                "pages" => self.page_count.to_string(),
                "page" => self.first_page.to_string(),
                "counter" => padded.clone(),
                "profile" => self.profile.to_string(),
                "scanner" => self.scanner.to_string(),
                "title" => info.title.clone(),
                "sender" => info.sender.clone(),
                "type" => info.kind.clone(),
                "suggested" => info.filename(),
                key if width(key).is_some() => format!("{counter:0width$}", width = width(key)?),
                key => timestamp(key, now, info.date.as_deref())?,
            })
        })
        .unwrap_or_default();
        let name = clean(&rendered);
        if leaf
            && ((pattern.contains("{counter") && rendered.len() > MAX_STEM_BYTES)
                || (counter > 1 && !pattern.contains("{counter")))
        {
            format!("{name} {padded}")
        } else {
            name
        }
    }
}
