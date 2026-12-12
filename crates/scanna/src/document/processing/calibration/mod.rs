//! Fit an affine RGB correction to measured target patches.

use super::sample::Sample;
use crate::document::DocumentError;
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};

mod defaults;
use defaults::{MAX_BYTES, MIN_PIVOT, PRECISION};

type Matrix = [[f64; 4]; 3];

/// A validated RGB transform with three gain coefficients and a bias per channel.
///
/// Coefficients use ten-thousandths internally so saved profiles compare exactly.
/// The JSON matrix and measured patch values use the eight-bit RGB scale.
///
/// # Examples
///
/// ```
/// use scanna::ColorProfile;
///
/// let profile = ColorProfile::fit(&[
///     [[0, 0, 0], [0, 0, 0]],
///     [[200, 0, 0], [210, 0, 0]],
///     [[0, 200, 0], [0, 200, 0]],
///     [[0, 0, 200], [0, 0, 200]],
/// ])?;
/// assert_eq!(profile.correct([100, 25, 30]), [105, 25, 30]);
/// # Ok::<(), scanna::DocumentError>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "Matrix", into = "Matrix")]
pub struct ColorProfile([[i32; 4]; 3]);

impl TryFrom<Matrix> for ColorProfile {
    type Error = DocumentError;

    fn try_from(matrix: Matrix) -> Result<Self, Self::Error> {
        if matrix.iter().any(|row| {
            row[..3].iter().any(|c| !(-8.0..=8.0).contains(c))
                || !(-255.0..=255.0).contains(&row[3])
        }) {
            return Err(DocumentError::InvalidCalibration);
        }
        let profile =
            Self(matrix.map(|row| row.map(|c| (c * f64::from(PRECISION)).round() as i32)));
        let [a, b, c] = Matrix::from(profile);
        let determinant = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        if determinant.abs() < MIN_PIVOT {
            return Err(DocumentError::InvalidCalibration);
        }
        Ok(profile)
    }
}

impl From<ColorProfile> for Matrix {
    fn from(profile: ColorProfile) -> Self {
        profile
            .0
            .map(|row| row.map(|c| f64::from(c) / f64::from(PRECISION)))
    }
}

impl ColorProfile {
    /// Reads a three-row matrix or a JSON object containing measured and reference patches.
    ///
    /// # Errors
    ///
    /// Rejects unreadable files, inputs larger than one MiB and invalid or singular transforms.
    pub fn load(path: &Path) -> Result<Self, DocumentError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Target {
            patches: Vec<[[u8; 3]; 2]>,
        }

        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(DocumentError::ReadCalibration)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(DocumentError::InvalidCalibration);
        }
        if let Ok(target) = serde_json::from_slice::<Target>(&bytes) {
            Self::fit(&target.patches)
        } else {
            serde_json::from_slice(&bytes).map_err(|_| DocumentError::InvalidCalibration)
        }
    }

    /// Fits three least-squares equations from scanned and reference RGB pairs.
    ///
    /// # Errors
    ///
    /// At least four affinely independent samples and a bounded, invertible result are required.
    pub fn fit(patches: &[[[u8; 3]; 2]]) -> Result<Self, DocumentError> {
        let mut system = [[0.; 7]; 4];
        for [sample, reference] in patches {
            let [r, g, b] = sample.map(f64::from);
            let [red, green, blue] = reference.map(f64::from);
            let row = [r, g, b, 1., red, green, blue];
            for (target, factor) in system.iter_mut().zip(row) {
                for (value, input) in target.iter_mut().zip(row) {
                    *value += factor * input;
                }
            }
        }
        // Pivot each row of the normal equations once for all three target channels.
        for col in 0..4 {
            let best = (col..4)
                .max_by(|&i, &j| system[i][col].abs().total_cmp(&system[j][col].abs()))
                .ok_or(DocumentError::InvalidCalibration)?;
            system.swap(col, best);
            let divisor = system[col][col];
            if divisor.abs() < MIN_PIVOT {
                return Err(DocumentError::InvalidCalibration);
            }
            for value in &mut system[col] {
                *value /= divisor;
            }
            let pivot = system[col];
            for (i, row) in system.iter_mut().enumerate() {
                if i != col {
                    let scale = row[col];
                    for (value, factor) in row.iter_mut().zip(pivot) {
                        *value -= scale * factor;
                    }
                }
            }
        }
        let matrix: Matrix = std::array::from_fn(|c| std::array::from_fn(|i| system[i][4 + c]));
        Self::try_from(matrix)
    }

    /// Applies the transform to a pixel and clamps each channel to the eight-bit range.
    pub fn correct(&self, rgb: [u8; 3]) -> [u8; 3] {
        self.map_channels(rgb)
    }

    /// Applies this profile to a 16-bit pixel using the profile's original measurement scale.
    ///
    /// The channel gains stay constant and each unit of bias spans 257 sample values.
    ///
    /// # Examples
    ///
    /// ```
    /// let profile = scanna::ColorProfile::try_from([
    ///     [1., 0., 0., 1.],
    ///     [0., 1., 0., 0.],
    ///     [0., 0., 1., 0.],
    /// ])?;
    /// assert_eq!(profile.correct16([41, 5, 6]), [298, 5, 6]);
    /// # Ok::<(), scanna::DocumentError>(())
    /// ```
    pub fn correct16(&self, rgb: [u16; 3]) -> [u16; 3] {
        self.map_channels(rgb)
    }

    pub(super) fn map_channels<T: Sample>(&self, rgb: [T; 3]) -> [T; 3] {
        // Three maximum gains on a bright 16-bit pixel exceed signed 32-bit arithmetic.
        let [r, g, b] = rgb.map(|v| i64::from(v.into()));
        let scale = i64::from(PRECISION);
        self.0.map(|row| {
            let [x, y, z, offset] = row.map(i64::from);
            let value = x * r + y * g + z * b + offset * i64::from(T::UNIT);
            T::clip(((value + scale / 2) / scale) as i32)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_gains_saturate_without_wrapping_and_offsets_scale_with_depth() {
        let profile =
            ColorProfile::try_from([[8., 8., 8., 255.], [-8., 0., 0., -255.], [0., 0., 1., 1.]])
                .unwrap();
        assert_eq!(
            profile.correct16([u16::MAX, u16::MAX, 42]),
            [u16::MAX, 0, 299]
        );
        assert_eq!(profile.correct([255, 255, 42]), [255, 0, 43]);
    }

    #[test]
    fn target_fit_handles_mixed_channels_and_an_offset() {
        let profile = ColorProfile::fit(&[
            [[10, 10, 10], [10, 12, 10]],
            [[200, 10, 10], [10, 12, 200]],
            [[10, 200, 10], [10, 202, 10]],
            [[10, 10, 200], [200, 12, 10]],
            [[200, 200, 200], [200, 202, 200]],
        ])
        .unwrap();
        assert_eq!(profile.correct([10, 254, 77]), [77, 255, 10]);
        let encoded = serde_json::to_string(&profile).unwrap();
        assert_eq!(
            serde_json::from_str::<ColorProfile>(&encoded).unwrap(),
            profile
        );
    }

    #[test]
    fn bad_matrices_and_repeated_patches_are_rejected() {
        assert!(ColorProfile::try_from([[0.; 4]; 3]).is_err());
        assert!(ColorProfile::try_from([[f64::NAN; 4]; 3]).is_err());
        assert!(ColorProfile::fit(&[[[14; 3]; 2]; 12]).is_err());
    }
}
