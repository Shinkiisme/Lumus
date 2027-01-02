// Shared offline analysis. Findings are evidence for review, never commands.
use crate::normalize;
use chrono::{Datelike, NaiveDate, NaiveTime};
use regex_lite::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: String,
    pub title: String,
    pub quote: String,
    pub date: String,
    pub time: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub kind: String,
    pub text: String,
    pub date: String,
    pub time: String,
}

pub mod chat;
pub mod dialogue;
mod faculty;
pub(crate) mod hybrid;
mod runtime;
#[cfg(any(test, feature = "testing"))]
pub fn notices_enabled() -> bool {
    runtime::active()
}
pub use runtime::edge_ai_ready;
pub use runtime::set_edge_ai_enabled;
#[cfg(test)]
mod bench_v13;
pub mod ood;
mod query;
mod requirements;
pub use query::{
    When, ask_at, asked_when, asks_requirements, availability_at, follow_up, is_follow_up,
    lesson_window, query_kind,
};
#[cfg(test)]
pub(crate) use query::{ask, availability};
pub use requirements::checklist;

#[cfg(test)]
mod tests;

mod time;

fn has(text: &str, phrase: &str) -> bool {
    text.match_indices(phrase).any(|(i, _)| {
        !text[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
            && !text[i + phrase.len()..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric)
    })
}
fn any(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| has(text, p))
}
fn limited(text: &str) -> &str {
    text.char_indices()
        .nth(16_000)
        .map_or(text, |(i, _)| &text[..i])
}
// A sentence in a picture goes on over several lines, but `analyze` reads line by line.
// shortcut: a line that goes on with a capital or a number stays apart, as it may be a new item.
pub fn join_lines(text: &str) -> String {
    let mut joined = String::new();
    for line in text.lines().map(str::trim) {
        let goes_on = line.starts_with(char::is_lowercase)
            && !joined.is_empty()
            && !joined.ends_with(['\n', '.', '!', '?', ':', ';']);
        if !joined.is_empty() {
            joined.push(if goes_on { ' ' } else { '\n' });
        }
        joined.push_str(line);
    }
    joined
}
// Keep original offsets even when combining accents disappear during normalization.
fn sentences(text: &str) -> impl Iterator<Item = &str> {
    static BREAK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[\r\n;]+|[.!](?:\s+|$)").unwrap());
    BREAK
        .split(limited(text))
        .flat_map(|line| line.split_inclusive(['?', '？']))
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.ends_with(['?', '？']))
}
fn prohibited_dung(t: &str) -> bool {
    any(
        t,
        &[
            "dung voi",
            "dung den",
            "dung di",
            "dung nghi",
            "dung nop",
            "dung gui",
            "dung doi",
            "dung chuyen",
            "dung hoc",
            "dung lam",
            "dung dang ky",
            "dung vao",
        ],
    )
}
fn conditional_case(t: &str) -> bool {
    t.starts_with("truong hop") || any(t, &["trong truong hop", "truong hop neu"])
}
fn cancelled_session(t: &str) -> bool {
    t.ends_with("tam huy")
        && any(
            t,
            &[
                "ca hoc",
                "ca thuc hanh",
                "buoi hoc",
                "tiet hoc",
                "buoi thuc hanh",
            ],
        )
}
fn schedule(t: &str) -> Option<&'static str> {
    if prohibited_dung(t)
        || conditional_case(t)
        || any(
            t,
            &[
                "khong",
                "chua",
                "neu",
                "du kien",
                "van hoc binh thuong",
                "huy lich hoc bu",
                "huy thong bao",
                "huy lich nghi",
                "huy doi phong",
                "huy chuyen phong",
                "huy lich bu",
                "bao huy",
                "xac minh",
                "dinh chinh",
                "thu hoi",
                "can nhac",
                "cho duyet",
            ],
        )
    {
        return None;
    }
    if cancelled_session(t) {
        Some("off")
    } else if any(t, &["hoc bu", "day bu", "bu tiet", "bu buoi"]) {
        Some("makeup")
    } else if any(
        t,
        &[
            "hoc online",
            "hoc truc tuyen",
            "tren meet",
            "qua meet",
            "qua zoom",
            "tren zoom",
            "sang online",
        ],
    ) {
        Some("online")
    } else if any(
        t,
        &[
            "doi phong",
            "chuyen phong",
            "sang phong",
            "phong moi",
            "chuyen sang phong",
            "doi qua phong",
            "doi den phong",
            "doi toi phong",
            "chuyen qua phong",
            "chuyen den phong",
            "chuyen toi phong",
        ],
    ) {
        Some("room")
    } else if any(
        t,
        &[
            "nghi hoc",
            "tam nghi",
            "tam ngung",
            "tam dung",
            "lop nghi",
            "cho nghi",
            "huy buoi",
            "huy tiet",
            "huy ca",
            "nghi buoi",
            "tu hoc o nha",
            "tu nghien cuu o nha",
            "nghi tiet",
            "duoc nghi",
            "mai nghi",
            "nghi ngay",
        ],
    ) {
        Some("off")
    } else {
        None
    }
}
fn deadline_change(t: &str) -> bool {
    any(t, &["gia han", "lui han", "han moi"])
        && any(t, &["lab", "bai tap", "bao cao", "do an", "nop bai"])
}

