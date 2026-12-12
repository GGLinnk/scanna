use super::{Word, defaults::COLUMNS};
use std::io;

pub(super) fn decode(text: &str, (width, height): (u32, u32)) -> io::Result<Vec<Vec<Word>>> {
    let mut rows = text.lines();
    if !rows
        .next()
        .is_some_and(|s| s.starts_with("level\tpage_num\tblock_num\t"))
        || width == 0
        || height == 0
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut lines = Vec::<Vec<Word>>::new();
    let mut previous = None;
    for row in rows.filter(|row| row.starts_with("5\t")) {
        let fields = row.splitn(COLUMNS, '\t').collect::<Vec<_>>();
        let Ok([_, page, block, paragraph, line, _, x, y, w, h, _, word]) =
            <[&str; COLUMNS]>::try_from(fields)
        else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        let number = |s: &str| {
            s.parse::<u32>()
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))
        };
        let (x, y, w, h) = (number(x)?, number(y)?, number(w)?, number(h)?);
        if word.trim().is_empty() || w == 0 || h == 0 || x >= width || y >= height {
            continue;
        }
        let key = [page, block, paragraph, line];
        if previous != Some(key) {
            lines.push(Vec::new());
            previous = Some(key);
        }
        let target = lines.last_mut().ok_or(io::ErrorKind::InvalidData)?;
        target.push(Word {
            text: word.trim().into(),
            bounds: [
                x as f32 / width as f32,
                y as f32 / height as f32,
                x.saturating_add(w).min(width) as f32 / width as f32,
                y.saturating_add(h).min(height) as f32 / height as f32,
            ],
        });
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_coordinates_and_reading_order_survive_accents_and_new_blocks() {
        let header = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext";
        let rows = format!(
            "{header}\n5\t1\t1\t1\t1\t1\t5\t10\t50\t10\t97\tÉté\n5\t1\t1\t1\t1\t2\t60\t10\t50\t10\t89\t2026\n5\t1\t2\t1\t1\t1\t10\t50\t40\t20\t95\t東京"
        );
        let result = decode(&rows, (100, 100)).unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0][0].text, "Été");
        assert_eq!(result[0][1].bounds, [0.6, 0.1, 1., 0.2]);
        assert_eq!(result[1][0].text, "東京");
        assert!(decode("invalid response", (1, 1)).is_err());
    }
}
