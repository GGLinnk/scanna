//! Keep only square resolutions the device can produce on both axes.

use super::{element, number};
use crate::scanner::{Control, Values, defaults::DOCUMENT_DPI};
use roxmltree::Node;
use std::collections::BTreeSet;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Resolution {
    Discrete(Vec<i32>),
    Range { min: i32, max: i32, step: i32 },
    Unspecified,
}

fn positive(node: Node<'_, '_>, name: &str) -> Option<i32> {
    i32::try_from(number(node, name)?).ok().filter(|n| *n > 0)
}

fn axis(node: Node<'_, '_>) -> Option<[i64; 3]> {
    let min = positive(node, "Min")?;
    let max = positive(node, "Max")?;
    let step = if element(node, "Step").is_some() {
        positive(node, "Step")?
    } else {
        1
    };
    (min <= max).then(|| [min, max, step].map(i64::from))
}

// The coefficient of a in Bezout's identity gives its inverse modulo b / gcd.
fn coefficient(a: i64, b: i64) -> (i64, i64) {
    let (mut x, mut y) = (a, b);
    let (mut left, mut right) = (1, 0);
    while y != 0 {
        let q = x / y;
        (x, y) = (y, x % y);
        (left, right) = (right, left - q * right);
    }
    (x, left)
}

impl Resolution {
    fn common([a, end_a, step_a]: [i64; 3], [b, end_b, step_b]: [i64; 3]) -> Option<Self> {
        let low = a.max(b);
        let high = end_a.min(end_b);
        let (gcd, inverse) = coefficient(step_a, step_b);
        if low > high || (b - a) % gcd != 0 {
            return None;
        }
        // All inputs fit positive i32. Products of two of them fit i64.
        // Solve for the first common tick without enumerating the advertised interval.
        let offset = ((b - a) / gcd * inverse).rem_euclid(step_b / gcd);
        let stride = step_a / gcd * step_b;
        let mut start = (a + step_a * offset).rem_euclid(stride);
        if start < low {
            start += (low - start + stride - 1) / stride * stride;
        }
        if start > high {
            return None;
        }
        let last = start + (high - start) / stride * stride;
        let min = i32::try_from(start).ok()?;
        if start == last {
            return Some(Self::Discrete(vec![min]));
        }
        Some(Self::Range {
            min,
            max: i32::try_from(last).ok()?,
            step: i32::try_from(stride).ok()?,
        })
    }

    fn from_range(node: Node<'_, '_>) -> Option<Self> {
        let x = axis(element(node, "XResolutionRange")?)?;
        let y = match element(node, "YResolutionRange") {
            Some(y) => axis(y)?,
            None => x,
        };
        Self::common(x, y)
    }

    pub(super) fn read<'a, 'input: 'a>(
        blocks: impl IntoIterator<Item = Node<'a, 'input>>,
    ) -> BTreeSet<Self> {
        let mut values = BTreeSet::new();
        let mut discrete = BTreeSet::new();
        let mut specified = false;
        for block in blocks {
            let ranges = element(block, "ResolutionRange").is_some();
            for entry in block.descendants().filter(Node::is_element) {
                match entry.tag_name().name() {
                    "DiscreteResolution" => {
                        specified = true;
                        if let Some(x) = positive(entry, "XResolution")
                            && (element(entry, "YResolution").is_none()
                                || positive(entry, "YResolution") == Some(x))
                        {
                            discrete.insert(x);
                        }
                    }
                    "ResolutionRange" => {
                        specified = true;
                        if let Some(range) = Self::from_range(entry) {
                            values.insert(range);
                        }
                    }
                    "XResolutionRange" | "YResolutionRange" if !ranges => {
                        specified = true;
                        if let Some(range) = Self::from_range(block) {
                            values.insert(range);
                        }
                        break;
                    }
                    "SupportedResolutions" | "DiscreteResolutions" => specified = true,
                    _ => {}
                }
            }
        }
        if !discrete.is_empty() {
            values.insert(Self::Discrete(discrete.into_iter().collect()));
        }
        if !specified {
            values.insert(Self::Unspecified);
        }
        values
    }

    pub(super) fn control(self) -> Option<Control> {
        let values = match self {
            Self::Discrete(list) => Values::List(list),
            Self::Range { min, max, step } => Values::Range { min, max, step },
            Self::Unspecified => return None,
        };
        Some(Control {
            current: values.nearest(DOCUMENT_DPI),
            values,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Resolution;

    #[test]
    fn common_ticks_match_enumeration_and_handle_large_relatively_prime_steps() {
        for a in 1..=6 {
            for b in 1..=6 {
                for step_a in 1..=8 {
                    for step_b in 1..=8 {
                        let common = Resolution::common([a, 38, step_a], [b, 35, step_b])
                            .and_then(Resolution::control);
                        for dpi in 1..=40 {
                            let expected = (a..=38).step_by(step_a as usize).any(|n| n == dpi)
                                && (b..=35).step_by(step_b as usize).any(|n| n == dpi);
                            assert_eq!(
                                common
                                    .as_ref()
                                    .is_some_and(|c| c.values.nearest(dpi as i32) == dpi as i32),
                                expected
                            );
                        }
                    }
                }
            }
        }
        let max = i64::from(i32::MAX);
        let single = Resolution::common([1, max, max - 1], [1, max, max - 2])
            .unwrap()
            .control()
            .unwrap();
        assert_eq!(single.values.nearest(i32::MAX), 1);
    }
}
