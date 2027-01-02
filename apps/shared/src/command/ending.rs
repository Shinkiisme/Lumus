// "Kết thúc môn Quang học", "đánh dấu tất cả các môn đã kết thúc trừ Giải tích", "mở lại môn ...".
// shortcut: read by patterns, as the trained readers have no such request; teach them it when
// they are trained again.
use super::{World, flat, matching, polite, question, read, refuse};

#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    // Every course but these.
    AllBut(Vec<String>),
    Named(Vec<String>),
    // One name that fits several courses.
    OneOf(Vec<String>),
    // "Môn này".
    Here,
    Unsaid,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Ending {
    // false opens the courses again.
    pub end: bool,
    pub which: Which,
    // "Mở lại môn X" means this only for a course that was ended.
    pub only_ended: bool,
}

// Words of the request itself, never a course: "cac" is not "Cơ sở An toàn C...".
const OWN: &str = "danh dau tat ca cac het moi nhung toan bo mon hoc phan da ket thuc xong roi giup minh gium dum ho nhe nha di luon voi cho bo go huy mo lai tru ngoai qua lumus oi a la nay con chua thi nghi han khong buoi nao nua hoc";

// Cheap: whether the list of courses is worth loading for this sentence.
pub fn about_ending(text: &str) -> bool {
    let f = flat(text);
    [
        "ket thuc",
        "hoc xong",
        "mo lai",
        "nghi luon",
        "nghi han",
        "nghi roi",
        "khong con buoi",
        "khong con hoc",
        "het hoc",
        "het buoi",
    ]
    .iter()
    .any(|w| f.contains(w))
}

