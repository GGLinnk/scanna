use crate::scanner::ScannerError;

use super::{options::SOURCE, session::Session};

const SIDES_PREFIXES: [(&str, bool); 2] = [("scanna:simplex:", false), ("scanna:duplex:", true)];

pub(super) fn names(session: &Session<'_>) -> Vec<String> {
    let mut names = session.strings(SOURCE);
    if names.is_empty() {
        names.push(session.string(SOURCE).unwrap_or_default());
    }
    names
}

pub(super) fn select(session: &Session<'_>, name: &str) -> Result<(), ScannerError> {
    if !name.is_empty() {
        session.set_string(SOURCE, name)?;
    }
    Ok(())
}

pub(super) fn mode_id(name: &str, duplex: bool, native: &[String]) -> String {
    let prefix = SIDES_PREFIXES[usize::from(duplex)].0;
    let mut id = format!("{prefix}{name}");
    while native.contains(&id) {
        id.insert(0, '~');
    }
    id
}

pub(super) fn selection<'a>(
    id: &'a str,
    native: &[String],
) -> Result<(&'a str, Option<bool>), ScannerError> {
    if !native.iter().any(|name| name == id) {
        let tagged = id.trim_start_matches('~');
        for (prefix, duplex) in SIDES_PREFIXES {
            if let Some(name) = tagged.strip_prefix(prefix) {
                if native.iter().any(|candidate| candidate == name)
                    && mode_id(name, duplex, native) == id
                {
                    return Ok((name, Some(duplex)));
                }
                return Err(ScannerError::SourceMissing);
            }
        }
    }
    Ok((id, None))
}

pub(super) fn is_feeder(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("feeder") || name.contains("adf")
}

pub(super) fn is_duplex(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    is_feeder(&name)
        && ["duplex", "two-sided", "two sided", "2-sided", "2 sided"]
            .iter()
            .any(|token| name.contains(token))
}

pub(super) fn can_choose_sides(name: &str, native: &[String]) -> bool {
    (name.is_empty() || is_feeder(name))
        && !native
            .iter()
            .any(|source| is_feeder(source) && has_sides(source))
}

fn has_sides(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.split(|character: char| !character.is_ascii_alphanumeric())
        .any(|word| {
            matches!(
                word,
                "simplex" | "duplex" | "front" | "back" | "rear" | "sided"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_duplex_names_distinguish_sheet_counts_from_face_counts() {
        for name in [
            "ADF Duplex",
            "Automatic Document Feeder (two-sided)",
            "ADF 2 sided",
        ] {
            assert!(is_duplex(name));
        }
        for name in ["Flatbed", "ADF (Front)", "ADF Simplex"] {
            assert!(!is_duplex(name));
        }
    }

    #[test]
    fn raw_names_take_priority_and_synthetic_choices_stay_distinct() {
        let names = [
            "ADF: unit 1",
            "scanna:duplex:ADF: unit 1",
            "~scanna:duplex:ADF: unit 1",
            "Flatbed",
        ]
        .map(String::from);
        for name in &names {
            assert_eq!(selection(name, &names).unwrap(), (name.as_str(), None));
        }
        assert!(selection("scanna:duplex:Removed", &names).is_err());
        for duplex in [false, true] {
            let id = mode_id(&names[0], duplex, &names);
            assert!(id.chars().all(|character| !character.is_control()));
            assert_eq!(
                selection(&id, &names).unwrap(),
                (names[0].as_str(), Some(duplex))
            );
        }
    }

    #[test]
    fn explicitly_named_sides_take_priority_and_flatbeds_stay_simple() {
        for name in ["ADF Duplex", "ADF Front", "ADF Back", "Feeder (Two-sided)"] {
            assert!(!can_choose_sides("ADF", &[name.into()]));
        }
        assert!(!can_choose_sides("Flatbed", &["Flatbed".into()]));
        assert!(can_choose_sides("ADF", &["ADF".into()]));
        assert!(can_choose_sides("", &[String::new()]));
    }
}
