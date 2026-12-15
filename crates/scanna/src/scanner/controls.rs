/// One setting advertised by the selected source.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Control {
    /// Value read from the driver.
    pub current: i32,
    /// Choices supported by the driver.
    pub values: Values,
}

/// A discrete list or a stepped integer interval.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Values {
    /// Values in driver order.
    List(Vec<i32>),
    /// Inclusive bounds and step size.
    Range {
        /// Smallest allowed value.
        min: i32,
        /// Largest allowed value.
        max: i32,
        /// Increment between consecutive values.
        step: i32,
    },
}

impl Values {
    /// Returns the closest advertised value.
    pub fn nearest(&self, desired: i32) -> i32 {
        match self {
            Self::List(values) => values
                .iter()
                .copied()
                .min_by_key(|value| value.abs_diff(desired))
                .unwrap_or(desired),
            &Self::Range { min, max, step } => {
                let offset = i64::from(desired.clamp(min, max)) - i64::from(min);
                let width = i64::from(max) - i64::from(min);
                let step = i64::from(step.max(1));
                let increments = ((offset + step / 2) / step).min(width / step);
                (i64::from(min) + increments * step) as i32
            }
        }
    }
}

/// Returns the display name for a scanner color code.
pub fn color_label(value: i32) -> &'static str {
    match value {
        super::AIRSCAN_GRAY16 => "Grayscale (16-bit)",
        super::AIRSCAN_RGB48 => "RGB (16-bit)",
        0 => "Black and white",
        1 => "Dithered black and white",
        2 => "Grayscale",
        3 | 6 | 7 => "Color (RGB)",
        4 => "Threshold color",
        5 => "Dithered color",
        8 => "Color (YUV)",
        9 => "Color (YUVK)",
        10 => "Color (CMY)",
        11 => "Color (CMYK)",
        100 => "Auto",
        _ => "Driver-specific color",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advertised_values_keep_preview_on_device_steps() {
        assert_eq!(Values::List(vec![75, 120, 300]).nearest(100), 120);
        let range = Values::Range {
            min: 50,
            max: 610,
            step: 50,
        };
        assert_eq!(range.nearest(120), 100);
        assert_eq!(range.nearest(700), 600);
    }
}
