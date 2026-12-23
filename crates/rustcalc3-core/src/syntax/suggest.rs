//! "Did you mean" suggestions (spec §6.1): the closest name within edit distance 2.

/// Edit distance over chars, counting a swap of two neighbouring chars as one edit (optimal
/// string alignment), so that `sni` is one edit from `sin`.
pub(crate) fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let width = b.len() + 1;
    let mut d = vec![0_usize; (a.len() + 1) * width];
    for i in 0..=a.len() {
        d[i * width] = i;
    }
    for (j, cell) in d.iter_mut().enumerate().take(width) {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[(i - 1) * width + j] + 1)
                .min(d[i * width + j - 1] + 1)
                .min(d[(i - 1) * width + j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[(i - 2) * width + j - 2] + 1);
            }
            d[i * width + j] = best;
        }
    }
    d[a.len() * width + b.len()]
}

/// The edit distance of `a` and `b` if it can be at most `limit`, otherwise `usize::MAX`. The
/// distance is at least the difference in length, so a candidate of very different length is
/// skipped without filling the table.
pub(crate) fn distance_within(a: &str, b: &str, limit: usize) -> usize {
    if a.chars().count().abs_diff(b.chars().count()) > limit {
        return usize::MAX;
    }
    distance(a, b)
}

/// The candidate closest to `word`, if it is within distance 2 and closer than the length of
/// `word` (so that `x` does not suggest `e`). Ties go to the earlier candidate.
pub(crate) fn closest<'a>(
    word: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    closest_by(word, candidates.into_iter().map(|c| (c, c)))
}

/// Like [`closest`], with a separate text to compare and text to show for each candidate.
pub(crate) fn closest_by<'a, S: AsRef<str>>(
    word: &str,
    candidates: impl IntoIterator<Item = (S, &'a str)>,
) -> Option<&'a str> {
    let limit = 2.min(word.chars().count().saturating_sub(1));
    let mut best: Option<(usize, &'a str)> = None;
    for (compare, show) in candidates {
        let d = distance_within(word, compare.as_ref(), limit);
        if d > 0 && d <= limit && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, show));
        }
    }
    best.map(|(_, s)| s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances() {
        assert_eq!(distance("pie", "pi"), 1);
        assert_eq!(distance("sni", "sin"), 1);
        assert_eq!(distance("kitten", "sitting"), 3);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("µs", "us"), 1);
    }

    #[test]
    fn distance_within_skips_only_what_is_too_far() {
        assert_eq!(distance_within("pie", "pi", 2), 1);
        assert_eq!(distance_within("pi", "kilometre", 2), usize::MAX);
        assert_eq!(distance_within("ab", "abcd", 2), 2);
        assert_eq!(distance_within("ab", "abcde", 2), usize::MAX);
    }

    #[test]
    fn closest_picks_the_nearest_then_the_first() {
        assert_eq!(closest("pie", ["phi", "pi"]), Some("pi"));
        assert_eq!(closest("ab", ["ax", "ay"]), Some("ax"));
        assert_eq!(closest("x", ["e"]), None);
        assert_eq!(closest("frobnicate", ["set", "help"]), None);
    }
}