fn task(t: &str) -> bool {
    !conditional_case(t)
        && !any(
            t,
            &[
                "khong",
                "chua can",
                "da nop",
                "da gui",
                "da dang ky",
                "da dong",
                "da het han",
                "neu",
                "huy dang ky",
                "dinh chinh",
                "thu hoi",
                "can nhac",
                "cho duyet",
                "du kien",
            ],
        )
        && (deadline_change(t)
            || any(
                t,
                &[
                    "dang ky",
                    "dk",
                    "nop",
                    "gui",
                    "dien form",
                    "dien google form",
                    "dien phieu",
                    "dien vao",
                    "xac nhan",
                    "chuan bi",
                    "mang theo",
                    "mang laptop",
                    "bao cao",
                    "thuyet trinh",
                    "chon de tai",
                    "chot danh sach",
                    "chot ds",
                    "hoan thanh",
                    "hoan tat",
                    "deadline",
                    "han cuoi",
                    "dong hoc phi",
                    "bo sung ho so",
                    "lam bai",
                    "quiz dong",
                    "dong quiz",
                    "han chot",
                ],
            ))
}
fn clauses(s: &str) -> Vec<&str> {
    // Split only when each side has an action. Keep "PDF và DOCX" together.
    static AND: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r",\s+|\s+(?:và|Và|va|sau đó|rồi|đồng thời)\s+").unwrap());
    let mut out = Vec::new();
    let mut rest = s;
    for _ in 0..12 {
        let Some(split) = AND.find_iter(rest).take(24).find(|m| {
            let l = normalize(&rest[..m.start()]);
            let r = normalize(&rest[m.end()..]);
            (task(&l) || schedule(&l).is_some())
                && (task(&r) || schedule(&r).is_some())
                && !any(&l, &["khong", "neu"])
                && (time::date_mentioned(&l) || time::date_mentioned(&r) || schedule(&l).is_some())
        }) else {
            break;
        };
        out.push(&rest[..split.start()]);
        rest = &rest[split.end()..];
    }
    out.push(rest);
    out
}

// Corroboration can rescue an existing signal below the model's threshold.
// Replacing a different action requires a clear lead over the runner-up.
fn notice_candidate(p: &hybrid::Prediction, rule: Option<&str>, requirement: bool) -> bool {
    let agrees = rule == Some(p.label) || (requirement && p.label == "requirement");
    if agrees {
        p.accepted || p.corroborated()
    } else if rule.is_some() && p.label != "requirement" {
        p.high()
    } else {
        p.accepted
    }
}

