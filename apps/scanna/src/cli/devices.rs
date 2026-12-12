//! Display device capabilities in a tabular form without exposing Rust debug output.

use scanna::scanner::{Control, Source, Values, color_label};

fn resolutions(control: Option<&Control>) -> String {
    match control.map(|c| &c.values) {
        Some(Values::List(values)) => {
            let list = values
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            format!("{list} DPI")
        }
        Some(Values::Range { min, max, step }) => format!("{min} to {max} DPI in steps of {step}"),
        None => "Default DPI".into(),
    }
}

pub(super) fn describe(source: &Source) -> String {
    let colors = match source.color.as_ref().map(|c| &c.values) {
        Some(Values::List(values)) => values
            .iter()
            .map(|v| color_label(*v))
            .collect::<Vec<_>>()
            .join(", "),
        Some(Values::Range { .. }) => "Driver color range".into(),
        None => "Default color".into(),
    };
    let dpi = resolutions(source.resolution.as_ref());
    format!("  {}\t{}\t{dpi}\t{colors}", source.id, source.label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use scanna::{Scanner, scanner};

    #[test]
    fn list_and_range_descriptions_keep_the_columns_separate() {
        let mut source = scanner::sources(&Scanner::sample()).unwrap().remove(0);
        let line = describe(&source);
        assert!(line.contains(" DPI\tColor (RGB), Grayscale, Black and white"));
        source.resolution = Some(Control {
            current: 300,
            values: Values::Range {
                min: 100,
                max: 900,
                step: 50,
            },
        });
        assert!(describe(&source).contains("100 to 900 DPI in steps of 50"));
        source.resolution = None;
        source.color = None;
        assert!(describe(&source).ends_with("Default DPI\tDefault color"));
    }
}
