//! Match changes of spacing to the smallest run with the same graphemes.

use crate::Word;
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn fit(original: &[Word], edits: &[&str]) -> Option<Vec<Word>> {
    let mut placed = Vec::with_capacity(edits.len());
    let mut source = original;
    let mut remaining = edits;
    while let (Some(word), Some(&edited)) = (source.first(), remaining.first()) {
        if word.text != edited
            && (word.text.starts_with(edited) || edited.starts_with(&word.text))
            && let Some((before, after)) = common_run(source, remaining)
        {
            place(&source[..before], &remaining[..after], &mut placed)?;
            source = &source[before..];
            remaining = &remaining[after..];
        } else {
            placed.push(Word {
                text: edited.to_owned(),
                bounds: word.bounds,
            });
            source = &source[1..];
            remaining = &remaining[1..];
        }
    }
    if source.is_empty() && remaining.is_empty() {
        Some(placed)
    } else if original.len() == edits.len() {
        // A shared prefix can be a spelling change instead of a new word boundary.
        Some(
            original
                .iter()
                .zip(edits)
                .map(|(word, &edit)| Word {
                    text: edit.to_owned(),
                    bounds: word.bounds,
                })
                .collect(),
        )
    } else {
        None
    }
}

fn clusters<'a>(
    words: impl Iterator<Item = &'a str>,
) -> impl Iterator<Item = (&'a str, Option<usize>)> {
    words.enumerate().flat_map(|(index, word)| {
        word.grapheme_indices(true).map(move |(offset, cluster)| {
            let end = offset + cluster.len() == word.len();
            (cluster, end.then_some(index + 1))
        })
    })
}

// Stop at the first shared boundary, so an unrelated spelling change can follow a split.
fn common_run(source: &[Word], edits: &[&str]) -> Option<(usize, usize)> {
    let before = clusters(source.iter().map(|word| word.text.as_str()));
    let after = clusters(edits.iter().copied());
    for ((a, left), (b, right)) in before.zip(after) {
        if a != b {
            return None;
        }
        if let (Some(old), Some(new)) = (left, right) {
            return Some((old, new));
        }
    }
    None
}

// Partition each original box separately. Never distribute a column gap over a line.
fn place(source: &[Word], edits: &[&str], output: &mut Vec<Word>) -> Option<()> {
    let mut total = 0;
    let boundaries = edits
        .iter()
        .map(|word| {
            total += word.graphemes(true).count();
            total
        })
        .collect::<Vec<_>>();
    let mut ends = boundaries.iter().copied().peekable();
    let mut words = edits.iter();
    let mut offset = 0;
    let mut combined = None;
    for word in source {
        let count = word.text.graphemes(true).count();
        let limit = offset + count;
        let splits = ends.clone().take_while(|&end| end < limit).count();
        let units = count + splits;
        let reverse = splits != 0
            && word.text.contains(stringprep::tables::bidi_r_or_al)
            && !word.text.contains(stringprep::tables::bidi_l);
        let mut start = 0;
        while offset < limit {
            let end = *ends.peek()?;
            let next = end.min(limit);
            let stop = start + (next - offset);
            let (left, right) = if reverse {
                (units - stop, units - start)
            } else {
                (start, stop)
            };
            let piece = portion(word, left, right, units)?;
            combined = Some(match combined {
                Some(bounds) => union(bounds, piece),
                None => piece,
            });
            if next == end {
                output.push(Word {
                    text: (*words.next()?).to_owned(),
                    bounds: combined.take()?,
                });
                ends.next();
            }
            start = stop + 1;
            offset = next;
        }
    }
    (combined.is_none() && words.next().is_none()).then_some(())
}

fn portion(word: &Word, start: usize, stop: usize, units: usize) -> Option<[f32; 4]> {
    if start == 0 && stop == units {
        return Some(word.bounds);
    }
    let [left, top, right, bottom] = word.bounds;
    let edge = |position| match position {
        0 => left,
        last if last == units => right,
        column => left + (right - left) * (column as f32 / units as f32),
    };
    let (a, b) = (edge(start), edge(stop));
    (a < b).then_some([a, top, b, bottom])
}

fn union([l, t, r, b]: [f32; 4], [x, y, u, v]: [f32; 4]) -> [f32; 4] {
    [l.min(x), t.min(y), r.max(u), b.max(v)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, left: f32, right: f32) -> Word {
        Word {
            text: text.to_owned(),
            bounds: [left, 0.1, right, 0.4],
        }
    }

    #[test]
    fn boundaries_follow_whole_graphemes_in_both_directions() {
        let single = [word("a\u{301}日", 0., 0.75)];
        let parts = fit(&single, &["a\u{301}", "日"]).unwrap();
        assert_eq!(parts, [word("a\u{301}", 0., 0.25), word("日", 0.5, 0.75)]);
        assert!(fit(&single, &["a", "\u{301}日"]).is_none());

        let hebrew = [word("אבגד", 0., 1.)];
        assert_eq!(
            fit(&hebrew, &["אב", "גד"]).unwrap(),
            [word("אב", 0.6, 1.), word("גד", 0., 0.4)]
        );
    }

    #[test]
    fn one_spacing_change_does_not_distribute_whitespace_between_columns() {
        let fields = [word("a", 0., 0.125), word("bc", 0.625, 1.)];
        let adjusted = fit(&fields, &["ab", "c"]).unwrap();
        assert_eq!(adjusted, [word("ab", 0., 0.75), word("c", 0.875, 1.)]);
        assert_eq!(fit(&fields, &["abc"]).unwrap(), [word("abc", 0., 1.)]);
        assert!(fit(&fields, &["a", "extra", "bc"]).is_none());
        assert!(fit(&fields, &["red"]).is_none());
        assert!(fit(&[], &["unplaced"]).is_none());
    }

    #[test]
    fn a_repeated_prefix_still_allows_an_ordinary_replacement() {
        let input = [word("one", 0., 0.3), word("two", 0.4, 1.)];
        let result = fit(&input, &["onetwo", "three"]).unwrap();
        assert_eq!(result, [word("onetwo", 0., 0.3), word("three", 0.4, 1.)]);
    }
}