// A date next to "báo cáo" can refer to a presentation, not a deadline.
// Preserve direct instructions and use the model only to resolve weaker signals.
fn fuse(
    t: &str,
    date: Option<NaiveDate>,
    rule: Option<&'static str>,
) -> (Option<&'static str>, bool) {
    let requirement = requirements::is_requirement(t);
    if (ood::background(t) || hybrid::outside(t, hybrid::Domain::Notice))
        && !any(
            t,
            &[
                "khong nop",
                "cam nop",
                "khong duoc",
                "bat buoc",
                "han moi",
                "gia han den",
            ],
        )
    {
        return (None, false);
    }
    if any(
        t,
        &[
            "co le",
            "dang can nhac",
            "nghe noi",
            "hinh nhu",
            "cau hoi ve",
            "muon nghi hoc",
            "da nhan du",
            "nghi buoi truoc",
        ],
    ) {
        return (None, false);
    }
    let chua_negated = any(
        t,
        &[
            "chua can",
            "chua chac",
            "chua co",
            "chua duoc",
            "chua xac nhan",
            "chua chot",
            "chua nop",
            "chua gui",
            "chua khoa",
            "chua mo",
            "chua dang ky",
            "chua ro",
            "chua an dinh",
            "chua den",
            "chua thay",
        ],
    );
    let archive_contains = any(
        t,
        &[
            "can zip chua",
            "can file zip chua",
            "can tep zip chua",
            "zip chua",
            "file chua",
            "tep chua",
            "bao cao chua",
            "thu muc chua",
        ],
    ) || (!chua_negated
        && any(t, &["thu muc", "goi nop", "goi nen", "file", "tep", "zip"])
        && any(t, &["bat buoc", "phai co", "can co", "yeu cau"]));
    let optional_attachment = requirement
        && !conditional_case(t)
        && !requirements::is_banned(t)
        && any(
            t,
            &[
                "co the dinh kem",
                "co the kem",
                "co the nop kem",
                "co the gui kem",
                "co the bo sung",
                "co the tuy chon",
            ],
        )
        && !any(t, &["tham khao", "doc them", "tai lieu tham khao"])
        && (!has(t, "neu") || any(t, &["neu co", "neu can", "neu can thiet"]));
    let non_instruction = t.contains(['?', '？'])
        || prohibited_dung(t)
        || (has(t, "chua") && !archive_contains)
        || (has(t, "co the") && !optional_attachment)
        || any(
            t,
            &[
                "du kien",
                "dinh chinh",
                "thu hoi",
                "can nhac",
                "cho duyet",
                "van hoc",
                "da nop",
                "da gui",
                "da dang ky",
                "da dong",
                "da het han",
                "bo qua",
                "hom qua",
                "hom kia",
                "tuan truoc",
                "huy lich hoc bu",
                "huy thong bao",
                "huy lich nghi",
                "huy doi phong",
                "huy chuyen phong",
                "huy lich bu",
                "bao huy",
                "xac minh",
                "huy dang ky",
            ],
        );
    if non_instruction {
        return (None, false);
    }
    if optional_attachment {
        return (None, true);
    }
    if !hybrid::notice_available() || t.chars().nth(240).is_some() {
        return (rule, requirement);
    }
    let hard_explicit = requirement
        && (requirements::is_banned(t)
            || any(
                t,
                &[
                    "nop",
                    "khong can nop",
                    "khong bat buoc",
                    "chi nhan",
                    "bat buoc",
                    "phai",
                    "neu co",
                    "tuy chon",
                    "mssv_",
                    "nhomxx",
                    // "Chứa" and "chưa" collapse to the same token. A requested
                    // archive is still a checklist item, never a dated action.
                    "can zip chua",
                    "can file zip chua",
                    "can tep zip chua",
                ],
            )
            || (has(t, "dinh dang")
                && any(
                    t,
                    &[
                        "nop", "phai", "can", "yeu cau", "bat buoc", "chi nhan", "luu", "xuat",
                        "theo",
                    ],
                )));
    let weak_explicit = requirement
        && !hard_explicit
        && (any(t, &["gui", "dinh kem", "kem theo", "yeu cau", "can co"])
            || (has(t, "dat ten")
                && !any(
                    t,
                    &[
                        "da giai thich",
                        "loi thoi",
                        "vi du",
                        "huong dan",
                        "cach dat ten",
                    ],
                )));
    let ml_other = hybrid::notice_prediction(t)
        .is_some_and(|p| p.label == "other" && (p.accepted || p.corroborated()));
    let explicit = hard_explicit || (weak_explicit && !ml_other);
    // Negated requirements may be important prohibitions. Never promote
    // a negated or speculative action, even on a very confident prediction.
    if any(t, &["khong", "cam", "tuy chon"]) {
        let quality_constraint = any(
            t,
            &[
                "khong loi",
                "khong bi loi",
                "khong vuot qua",
                "khong qua",
                "khong dua",
                "khong nop",
                "khong nop kem",
                "khong kem",
                "khong dung",
                "khong su dung",
                "khong chua",
                "khong duoc",
                "cam",
            ],
        ) && hybrid::notice_prediction(t)
            .is_some_and(|p| p.label == "requirement" && p.accepted);
        return (None, explicit || quality_constraint);
    }
    // "Nêu" and "nếu" normalize alike. Only allow a review-only checklist
    // for an imperative, never a dated action in an ambiguous clause.
    if has(t, "neu") {
        let imperative = any(t, &["phai neu", "can neu"])
            && t.match_indices("neu").count() == 1
            && hybrid::notice_prediction(t).is_some_and(|p| p.label == "requirement" && p.high());
        return (
            None,
            (explicit && any(t, &["neu co", "neu can", "neu can thiet"])) || imperative,
        );
    }
    let strong = match rule {
        Some("task") => any(
            t,
            &[
                "nop",
                "han cuoi",
                "deadline",
                "han chot",
                "han dang ky",
                "gia han den",
                "gia han toi",
                "lui han den",
                "han moi",
                "cham nhat",
                "dien form",
                "dien google form",
                "dang ky de tai",
                "dang ky nhom",
                "gui truoc",
            ],
        ),
        Some("off") => {
            cancelled_session(t)
                || any(
                    t,
                    &[
                        "nghi hoc",
                        "lop nghi",
                        "nghi tiet",
                        "huy buoi",
                        "huy tiet",
                        "huy ca",
                        "tam ngung",
                        "tam dung",
                        "nghi buoi",
                        "cho nghi",
                        "duoc nghi",
                    ],
                )
        }
        Some("room") => {
            (has(t, "chuyen tu phong") && has(t, "sang phong"))
                || any(
                    t,
                    &[
                        "doi phong",
                        "chuyen phong",
                        "chuyen sang phong",
                        "doi qua phong",
                        "doi den phong",
                        "doi toi phong",
                        "chuyen qua phong",
                        "chuyen den phong",
                        "chuyen toi phong",
                    ],
                )
        }
        Some("online") => any(t, &["hoc online", "hoc truc tuyen", "sang online"]),
        Some("makeup") => true,
        _ => false,
    };
    if strong && (!requirement || explicit) {
        return (rule, explicit);
    }
    // A bare file reference is not enough to lower the checklist threshold.
    let directive = requirement
        && any(
            t,
            &[
                "can",
                "phai",
                "yeu cau",
                "kem",
                "chi nhan",
                "toi da",
                "toi thieu",
                "gui",
                "nop",
            ],
        );
    let candidate = hybrid::notice_prediction(t).filter(|p| {
        notice_candidate(p, rule, directive)
            || (p.accepted
                && p.label == "online"
                && rule == Some("task")
                && any(
                    t,
                    &[
                        "qua webex",
                        "tren webex",
                        "qua teams",
                        "tren teams",
                        "qua zoom",
                        "qua meet",
                    ],
                )
                && !any(t, &["nop", "gui", "han", "chot", "truoc"]))
    });
    let high = candidate.as_ref().is_some_and(|p| p.high());
    let prediction = candidate.map(|p| p.label);
    let directive_cue = any(
        t,
        &[
            "phai",
            "can",
            "yeu cau",
            "bat buoc",
            "chi",
            "toi da",
            "toi thieu",
            "gioi han",
            "ghi",
            "kem",
            "dinh kem",
            "nop",
            "gui",
            "luu",
            "dung",
            "su dung",
            "theo",
            "dat",
            "chua",
            "bao gom",
            "khong",
            "cam",
            "bo sung",
            "trinh bay",
            "tach",
            "nen",
            "xuat",
        ],
    );
    let checklist = explicit
        || (prediction == Some("requirement")
            && (requirement
                || any(
                    t,
                    &[
                        "dinh kem",
                        "kem theo",
                        "ghi ro",
                        "phai co",
                        "yeu cau",
                        "bao gom",
                        "gioi han",
                        "bat buoc",
                        "toi da",
                        "toi thieu",
                        "chi nhan",
                        "quy cach",
                        "can co",
                        "phai ghi",
                        "can the hien",
                        "luu dau ra",
                        "de rieng",
                        "chap nhan",
                        "chup man hinh",
                        "ban scan",
                        "anh chup",
                        "phai",
                        "can mo ta",
                        "can hien",
                        "chi dung",
                        "chi chap nhan",
                        "gop chung",
                        "danh so",
                        "dong goi",
                        "nen thanh",
                        "trinh bay",
                        "quy dinh",
                        "phan biet ro",
                        "xuong dong",
                        "it nhat",
                        "phan quyen",
                        "khong loi",
                        "khong bi loi",
                        "khong dua",
                        "khong nop kem",
                        "khong vuot qua",
                    ],
                )
                || (directive_cue
                    && any(
                        t,
                        &[
                            "bang diem",
                            "tap tin",
                            "duong dan",
                            "phu luc",
                            "muc luc",
                            "kich thuoc",
                            "trich dan",
                            "chu ky",
                            "bao cao",
                            "tieu de",
                            "trang bia",
                            "phan tich",
                            "tai lieu",
                            "tai lieu tham khao",
                            "ten thu muc",
                            "thu muc",
                            "notebook",
                            "goi nen",
                            "goi nop",
                            "dinh dang",
                            "hinh minh hoa",
                            "so do",
                            "thuyet minh",
                            "nhat ky",
                            "ma mau",
                            "ban ve",
                            "trang dau",
                            "chu thich",
                            "dau ra",
                            "cau truc",
                            "so trang",
                            "so tu",
                            "font",
                            "co chu",
                            "phong chu",
                            "kho giay",
                            "so thu tu",
                            "trang cuoi",
                            "chu giai",
                            "du lieu mau",
                        ],
                    ))));
    if strong {
        return (rule, checklist);
    }
    if conditional_case(t) {
        return (None, checklist);
    }
    if any(t, &["het han"]) || (prediction != Some("off") && has(t, "huy")) {
        return (None, checklist);
    }
    if date.is_none() {
        if time::date_mentioned(t) {
            return (None, checklist);
        }
        let corroborated =
            rule == prediction && candidate.as_ref().is_some_and(|p| p.corroborated());
        let undated_ok = (high || corroborated)
            && match prediction {
                Some("online") => {
                    any(
                        t,
                        &[
                            "tuan sau",
                            "tuan toi",
                            "tuan nay",
                            "cuoi tuan",
                            "thang sau",
                            "lop",
                            "ca",
                            "tiet",
                            "buoi",
                            "giang",
                            "day",
                            "hoc",
                            "chuyen de",
                        ],
                    ) && !has(t, "chi lop")
                }
                Some("room") => true,
                Some("makeup") => {
                    any(t, &["ca", "tiet", "buoi", "tuan", "thang", "ngay", "lop"])
                        && !any(t, &["ghi chu", "danh cho"])
                }
                Some("off") => any(
                    t,
                    &[
                        "tuan sau",
                        "tuan toi",
                        "tuan nay",
                        "cuoi tuan",
                        "thang sau",
                        "ca",
                        "tiet",
                        "buoi",
                        "lop",
                    ],
                ),
                Some("task") => any(
                    t,
                    &[
                        "tuan sau",
                        "tuan toi",
                        "tuan nay",
                        "cuoi tuan",
                        "thang sau",
                        "truoc gio",
                        "khoa",
                        "dong cong",
                        "mo den",
                        "han",
                        "ca",
                        "ngay",
                    ],
                ),
                _ => false,
            };
        if !undated_ok {
            return (None, checklist);
        }
    }
    let evidence = match prediction {
        Some("task") => {
            rule == Some("task")
                || (high
                    && any(
                        t,
                        &[
                            "nhan bai",
                            "nhan ho so",
                            "nhan dang ky",
                            "mo den",
                            "khoa dang ky",
                            "ghi ten",
                            "thu vao",
                            "han hoan thanh",
                            "dem ho so",
                            "nop lai",
                            "mang giay",
                            "thu bai",
                        ],
                    ))
                || (has(t, "tai") && has(t, "len"))
                || any(
                    t,
                    &[
                        "form",
                        "chot",
                        "hoan thien",
                        "muon nhat",
                        "het gio",
                        "chot so",
                        "dien",
                        "tai len",
                        "gia han",
                        "khoa cong",
                        "han dang ky",
                        "gui lai",
                        "mang theo",
                        "dem theo",
                        "ky bien ban",
                        "doi ket qua",
                        "nop bai",
                        "giao bai",
                        "chon de",
                        "nop file",
                        "nop tep",
                        "khoa vao",
                        "khoa bai",
                        "dong cong",
                        "bo sung",
                        "xac nhan",
                        "tra loi",
                        "dang ki",
                    ],
                )
        }
        Some("off") => any(
            t,
            &[
                "o nha",
                "nghi",
                "tam ngung",
                "tam dung",
                "tam bo",
                "tam hoan",
                "hoan buoi",
                "hoan tiet",
                "bi huy",
                "huy tiet",
                "huy ca",
                "huy lich",
                "huy gio",
                "huy buoi",
                "huy roi",
                "khoi len",
                "khoi den",
                "khoi sang",
                "khoi di",
                "duoc go",
                "duoc mien",
                "mien buoi",
            ],
        ),
        Some("makeup") => {
            any(t, &["bu", "hoc lai"])
                || (high && any(t, &["hoc thay cho", "day thay cho", "tra tiet", "tra buoi"]))
        }
        Some("online") => {
            (high && any(t, &["hoc qua link", "phong hop ao", "hoc tren mang"]))
                || any(
                    t,
                    &[
                        "online",
                        "tructuyen",
                        "truc tuyen",
                        "meet",
                        "zoom",
                        "teams",
                        "tu xa",
                        "qua mang",
                        "bang mang",
                        "phat truc tiep",
                        "livestream",
                        "qua link",
                        "webex",
                        "video call",
                        "hoc ao",
                    ],
                )
        }
        Some("room") => {
            (any(
                t,
                &[
                    "phong",
                    "giang duong",
                    "hoi truong",
                    "day nha",
                    "khu",
                    "diem tap trung",
                    "nha thi dau",
                    "nha da nang",
                    "toa",
                    "dia chi hoc",
                ],
            ) || (high && any(t, &["dia diem", "studio", "co so", "lau", "tang"])))
                && any(
                    t,
                    &[
                        "sang",
                        "chuyen",
                        "thay",
                        "doi",
                        "qua phong",
                        "phong khac",
                        "moi",
                        "thay cho",
                        "doi qua",
                        "doi den",
                        "doi toi",
                        "chuyen ve",
                        "chuyen vao",
                        "chuyen xuong",
                        "chuyen len",
                        "chuyen toi",
                    ],
                )
        }
        _ => false,
    };
    (prediction.filter(|_| evidence), checklist)
}

