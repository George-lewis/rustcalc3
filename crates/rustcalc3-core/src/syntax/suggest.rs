//! "Did you mean" suggestions (spec §6.1): the closest name within edit distance 2.

/// Edit distance over chars, counting a swap of two neighbouring chars as one edit (optimal
/// string alignment), so that `sni` is one edit from `sin`. The plain version: the tests check
/// [`Matcher`] against it.
#[cfg(test)]
fn distance(a: &str, b: &str) -> usize {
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

/// Compares one word with many candidates by edit distance over chars, counting a swap of two
/// neighbouring chars as one edit (optimal string alignment), so that `sni` is one edit from
/// `sin`. Distances past a limit are not worked out. It reuses its buffers, so that a candidate
/// costs no allocation.
pub(crate) struct Matcher {
    word: Vec<char>,
    limit: usize,
    candidate: Vec<char>,
    /// Rows i − 2, i − 1 and i of the table.
    rows: [Vec<usize>; 3],
}

impl Matcher {
    pub(crate) fn new(word: &str, limit: usize) -> Self {
        Self {
            word: word.chars().collect(),
            limit,
            candidate: Vec::new(),
            rows: Default::default(),
        }
    }

    /// The distance of the word and the chars of `candidate` if it is at most the limit,
    /// otherwise `usize::MAX`. The distance is at least the difference in length, so a
    /// candidate of very different length is skipped without filling the table; and it stops
    /// once two rows in a row are past the limit, since later rows cannot come back under it.
    pub(crate) fn distance(&mut self, candidate: impl Iterator<Item = char>) -> usize {
        let (a, limit) = (&self.word, self.limit);
        let b = &mut self.candidate;
        b.clear();
        b.extend(candidate);
        if a.len().abs_diff(b.len()) > limit {
            return usize::MAX;
        }
        let width = b.len() + 1;
        let [two, one, row] = &mut self.rows;
        for r in [&mut *two, &mut *one, &mut *row] {
            r.clear();
            r.resize(width, 0);
        }
        for (j, cell) in one.iter_mut().enumerate() {
            *cell = j;
        }
        let mut previous_past = false;
        for i in 1..=a.len() {
            row[0] = i;
            for j in 1..=b.len() {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                let mut best = (one[j] + 1).min(row[j - 1] + 1).min(one[j - 1] + cost);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    best = best.min(two[j - 2] + 1);
                }
                row[j] = best;
            }
            let past = row.iter().all(|&d| d > limit);
            if past && previous_past {
                return usize::MAX;
            }
            previous_past = past;
            // Rotate: row i − 1 becomes i − 2, row i becomes i − 1.
            std::mem::swap(two, one);
            std::mem::swap(one, row);
        }
        let d = one[b.len()];
        if d <= limit { d } else { usize::MAX }
    }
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
    let mut matcher = Matcher::new(word, limit);
    let mut best: Option<(usize, &'a str)> = None;
    for (compare, show) in candidates {
        let d = matcher.distance(compare.as_ref().chars());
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
    fn matcher_skips_only_what_is_too_far() {
        let within = |a: &str, b: &str, limit| Matcher::new(a, limit).distance(b.chars());
        assert_eq!(within("pie", "pi", 2), 1);
        assert_eq!(within("pi", "kilometre", 2), usize::MAX);
        assert_eq!(within("ab", "abcd", 2), 2);
        assert_eq!(within("ab", "abcde", 2), usize::MAX);
        assert_eq!(within("sni", "sin", 0), usize::MAX);
    }

    /// The matcher gives `distance` whenever that is within the limit, for every pair of short
    /// words over a small alphabet, one matcher reused for all candidates.
    #[test]
    fn matcher_agrees_with_distance() {
        let mut words = vec![String::new()];
        for _ in 0..4 {
            let longer: Vec<String> = words
                .iter()
                .filter(|w| w.len() == words.last().map_or(0, String::len))
                .flat_map(|w| ["a", "b", "c"].map(|c| format!("{w}{c}")))
                .collect();
            words.extend(longer);
        }
        for a in &words {
            for limit in 0..=2 {
                let mut m = Matcher::new(a, limit);
                for b in &words {
                    let d = distance(a, b);
                    let expected = if d <= limit { d } else { usize::MAX };
                    assert_eq!(m.distance(b.chars()), expected, "{a:?} {b:?} {limit}");
                }
            }
        }
    }

    #[test]
    fn closest_picks_the_nearest_then_the_first() {
        assert_eq!(closest("pie", ["phi", "pi"]), Some("pi"));
        assert_eq!(closest("ab", ["ax", "ay"]), Some("ax"));
        assert_eq!(closest("x", ["e"]), None);
        assert_eq!(closest("frobnicate", ["set", "help"]), None);
    }
}
