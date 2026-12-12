use super::{
    clean,
    defaults::{OPENING_LINES, SENDER_LETTERS},
    parse_date,
};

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
            .take(OPENING_LINES)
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
                line.chars().filter(|c| c.is_alphabetic()).count() >= SENDER_LETTERS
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