// Scope a historical marker to the missed session only when the new
// session has its own date. Preserve the original quote for review.
fn schedule_context(mut t: String, posted: Option<NaiveDate>) -> String {
    static ABSENCE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r",\s*(?:(?:sinh vien|cac ban|ca lop) )?khong can (?:len|den|toi) (?:lop|truong|phong may)$").unwrap()
    });
    static MISSED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:(?:buoi|tiet|ca) (?:hoc )?(?:(?:da |bi )?(?:mat|nghi|huy) )?|do (?:da )?nghi )(hom qua|tuan truoc)\b").unwrap()
    });
    if let Some(m) = ABSENCE.find(&t)
        && cancelled_session(&t[..m.start()])
    {
        t.truncate(m.start());
    }
    if any(&t, &["hoc bu", "day bu", "bu tiet", "bu buoi"])
        && !any(&t, &["da hoc bu", "da day bu", "hoc bu xong"])
        && let Some(m) = MISSED.captures(&t).and_then(|c| c.get(1))
        && let Some(base) = posted
        && time::calendar(&t, posted).is_some_and(|date| date >= base)
    {
        // Keep negation, hedges and all other time references intact.
        t.replace_range(m.range(), "");
    }
    t
}

// A form often puts the value immediately below its deadline label.
// Keep the original two-line quote and never cross a blank line or an action.
fn deadline_lines<'a>(text: &'a str, label: &'a str, value: &'a str) -> Option<&'a str> {
    if label.len() + value.len() > 480 || !label.ends_with(':') {
        return None;
    }
    let start = label.as_ptr() as usize - text.as_ptr() as usize;
    let end = value.as_ptr() as usize - text.as_ptr() as usize;
    let gap = &text[start + label.len()..end];
    if !gap.trim().is_empty() || gap.matches('\n').count() != 1 {
        return None;
    }
    let heading = normalize(label);
    let date = normalize(value);
    if !any(
        &heading,
        &[
            "han nop",
            "han cuoi",
            "deadline",
            "cham nhat",
            "han dang ky",
            "han chot",
        ],
    ) || time::date_mentioned(&heading)
        || !time::date_mentioned(&date)
        || task(&date)
        || schedule(&date).is_some()
    {
        return None;
    }
    Some(&text[start..end + value.len()])
}

