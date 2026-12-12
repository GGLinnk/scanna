pub(super) fn fit(image: [i32; 2], paper: [i32; 2], dpi: [i32; 2]) -> Option<[i32; 4]> {
    if image
        .into_iter()
        .chain(paper)
        .chain(dpi)
        .any(|axis| axis <= 0)
    {
        return None;
    }
    let [width, height] = image.map(f64::from);
    let [paper_width, paper_height] = paper.map(f64::from);
    let [dpi_x, dpi_y] = dpi.map(f64::from);
    let scale = (paper_width / (width * dpi_x)).min(paper_height / (height * dpi_y));
    let dest_width = (width * dpi_x * scale).round() as i32;
    let dest_height = (height * dpi_y * scale).round() as i32;
    let dest_width = dest_width.clamp(1, paper[0]);
    let dest_height = dest_height.clamp(1, paper[1]);
    Some([
        (paper[0] - dest_width) / 2,
        (paper[1] - dest_height) / 2,
        dest_width,
        dest_height,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_fits_and_centers_a_page_at_different_axis_resolutions() {
        assert_eq!(
            fit([200, 200], [1800, 3600], [300, 600]),
            Some([0, 0, 1800, 3600])
        );
        assert_eq!(
            fit([200, 100], [1000, 1000], [300, 300]),
            Some([0, 250, 1000, 500])
        );
        assert_eq!(fit([200, 100], [0, 1000], [300, 300]), None);
    }
}
