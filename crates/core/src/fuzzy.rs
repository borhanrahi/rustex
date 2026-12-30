//! Fuzzy matching for palettes, menus and type-to-filter boxes.
//!
//! A contiguous match (exact, prefix, word start or plain substring) always
//! beats a spread-out one. When the text does not contain the query as a
//! whole, the query's letters may still be found in order - the match scores
//! by how close they sit, how many run together and whether they land on a
//! word boundary. Everything is lowercase-folded and allocation is bounded by
//! the length of the candidate.

use crate::nameindex::name_score;

/// How well `text` answers `query`. Higher is better; `None` means the query
/// is not in the text in any order.
///
/// An empty query matches everything with score 0.
pub fn fuzzy_score(text: &str, query: &str) -> Option<i32> {
    let query = query.trim();
    if query.is_empty() {
        return Some(0);
    }
    // A contiguous match wins, and by more than a spread-out one can score.
    if let Some(base) = name_score(text, query) {
        return Some(base + 200);
    }
    let letters: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let mut cursor = 0usize;
    let mut score = 0i32;
    let mut previous: Option<usize> = None;
    let mut run = 0i32;
    for wanted in query.chars().flat_map(char::to_lowercase) {
        if wanted.is_whitespace() {
            continue;
        }
        let position = (cursor..letters.len()).find(|&index| letters[index] == wanted)?;
        score += 10;
        match previous {
            Some(last) if position == last + 1 => {
                run += 1;
                score += 8 + run.min(4);
            }
            Some(last) => {
                run = 0;
                score -= (position - last - 1).min(10) as i32;
            }
            None => score -= position.min(10) as i32,
        }
        let at_boundary = position == 0 || !letters[position - 1].is_alphanumeric();
        if at_boundary {
            score += 6;
        }
        previous = Some(position);
        cursor = position + 1;
    }
    Some(score.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_matches_everything() {
        assert_eq!(fuzzy_score("Rename", ""), Some(0));
        assert_eq!(fuzzy_score("Rename", "   "), Some(0));
    }

    #[test]
    fn a_contiguous_match_beats_a_spread_one() {
        let contiguous = fuzzy_score("New folder", "fold").unwrap();
        let spread = fuzzy_score("New folder", "nfr").unwrap();
        assert!(contiguous > spread, "{contiguous} <= {spread}");
    }

    #[test]
    fn letters_out_of_order_do_not_match() {
        assert_eq!(fuzzy_score("Rename", "emr"), None);
        assert_eq!(fuzzy_score("Rename", "xyz"), None);
    }

    #[test]
    fn initials_reach_a_phrase() {
        assert!(fuzzy_score("Move to Recycle Bin", "mtrb").is_some());
        assert!(fuzzy_score("Move to Recycle Bin", "bin").is_some());
    }

    #[test]
    fn case_is_folded() {
        assert_eq!(
            fuzzy_score("New folder", "nf"),
            fuzzy_score("NEW FOLDER", "NF")
        );
    }

    #[test]
    fn a_word_start_scores_above_the_middle() {
        let start = fuzzy_score("Go to folder", "fo").unwrap();
        let middle = fuzzy_score("Confocal", "fo").unwrap();
        assert!(start > middle, "{start} <= {middle}");
    }
}
