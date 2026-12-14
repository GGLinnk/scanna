//! Statistics and counts for one unscaled image channel.

use serde::Serialize;

/// The distribution of one channel at its original sample depth.
///
/// The first bin counts samples at zero.
/// The last bin counts samples at the largest value the format can hold.
#[derive(Debug, Serialize)]
pub struct ChannelHistogram {
    minimum: u16,
    maximum: u16,
    mean: f64,
    median: u16,
    bins: Vec<usize>,
    #[serde(skip)]
    columns: Vec<usize>,
}

impl ChannelHistogram {
    pub(super) fn from_counts(bins: Vec<usize>, pixels: usize) -> Self {
        let minimum = bins.iter().position(|&n| n != 0).unwrap_or_default() as u16;
        let maximum = bins.iter().rposition(|&n| n != 0).unwrap_or_default() as u16;
        let mut cumulative = 0;
        let median = bins
            .iter()
            .position(|&n| {
                cumulative += n;
                cumulative >= pixels.div_ceil(2)
            })
            .unwrap_or_default() as u16;
        let total: u128 = bins
            .iter()
            .enumerate()
            .map(|(value, &count)| value as u128 * count as u128)
            .sum();
        let columns = bins
            .chunks_exact(bins.len() / (usize::from(u8::MAX) + 1))
            .map(|column| column.iter().sum())
            .collect();
        Self {
            minimum,
            maximum,
            median,
            mean: total as f64 / pixels as f64,
            bins,
            columns,
        }
    }

    /// Returns one count for every possible sample, including empty bins.
    pub fn bins(&self) -> &[usize] {
        &self.bins
    }

    /// Returns 256 counts for display without changing the underlying bins.
    ///
    /// Each column spans one 8-bit value or 256 adjacent 16-bit values in ascending order.
    pub fn columns(&self) -> &[usize] {
        &self.columns
    }

    /// Returns the darkest recorded sample.
    pub fn minimum(&self) -> u16 {
        self.minimum
    }

    /// Returns the brightest recorded sample.
    pub fn maximum(&self) -> u16 {
        self.maximum
    }

    /// Returns the arithmetic mean in native sample units.
    pub fn mean(&self) -> f64 {
        self.mean
    }

    /// Returns the middle sample, taking the lower one for an even pixel count.
    pub fn median(&self) -> u16 {
        self.median
    }
}
