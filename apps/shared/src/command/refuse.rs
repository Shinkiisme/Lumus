// "Đừng dời Toán", "khỏi nhắc", "có nghỉ đâu": takes out what the student does not want done, so
// that only a request that is still there gets a card.
use super::{World, flat, matching, read};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub(super) enum Said {
    // What is left to do, with the places of the commas.
    Words(Vec<String>, Vec<usize>),
    // "Đừng nhắc sau 11 giờ đêm" asks for quiet hours, nothing else.
    Hush,
    Refused,
}

const VERBS: &str = "dời đổi chuyển huỷ hủy xoá xóa nghỉ cúp nhắc báo kêu bật tắt mở thêm tạo đặt lưu hẹn sửa chỉnh đánh tick check gạch ghi note tải lấy tìm thay hoàn undo trả gửi phiền gia kéo lùi cập set cài add hiện reo rung dẹp làm hoãn off";
const MOVES: &str = "dời đổi chuyển nhắc hẹn đặt sửa chỉnh kéo lùi";
const LOUD: &str = "nhắc báo kêu phiền gửi reo rung";
const TICKS: &str = "đánh tick tích check gạch";
const NOT_YET: &str = "dời đổi chuyển huỷ hủy nghỉ hoãn off";
// Words that can stand between the refusal and its verb.
const BETWEEN: &str = "có mà tính định cần phải nên được cho ai chuyện lo tự động ý bảo nói kêu biểu giúp muốn hề bị làm vội hãy bấm nhấn ấn";
pub(super) const PARTICLES: &str =
    "nha nhé nhe đi đâu nữa ạ á a nghen hen luôn mà vậy đó gì hết cả lumus ơi";

// A typed word without marks matches any of them; a marked one only itself.
pub(super) fn is(word: &str, list: &str) -> bool {
    let plain = |w: &str| {
        (w.nfd().filter(|c| !is_combining_mark(*c)))
            .map(|c| if c == 'đ' { 'd' } else { c })
            .eq(word.chars())
    };
    list.split(' ')
        .any(|w| w == word || word.is_ascii() && plain(w))
}

pub(super) fn verb(word: &str) -> bool {
    is(word, VERBS)
}

// `later`: "khoan" starts a refusal here ("khoan đánh dấu"), not a correction.
fn refusal(w: &[String], i: usize, end: usize, later: bool) -> Option<usize> {
    let at = |k: usize| if k < end { w[k].as_str() } else { "" };
    let soft = is(at(i), "chưa") && !is(at(i + 1), "cần");
    let strong = is(at(i), "đừng khỏi")
        || is(at(i), "chưa") && !soft
        || at(i) == "khoan" && later && (is(at(i + 1), VERBS) || is(at(i + 1), "hãy vội"));
    let refuses = strong
        || soft
        || is(at(i), "không ko k hông hong hổng hok hk hem kg chẳng")
        || is(at(i), "đâu") && is(at(i + 1), "có cần phải")
        || is(at(i), "ai") && is(at(i + 1), "bảo nói kêu cho biểu")
        || is(at(i), "có") && is(at(end - 1), "đâu") && !is(at(end.max(2) - 2), "ở đánh");
    if !refuses {
        return None;
    }
    let start = i + 1;
    // "Đừng quên", "đừng để trễ", "đúng rồi" typed without marks.
    if at(i) == "dung" && i > 0 && matches!(w[i - 1].as_str(), "moi" | "la" | "cho") {
        return None;
    }
    if at(i) == "dung" && is(at(i + 1), "rồi r vậy không k hen đó thế") {
        return None;
    }
    let mut k = start;
    while k < end && k < start + 5 {
        if is(at(k), "để quên") {
            return None;
        }
        // "Tích" ticks work off, but it is also in "tích phân".
        if (is(at(k), if soft { NOT_YET } else { VERBS }) || k == start && is(at(k), "tích"))
            && !(is(at(k), BETWEEN) && is(at(k + 1), VERBS))
        {
            return Some(k);
        }
        if !is(at(k), BETWEEN) {
            break;
        }
        k += 1;
    }
    let bare = strong || is(at(start), "cần");
    (bare && (k..end).all(|k| is(at(k), PARTICLES))).then_some(end)
}