fn notice_time(
    t: &str,
    posted: Option<NaiveDate>,
    deadline: bool,
) -> (Option<NaiveDate>, Option<NaiveTime>) {
    const MOVED: &[&str] = &[
        "doi sang",
        "doi den",
        "doi qua",
        "gia han den",
        "lui den",
        "chuyen sang ngay",
    ];
    const DUE: &[&str] = &[
        "han moi",
        "han nop moi",
        "gia han toi",
        "lui han den",
        "lui han toi",
        "chuyen sang",
        "doi thanh",
    ];
    // Only split “từ … đến …” for an explicit deadline change. Ordinary
    // registration windows and dates with contradictory evidence stay intact.
    let extension = deadline && any(t, &["gia han", "lui han", "doi han"]) && has(t, "tu");
    let mut tails = MOVED
        .iter()
        .chain(if deadline { DUE } else { &[] })
        .chain(if extension {
            &[" den ", " sang "][..]
        } else {
            &[]
        })
        .filter_map(|p| t.rsplit_once(p).map(|(_, after)| after));
    let date_text = tails
        .clone()
        .filter(|after| time::date_mentioned(after))
        .min_by_key(|after| after.len());
    // A replacement date alone does not inherit the old cutoff time.
    let clock_text = if deadline && date_text.is_some() {
        date_text
    } else {
        tails.find(|after| time::clock(after).is_some())
    };
    (
        time::calendar(date_text.unwrap_or(t), posted),
        time::clock(clock_text.unwrap_or(t)),
    )
}

