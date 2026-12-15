//! Write each plane straight into the final image at its original depth.

use super::{Frame, ScannerError};

fn assemble<T: Copy + Default>(
    planes: &[&Frame],
    copy_row: impl Fn(&Frame, &[u8], &mut [T], usize) -> Result<(), ScannerError>,
) -> Result<Vec<T>, ScannerError> {
    let first = planes.first().ok_or(ScannerError::Raster)?;
    let (width, height, _) = first.dimensions()?;
    let row_samples = (width as usize)
        .checked_mul(first.params.channels())
        .and_then(|count| count.checked_mul(planes.len()))
        .ok_or(ScannerError::Raster)?;
    let count = row_samples
        .checked_mul(height as usize)
        .ok_or(ScannerError::Raster)?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(count)
        .map_err(|_| ScannerError::Raster)?;
    output.resize(count, T::default());
    for (channel, plane) in planes.iter().enumerate() {
        let stride = plane.params.bytes_per_line as usize;
        let rows = plane.bytes.chunks_exact(stride);
        for (source, destination) in rows.zip(output.chunks_exact_mut(row_samples)) {
            copy_row(plane, source, &mut destination[channel..], planes.len())?;
        }
    }
    Ok(output)
}

pub(super) fn bytes(planes: &[&Frame]) -> Result<Vec<u8>, ScannerError> {
    assemble(planes, |plane, row, output, step| {
        if plane.params.depth == 1 {
            for (index, sample) in output.iter_mut().step_by(step).enumerate() {
                *sample = plane
                    .binary_sample(row, index)
                    .ok_or(ScannerError::Raster)?;
            }
        } else if plane.params.depth == u8::BITS as i32 {
            let pixels = row
                .get(..output.len().div_ceil(step))
                .ok_or(ScannerError::Raster)?;
            if step == 1 {
                output.copy_from_slice(pixels);
            } else {
                for (sample, value) in output.iter_mut().step_by(step).zip(pixels) {
                    *sample = *value;
                }
            }
        } else {
            return Err(ScannerError::Raster);
        }
        Ok(())
    })
}

pub(super) fn words(planes: &[&Frame]) -> Result<Vec<u16>, ScannerError> {
    assemble(planes, |_, row, output, step| {
        let (words, _) = row.as_chunks::<{ size_of::<u16>() }>();
        let pixels = words
            .get(..output.len().div_ceil(step))
            .ok_or(ScannerError::Raster)?;
        for (sample, word) in output.iter_mut().step_by(step).zip(pixels) {
            *sample = u16::from_ne_bytes(*word);
        }
        Ok(())
    })
}