// Where the refused part ends: at a comma, or at "mà", "chỉ", "còn", "nhưng", "chứ" with more after.
fn ends(w: &[String], from: usize, stops: &[usize]) -> usize {
    let stop = (stops.iter().copied())
        .find(|&s| s > from)
        .unwrap_or(w.len());
    (from + 1..stop)
        .find(|&k| {
            is(&w[k], "mà nhưng còn chứ") && stop - k > 2
                || w[k] == "chỉ"
                || w[k] == "chi" && w.get(k + 1).is_some_and(|v| is(v, VERBS))
        })
        .unwrap_or(stop)
}

fn pointless(w: &[String]) -> bool {
    let f = w.iter().map(|x| flat(x)).collect::<Vec<_>>().join(" ");
    let twice = re!(r"\b(\w+) (?:gi|dau) ma (\w+)\b").captures(&f);
    twice.is_some_and(|m| m[1] == m[2])
        || w.iter().any(|x| is(x, VERBS))
            && re!(r"\blam (?:gi|chi)(?: (?:nua|vay|dau))?$").is_match(&f)
}

// "Học" is asked about only when it is called off; else it is in a course name.
pub(super) fn asks(w: &[String]) -> bool {
    let off = |v: &[String]| is(&v[0], "khỏi không nghỉ phải") && is(&v[1], "học thi lên tới đi");
    acts(w) || w.iter().any(|w| is(w, "nộp xong quay")) || w.windows(2).any(off)
}

// Whether something is asked for. "Thông báo" is a thing, not "báo".
pub(super) fn acts(w: &[String]) -> bool {
    (0..w.len()).any(|i| verb(&w[i]) && !(i > 0 && is(&w[i - 1], "thông")))
}