pub fn analyze(text: &str, posted: Option<NaiveDate>) -> Vec<Finding> {
    let mut results = Vec::new();
    let mut lines = sentences(text).take(256).peekable();
    while let Some(mut s) = lines.next() {
        if let Some(&next) = lines.peek()
            && let Some(pair) = deadline_lines(text, s, next)
        {
            s = pair;
            lines.next();
        }
        for clause in clauses(s) {
            let mut t = schedule_context(normalize(clause).replace(['\r', '\n'], " "), posted);
            let deadline = any(
                &t,
                &["han nop", "deadline", "han dang ky", "han chot", "han cuoi"],
            ) || deadline_change(&t);
            if deadline {
                if any(
                    &t,
                    &[
                        "huy",
                        "rut lai",
                        "xin gia han",
                        "de xuat",
                        "khong gia han",
                        "chua gia han",
                        "khong con",
                        "cho gia han",
                    ],
                ) || (has(&t, "han cu la") && !has(&t, "han moi"))
                {
                    continue;
                }
                // Only treat an explicit replacement as an actionable correction.
                if has(&t, "han moi") || has(&t, "han nop moi") {
                    t = t.trim_start_matches("dinh chinh:").trim().to_owned();
                }
            }
            let (date, clock) = notice_time(&t, posted, deadline);

            let quote: String = clause.chars().take(240).collect();
            let mut add = |kind: &str| {
                let timed = kind != "requirement" && quote == clause;
                let item = Finding {
                    kind: kind.into(),
                    title: quote
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(100)
                        .collect(),
                    quote: quote.clone(),
                    date: if timed {
                        date.map(|d| d.to_string()).unwrap_or_default()
                    } else {
                        String::new()
                    },
                    time: if timed {
                        clock
                            .map(|d| d.format("%H:%M").to_string())
                            .unwrap_or_default()
                    } else {
                        String::new()
                    },
                };
                if !results.contains(&item) {
                    results.push(item)
                }
            };
            let rule = schedule(&t).or_else(|| {
                (task(&t)
                    && (time::date_mentioned(&t)
                        || clock.is_some()
                        || any(
                            &t,
                            &[
                                "tuan sau",
                                "tuan toi",
                                "han cuoi",
                                "deadline",
                                "cham nhat",
                                "truoc ngay",
                                "han nop",
                                "truoc khi",
                                "dang ky nhom",
                                "dang ky de tai",
                                "dien google form",
                                "dien form",
                            ],
                        )))
                .then_some("task")
            });
            let (action, requirement) = fuse(&t, date, rule);
            if let Some(kind) = action {
                add(kind)
            }
            if requirement {
                add("requirement")
            }
            if results.len() >= 64 {
                return results;
            }
        }
    }
    results
}