// `world.courses` are the courses of this term.
pub fn ending(text: &str, world: &World) -> Option<Ending> {
    if !about_ending(text) {
        return None;
    }
    let (original, stops) = read::tokens(text);
    let refuse::Said::Words(words, _) = refuse::listen(original.clone(), stops, world) else {
        return None;
    };
    let words: Vec<String> = words.iter().map(|w| flat(w)).collect();
    // "..., còn Quang học thì chưa" leaves one out.
    let left_out = super::re!(r"\bcon (?:\S+ ){1,10}(?:thi|van) chua$").is_match(&words.join(" "));
    if question(&flat(text)) && !polite(&original) && !left_out {
        return None;
    }
    // The surest names first, each word in one of them only.
    let mut hits = matching::courses(&words, world);
    hits.retain(|h| {
        let own = |w: &String| OWN.split(' ').any(|o| o == w);
        let all = words.get(h.span.end).is_some_and(|w| w == "bo") && words[h.span.start] == "toan";
        h.score > 0.6
            && !(words[h.span.clone()].iter().all(own) && (h.span.len() > 1 || all))
            && !(h.span.len() == 1 && own(&words[h.span.start]) && words[h.span.start] != "toan")
    });
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut names: Vec<(std::ops::Range<usize>, Vec<String>, f64)> = vec![];
    for h in hits {
        let over = |s: &std::ops::Range<usize>| s.start < h.span.end && h.span.start < s.end;
        match names.iter_mut().find(|n| over(&n.0)) {
            None => names.push((h.span.clone(), vec![h.name.to_owned()], h.score)),
            Some((span, rivals, score))
                if *span == h.span
                    && *score - h.score < 0.05
                    && rivals.iter().all(|r| r != h.name) =>
            {
                rivals.push(h.name.to_owned())
            }
            Some(_) => {}
        }
    }
    names.sort_by_key(|n| n.0.start);
    // "Giải tích" is that course and not "Giải tích 2"; "- CNTN2024" after a name is its class.
    for (span, rivals, _) in &mut names {
        let said = words[span.clone()].join(" ");
        let exact = |n: &String| flat(n).split(['-', '(']).next().unwrap_or("").trim() == said;
        if rivals.iter().filter(|n| exact(n)).count() == 1 {
            rivals.retain(exact);
        }
    }
    // The sentence without its names, so a course name cannot look like a part of the request.
    let mut rest: Vec<&str> = vec![];
    let mut at = vec![];
    for (i, w) in words.iter().enumerate() {
        match names.iter().find(|n| n.0.contains(&i)) {
            Some(n) if n.0.start == i => {
                at.push(rest.len());
                rest.push("@")
            }
            Some(_) => {}
            None => rest.push(w),
        }
    }
    // "Hết học phần", "hết học phí": the "học" here is not the lessons.
    let line = rest.join(" ").replace("hoc phan", "mon");
    if super::re!(r"\bhoc (?:phi|bong|lieu)\b").is_match(&line) {
        return None;
    }
    // "Môn này nghỉ luôn rồi", "môn Quang học không còn buổi nào": no more lessons of the course.
    let none_left = super::re!(
        r"\b(?:khong con|het) (?:(?:buoi|hoc|nao|nua|roi) )*(?:buoi|hoc|nao|nua|roi)\b|\bnghi (?:hoc )?(?:luon|han|roi)\b"
    );
    let rested = none_left.is_match(&line) && !rest.contains(&"chua");
    let line = if rested {
        none_left.replace_all(&line, "").into_owned()
    } else {
        line
    };
    let other = super::re!(
        r"\b(?:nhac|buoi|tiet|bai|viec|deadline|ca (?:hoc|thi|nay|do|sang|chieu)|khi|luc|tuan|thang|ngay|mai|ky|lam sao|cach|kieu gi|the nao|o dau|bao gio|nao|bao nhieu|tai sao)\b|\b[0-9]+ ?(?:h|g|gio|phut)\b|\b[0-9]+h[0-9]*\b"
    );
    let course = super::re!(r"\b(?:mon|hoc phan)\b|@");
    if other.is_match(&line) || !course.is_match(&line) {
        return None;
    }
    let undo = super::re!(
        r"\b(?:bo|go|huy|xoa) (?:(?:cai|trang thai|danh|dau|tick|da|la) )*ket thuc\b|\b(?:bo|go|huy|xoa) (?:danh )?dau (?:\S+ ){0,6}ket thuc\b"
    );
    let again = super::re!(r"\bmo lai (?:\S+ ){0,3}(?:mon\b|hoc phan\b|@)");
    let finish = super::re!(
        r"\b(?:danh dau|cho|dat|de|tick|xem nhu|coi nhu) (?:\S+ ){0,14}(?:ket thuc|hoc xong)\b|^(?:(?:lumus|oi|a|nay|ban|giup|minh|toi|tui|em|nho|hay|ho|gium|dum|voi|tu|cu|ok) )*ket thuc\b"
    );
    let (end, only_ended) = if undo.is_match(&line) {
        (false, false)
    } else if again.is_match(&line) {
        (false, true)
    } else if rested || finish.is_match(&line) {
        (true, false)
    } else {
        return None;
    };
    let all = super::re!(r"\b(?:tat ca|toan bo|het|moi|cac mon|cac hoc phan|nhung mon)\b")
        .is_match(&line);
    let not_yet = end && rest.contains(&"chua");
    let but = rest.iter().enumerate().position(|(i, w)| {
        *w == "tru"
            || *w == "ngoai"
            || *w == "bo" && rest.get(i + 1) == Some(&"qua")
            || *w == "con" && not_yet
    });
    let which = match but {
        Some(k) => {
            let (before, after): (Vec<_>, Vec<_>) =
                names.into_iter().zip(at).partition(|(_, i)| *i < k);
            let flat = |list: Vec<((_, Vec<String>, _), usize)>| -> Vec<String> {
                list.into_iter().flat_map(|((_, n, _), _)| n).collect()
            };
            // A course left out by a name Lumus does not know must not be ended.
            if after.is_empty() {
                Which::Unsaid
            } else if before.is_empty() {
                Which::AllBut(flat(after))
            } else {
                Which::Named(flat(before))
            }
        }
        None if not_yet => Which::Unsaid,
        None if !names.is_empty() => {
            if names.iter().all(|n| n.1.len() == 1) {
                let mut list: Vec<_> = names.into_iter().flat_map(|n| n.1).collect();
                list.dedup();
                Which::Named(list)
            } else if names.len() == 1 {
                Which::OneOf(names.remove(0).1)
            } else {
                Which::Unsaid
            }
        }
        None if all => Which::AllBut(vec![]),
        None if super::re!(r"\b(?:mon|hoc phan) nay\b").is_match(&line) => Which::Here,
        None => Which::Unsaid,
    };
    Some(Ending {
        end,
        which,
        only_ended,
    })
}
