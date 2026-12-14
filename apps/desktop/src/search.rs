use crate::agenda::normalize;

// The lowest rank: matched only by forgiving a typo.
pub const TYPO: u8 = 1;

// The list normalizes the query once for all items.
pub fn score(query: &str, text: &str) -> Option<u8> {
    if query.is_empty() {
        return Some(0);
    }
    let text = normalize(text);
    if text.starts_with(query) {
        return Some(6);
    }
    if text.contains(query) {
        let boundary = text
            .match_indices(query)
            .any(|(at, _)| text[..at].ends_with(separator));
        return Some(if boundary { 5 } else { 4 });
    }
    let words: Vec<_> = text.split(separator).filter(|s| !s.is_empty()).collect();
    let terms: Vec<_> = query.split(separator).filter(|s| !s.is_empty()).collect();
    if terms.is_empty() {
        return None;
    }
    if terms.iter().all(|q| words.iter().any(|w| w.starts_with(q))) {
        return Some(3);
    }
    if query.chars().count() >= 2
        && query.chars().all(char::is_alphabetic)
        && words
            .iter()
            .filter_map(|w| w.chars().next())
            .collect::<String>()
            .contains(query)
    {
        return Some(2);
    }
    terms
        .iter()
        .all(|q| {
            let chars: Vec<_> = q.chars().collect();
            let edits = match chars.len() {
                0..=3 => 0,
                _ if q.contains(char::is_numeric) => 0,
                4..=7 => 1,
                _ => 2,
            };
            words.iter().any(|w| {
                if edits == 0 {
                    w.starts_with(q)
                } else {
                    near_prefix(
                        &chars,
                        &w.chars().take(chars.len() + edits).collect::<Vec<_>>(),
                        edits,
                    )
                }
            })
        })
        .then_some(TYPO)
}

fn separator(c: char) -> bool {
    !c.is_alphanumeric()
}

// Branch only at a mismatch, at most twice.
fn near_prefix(mut q: &[char], mut w: &[char], edits: usize) -> bool {
    while !q.is_empty() && q.first() == w.first() {
        q = &q[1..];
        w = &w[1..];
    }
    if q.len() <= edits {
        return true;
    }
    if edits == 0 || q.len() > w.len() + edits {
        return false;
    }
    let left = edits - 1;
    near_prefix(&q[1..], &w[1..], left)
        || near_prefix(&q[1..], w, left)
        || near_prefix(q, &w[1..], left)
        || (w.len() >= 2 && q[0] == w[1] && q[1] == w[0] && near_prefix(&q[2..], &w[2..], left))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_matches() {
        assert_eq!(score("", "Bài"), Some(0));
        assert_eq!(score("bai", "Bài tập"), Some(6));
        assert_eq!(score("bai", "Nộp-bài"), Some(5));
        assert_eq!(score("ai", "Bài"), Some(4));
        assert_eq!(score("nhi phan cay", "Cây tìm kiếm nhị phân"), Some(3));
        assert_eq!(score("ki,ca", "Cây-tìm.kiếm"), Some(3));
        assert_eq!(score("ctdl", "Cấu trúc dữ liệu"), Some(2));
        assert_eq!(score("nmcnpm", "Nhập môn công nghệ phần mềm"), Some(2));
        assert_eq!(score("kiem", "Kiếm"), Some(6));
        assert_eq!(score("xyz", "Kiếm"), None);
        assert_eq!(score("!", "Kiếm"), None);
    }

    #[test]
    fn bounded_typos() {
        for q in ["algro", "algr", "alxgo", "alxo", "alxoritx"] {
            assert_eq!(score(q, "algorithm"), Some(1), "{q}");
        }
        assert_eq!(score("alxorit", "algorithm"), Some(1));
        assert_eq!(score("alxorxt", "algorithm"), None);
        assert_eq!(score("猫犬鳥", "猫犬魚"), None);
        assert_eq!(score("lab 05", "Lab 04"), None);
        assert_eq!(score("lab05", "Lab04"), None);
        assert_eq!(score("lab alxro", "Lab algorithm"), None);
    }
}