pub fn schedule_hint(
    normalized: &str,
    posted: NaiveDate,
    allow_model: bool,
) -> Option<(&'static str, Option<NaiveDate>)> {
    if normalized.contains(['?', '？']) {
        return None;
    }
    let date = time::calendar(normalized, Some(posted));
    let rule = schedule(normalized);
    // Explicit calendar markers can be auto-applied. Never consult ML there.
    let kind = if allow_model {
        fuse(normalized, date, rule)
            .0
            .filter(|kind| matches!(*kind, "off" | "room" | "online" | "makeup"))
    } else {
        rule
    }?;
    Some((kind, date))
}

#[cfg(test)]
mod fusion_tests {
    use super::*;
    #[test]
    fn a_sentence_over_two_lines_of_a_picture_is_read_whole() {
        let text = "THÔNG BÁO\n\nCơ sở dữ liệu: nộp phiếu chọn đề tài\ntrước 11:00 ngày 06/01/2027.\nMang theo thẻ";
        let joined = join_lines(text);
        assert_eq!(
            joined,
            "THÔNG BÁO\n\nCơ sở dữ liệu: nộp phiếu chọn đề tài trước 11:00 ngày 06/01/2027.\nMang theo thẻ"
        );
        let found = analyze(&joined, None);
        assert!(
            found
                .iter()
                .any(|f| f.date == "2027-01-06" && f.time == "11:00"),
            "{found:?}"
        );
    }
    #[test]
    fn corroboration_and_conflicting_actions_have_different_floors() {
        let mut p = hybrid::Prediction {
            label: "online",
            score: 0.55,
            margin: 0.18,
            accepted: false,
        };
        assert!(notice_candidate(&p, Some("online"), false));
        assert!(!notice_candidate(&p, None, false));
        p.margin = 0.01;
        assert!(!notice_candidate(&p, Some("online"), false));
        p.accepted = true;
        p.margin = 0.25;
        assert!(notice_candidate(&p, None, false));
        assert!(!notice_candidate(&p, Some("task"), false));
        p.score = 0.96;
        p.margin = 0.92;
        assert!(notice_candidate(&p, Some("task"), false));
        p.label = "requirement";
        p.accepted = false;
        assert!(notice_candidate(&p, None, true));
    }