pub(super) fn listen(mut words: Vec<String>, mut stops: Vec<usize>, world: &World) -> Said {
    let mut refused = false;
    // "Đừng quên nhắc mình" is "nhắc mình".
    if let Some(i) =
        (words.windows(3)).position(|w| is(&w[0], "đừng") && is(&w[1], "quên") && is(&w[2], VERBS))
    {
        words.drain(i..i + 2);
        stops.retain(|&s| s <= i || s > i + 2);
        (stops.iter_mut().filter(|s| **s > i)).for_each(|s| *s -= 2);
    }
    // "..., mà thôi", "..., thôi để mình coi lại" takes everything back, unless a request follows.
    let off = (2..words.len()).rev().find(|&i| {
        is(&words[i], "thôi") && (is(&words[i - 1], "à mà rồi lại") || stops.contains(&i))
    });
    if let Some(i) = off {
        let flat = |w: &[String]| w.iter().map(|w| flat(w)).collect::<Vec<_>>().join(" ");
        let only = re!(r"\b(?:chi|buoi nay|lan nay|tuan nay|mot lan) (?:\w+ )?ma$");
        if !asks(&words[i + 1..])
            && !read::detail(&flat(&words[i + 1..]), world.now.date())
            && read::duration(&flat(&words[i + 1..]), false).is_none()
            && !only.is_match(&flat(&words[..i]))
        {
            return Said::Refused;
        }
    }
    // "Bỏ ý đó đi" takes it back as well.
    let f = words.iter().map(|w| flat(w)).collect::<Vec<_>>().join(" ");
    let idea = re!(
        r"\b(?:bo|dep|huy) (?:cai |luon )?(?:y|y dinh|y tuong|yeu cau|lenh) (?:do|nay|kia|vua roi|hoi nay|luc nay)\b"
    );
    if idea
        .find(&f)
        .is_some_and(|m| !acts(&words[f[..m.end()].split(' ').count()..]))
    {
        return Said::Refused;
    }
    // "Giờ thi y nguyên": nothing changed.
    let same = re!(r"\b(?:y nguyen|van (?:y )?nhu cu|van giu nguyen|khong doi gi)\b");
    if same.is_match(&f) && !words.iter().any(|w| is(w, "dời đổi chuyển sửa nhắc")) {
        return Said::Refused;
    }
    // "Không phải lớp OOP bị huỷ đâu".
    if words.len() > 3 && is(&words[0], "không ko k hông") && is(&words[1], "phải") {
        let clause = stops.first().copied().unwrap_or(words.len());
        if clause > 3 && is(&words[clause - 1], "đâu") && !acts(&words[clause..]) {
            return Said::Refused;
        }
    }
    let mut i = 0;
    while i < words.len() {
        let clause = (stops.iter().copied())
            .find(|&s| s > i)
            .unwrap_or(words.len());
        let begins = i == 0 || stops.contains(&i);
        let (verb, end) = if begins && pointless(&words[i..clause]) {
            (i, clause)
        } else if let Some(v) = {
            let rest = words[i..clause]
                .iter()
                .map(|w| flat(w))
                .collect::<Vec<_>>()
                .join(" ");
            let later = begins && !read::detail(&rest, world.now.date());
            refusal(&words, i, clause, later)
        } {
            (
                v,
                if v < clause {
                    ends(&words, v, &stops)
                } else {
                    clause
                },
            )
        } else {
            i += 1;
            continue;
        };
        let gone = words[i..end].to_vec();
        let f = gone.iter().map(|w| flat(w)).collect::<Vec<_>>().join(" ");
        let mut rest = end;
        while rest < words.len() && is(&words[rest], "mà nhưng còn chứ") {
            rest += 1;
        }
        let after = &words[rest..];
        let loud = words.get(verb).is_some_and(|v| {
            is(v, LOUD) || is(v, "làm") && words.get(verb + 1).is_some_and(|w| is(w, "phiền"))
        });
        let hours = |w: &[String]| {
            let f = w.iter().map(|w| flat(w)).collect::<Vec<_>>().join(" ");
            !read::clocks(&f).is_empty()
        };
        if loud
            && !asks(after)
            && (f.contains("phien")
                || hours(&words[..i]) && !asks(&words[..i])
                || re!(r"\b(sau|tu|luc|khi|toi nay|dem|ngu|trong)\b").is_match(&f)
                    && !re!(r"\btruoc\b").is_match(&f))
        {
            return Said::Hush;
        }
        // "Đừng báo gì sau 22 giờ, và mở lịch": the first part is a request too.
        if loud && acts(after) && hours(&words[i..end]) && re!(r"\b(?:sau|tu|luc)\b").is_match(&f) {
            words.splice(i..=verb, ["tắt", "thông", "báo"].map(String::from));
            for s in stops.iter_mut().filter(|s| **s > verb) {
                *s = *s + 3 - (verb + 1 - i)
            }
            i = end + 3 - (verb + 1 - i);
            continue;
        }
        // "Dời Toán qua thứ sáu, mà thôi khỏi dời" takes the first part back too.
        let verbs = |w: &String| is(w, VERBS) || is(w, "tick xong");
        let before = words[..i].iter().any(verbs);
        let names = || {
            let f: Vec<_> = gone.iter().map(|w| flat(w)).collect();
            matching::courses(&f, world).iter().any(|c| c.score > 0.8)
                || matching::items(&f, world).0.values().any(|&v| v > 0.3)
        };
        let twice = verb >= end
            || words[..i].iter().any(|w| *w == words[verb])
            || is(&words[verb], MOVES) && words[..i].iter().any(|w| is(w, MOVES));
        if before && !asks(after) && twice && !names() {
            return Said::Refused;
        }
        // "Mình chưa nộp, khoan đánh dấu" is news about work that is still open.
        let other = |w: &String| is(w, VERBS) && !is(w, "làm");
        if words[..i].iter().chain(after).any(|w| is(w, "chưa"))
            && words.get(verb).is_some_and(|v| is(v, TICKS))
            && !after.iter().any(other)
        {
            return Said::Refused;
        }
        let detail = after.iter().map(|w| flat(w)).collect::<Vec<_>>().join(" ");
        // "Đừng dời Toán qua thứ năm, qua thứ sáu đi" says the detail again.
        let again = words.get(verb).is_some_and(|v| is(v, MOVES))
            && !asks(after)
            && read::detail(&detail, world.now.date());
        let mut cut = |from: usize, to: usize, put: &[&str]| {
            words.splice(from..to, put.iter().map(|s| s.to_string()));
            stops.retain(|s| *s <= from || *s >= to);
            for s in stops.iter_mut().filter(|s| **s >= to && to > from) {
                *s = *s + put.len() + from - to
            }
        };
        if again {
            // From the back, so the places before stay right.
            cut(end, rest.max(end), &["nhầm"]);
            cut(i, verb, &[]);
        } else {
            cut(i, rest, &[]);
            refused = true;
        }
        stops.retain(|&s| s > 0 && s < words.len());
    }
    let left = (words.iter()).filter(|w| !is(w, PARTICLES) && !is(w, "thôi"));
    if refused && (left.count() < 2 || !asks(&words)) {
        return Said::Refused;
    }
    Said::Words(words, stops)
}