    #[test]
    fn weak_file_mention_does_not_create_a_requirement() {
        let p = hybrid::Prediction {
            label: "requirement",
            score: 0.69,
            margin: 0.44,
            accepted: false,
        };
        hybrid::with_scores(None, Some(p), || {
            assert!(checklist("Tài liệu mẫu nằm trong ZIP.", &[]).is_empty());
            assert!(!checklist("Cần ZIP chứa tài liệu.", &[]).is_empty());
            assert!(!checklist("Cần ZIP kèm tài liệu.", &[]).is_empty());
            assert!(checklist("Chưa cần ZIP.", &[]).is_empty());
        });
    }

    #[test]
    fn checklists_and_dates_still_require_evidence() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        hybrid::with_prediction(None, Some("requirement"), || {
            let quote = "Phần giới thiệu phải nêu mục tiêu";
            assert_eq!(analyze(quote, Some(day))[0].quote, quote);
            assert!(checklist(quote, &[])[0].contains("Cần đối chiếu"));
            assert!(checklist("Ngày mai lên trường.", &[]).is_empty());
        });
        hybrid::with_prediction(None, Some("makeup"), || {
            assert_eq!(
                analyze("Mai lớp học thay cho tiết đã mất.", Some(day))[0].kind,
                "makeup"
            );
            assert!(analyze("Mai lớp học thay cho tiết đã mất.", None).is_empty());
            assert!(analyze("Có thể mai học thay cho buổi trước.", Some(day)).is_empty());
            assert!(analyze("Mai 25/12 lớp học thay cho buổi trước.", Some(day)).is_empty());
            assert!(schedule_hint("mai lop hoc thay cho tiet da mat", day, false).is_none());
        });
    }

    #[test]
    fn tentative_or_historical_notices_are_not_instructions() {
        for label in [None, Some("room"), Some("off"), Some("task")] {
            hybrid::with_prediction(None, label, || {
                for t in [
                    "Có lẽ mai đổi phòng A1",
                    "Lớp nào muốn nghỉ học phải xin phép",
                    "Thầy đã nhận đủ đăng ký đề tài",
                ] {
                    assert!(
                        analyze(t, Some(NaiveDate::from_ymd_opt(2026, 12, 21).unwrap())).is_empty(),
                        "{t}"
                    );
                }
            });
        }
    }

    #[test]
    fn weak_signals_need_support_without_overriding_explicit_evidence() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        hybrid::with_prediction(None, Some("other"), || {
            assert!(analyze("Video buổi trước đã đăng.", Some(day)).is_empty());
            assert!(checklist("Video buổi trước đã đăng.", &[]).is_empty());
            assert!(analyze("Mai lớp báo cáo.", Some(day)).is_empty());
            let got = analyze("Nộp PDF trước 17h mai.", Some(day));
            assert_eq!(
                got.iter().map(|r| r.kind.as_str()).collect::<Vec<_>>(),
                ["task", "requirement"]
            );
            assert!(checklist("Không nộp ZIP", &["a.zip".into()])[0].contains("mục cấm"));
            assert_eq!(analyze("Mai lớp học online.", Some(day))[0].kind, "online");
        });
        hybrid::with_prediction(None, Some("online"), || {
            let text = "Mai báo cáo bằng Teams";
            let got = analyze(text, Some(day));
            assert_eq!(got[0].kind, "online");
            assert_eq!(got[0].date, "2026-12-22");
            assert_eq!(
                schedule_hint("mai bao cao bang teams", day, true)
                    .unwrap()
                    .0,
                "online"
            );
            assert!(schedule_hint("mai bao cao bang teams", day, false).is_none());
            assert!(analyze("Mai báo cáo bằng Teams nếu được duyệt", Some(day)).is_empty());
        });
    }
}
