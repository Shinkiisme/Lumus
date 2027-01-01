use super::*;
#[path = "conditions.rs"]
mod conditions;
pub(super) use conditions::{conflicting_due, due, due_reason, resolve_due};

fn submission_format(t: &str) -> bool {
    any(
        t,
        &[
            "nop dang gi",
            "quy dinh file",
            "nop file duoi nao",
            "phai gui slide",
            "yeu cau upload",
            "gui file gi",
            "dinh kem gi",
        ],
    ) || (any(t, &["lab", "bai nop", "bai tap"])
        && any(
            t,
            &["file code", "nen thu muc", "nen ca thu muc", "duoi file"],
        ))
}

// A fee topic with an explicit publication cue is a document lookup.
fn tuition_notice(t: &str) -> bool {
    has(t, "hoc phi")
        && any(
            t,
            &[
                "tin hoc phi",
                "tin ve hoc phi",
                "tin thu hoc phi",
                "tin moi",
                "co tin",
                "tin tuc",
                "bai dang",
                "bai viet",
                "tin nao ve",
                "tin gi ve",
            ],
        )
}

fn rule_kind(t: &str) -> &'static str {
    let is = |keys: &[&str]| any(t, keys);
    if has(t, "con phai nop") && is(&["ke ca", "tinh ca", "bao gom"]) {
        "open"
    } else if submission_format(t)
        || is(&[
            "quy cach gui",
            "dinh kem tep gi",
            "gui file loai gi",
            "nop file duoi gi",
            "phai up",
            "nop duoi gi",
            "loai file nao",
            "quy cach nop",
            "can tai len nhung gi",
            "nop file gi",
            "nop tep gi",
            "gui kem file gi",
            "gui kem tep gi",
            "tai len tep gi",
            "tai len file gi",
            "can nop gi",
            "nop nhung gi",
            "nop gi",
            "yeu cau",
            "checklist",
            "can gi",
            "dinh dang",
        ])
    {
        "requirements"
    } else if is(&[
        "ranh",
        "trong lich",
        "gio trong",
        "lich trong",
        "co ban khong",
    ]) {
        "free"
    } else if is(&[
        "hoc bong",
        "tin truong",
        "thong bao",
        "tin tuc",
        "tin moi",
        "co tin",
        "dang tin",
        "truong co dang",
        "tin dang ky",
        "ban tin",
    ]) || tuition_notice(t)
        || (has(t, "thu vien") && has(t, "dang gi"))
    {
        "news"
    } else if (is(&[
        "da gui bai",
        "gui thanh cong",
        "da gui xong",
        "da nop bai",
        "gui xong",
        "nop duoc may bai",
        "ghi nhan bai",
    ]) || (has(t, "gui") && has(t, "luc nao roi")))
        && !is(&["chua nop", "chua gui"])
    {
        "submitted"
    } else if is(&["kiem tra", "giua ky", "cuoi ky", "van dap"])
        || has(&t.replace("thi nghiem", " "), "thi")
    {
        "exams"
    } else if any(t, &["chua nop", "con phai nop", "con no"])
        && any(t, &["tinh ca", "ke ca", "bao gom"])
    {
        "open"
    } else if has(t, "luu nhap")
        || has(&t.replace("nhap hoc", " ").replace("nhap mon", " "), "nhap")
    {
        "draft"
    } else if is(&["da nop", "nop roi", "da gui xong", "nop xong"])
        || (is(&["hom qua", "tuan truoc", "hom kia"])
            && has(t, "co nop bai")
            && !has(t, "chua nop"))
    {
        "submitted"
    } else if is(&["nhom"]) {
        "group"
    } else if is(&[
        "deadline", "dealine", "deadine", "bai", "nop", "viec", "lab", "quiz", "do an", "can lam",
    ]) || has(&t.replace("gioi han", " "), "han")
    {
        "open"
    } else if is(&["hoc", "lich", "phong", "tiet", "tkb", "lop"]) {
        "lessons"
    } else {
        "unsupported"
    }
}

#[derive(Clone, Copy)]
struct QueryPlan {
    kind: &'static str,
    // Only remove known phrases, never unmatched names or course codes.
    filler: Option<&'static str>,
}

// Generic words like "bài", "phòng" and "nhóm" occur outside study queries.
// A precise phrase can stand alone even when the classifier disagrees.
fn strong(t: &str, kind: &str) -> bool {
    if (kind == "requirements" && submission_format(t))
        || (kind == "news"
            && any(t, &["thu vien", "ktx", "ky tuc xa"])
            && any(t, &["co tin", "dang gi", "thong bao"]))
    {
        return true;
    }
    if kind == "free"
        && any(
            t,
            &[
                "phong",
                "giang duong",
                "hoi truong",
                "san",
                "lab",
                "thu vien",
                "thay",
                "co giao",
                "co van",
                "gv",
                "ban cung",
                "ban be",
                "ban trong",
            ],
        )
    {
        return false;
    }
    any(
        t,
        match kind {
            "requirements" => &[
                "can nop gi",
                "nop nhung gi",
                "checklist",
                "dinh dang nop",
                "yeu cau bai",
                "yeu cau cua bai",
                "yeu cau lab",
                "yeu cau cua lab",
                "quy cach gui",
                "dinh kem tep gi",
                "gui file loai gi",
                "nop file duoi gi",
                "phai up",
                "nop duoi gi",
                "quy cach nop",
                "can tai len nhung gi",
                "yeu cau nop",
                "gui kem file gi",
                "gui kem tep gi",
                "tai len tep gi",
                "tai len file gi",
            ],
            "free" => &[
                "co ranh khong",
                "ranh luc nao",
                "ranh khi nao",
                "ranh gio nao",
                "ranh buoi",
                "ranh chieu",
                "ranh sang",
                "ranh toi",
                "minh co ranh",
                "toi co ranh",
                "gio trong",
                "lich trong",
            ],
            "news" => &[
                "tin truong",
                "tin tuc",
                "thong bao moi",
                "tin dang ky",
                "thong bao ve",
                "co tin gi",
            ],
            "exams" => &[
                "lich thi",
                "xem ngay thi",
                "thi mon",
                "thi phong",
                "phong thi",
                "ca thi",
                "buoi thi",
                "thi luc",
                "thi chua",
                "thi ngay",
                "dia diem thi",
            ],
            "draft" => &[
                "luu nhap",
                "bai nhap",
                "ban nhap",
                "bai nao dang nhap",
                "con nhap",
                "muc nhap",
                "trong nhap",
            ],
            "submitted" => &[
                "co nop bai",
                "da nop",
                "nop roi",
                "nop xong",
                "da gui bai",
                "gui thanh cong",
                "gui xong",
                "ghi nhan bai",
            ],
            "group" => &[
                "bai nhom",
                "do an nhom",
                "bai tap nhom",
                "bai lam nhom",
                "nhom con no",
            ],
            "open" => &[
                "deadline",
                "han nop",
                "chua nop",
                "den han",
                "bai chua gui",
                "bai con thieu",
                "con phai nop",
            ],
            "lessons" => &[
                "co tiet nao",
                "co nhung tiet",
                "di hoc",
                "hoc phong nao",
                "so phong hoc",
                "dia diem hoc",
                "co tiet ngay",
                "hoc may buoi",
                "hoc tu may gio",
                "vuong tiet",
                "gio len lop",
                "lich hoc",
                "thoi khoa bieu",
                "tkb",
                "hoc phong",
                "hoc mon",
                "hoc tiet",
                "co tiet gi",
                "hoc tiet gi",
                "ca hoc nao",
                "ca hoc gi",
                "buoi hoc nao",
            ],
            _ => return false,
        },
    )
}

fn supported(t: &str, kind: &str) -> bool {
    any(
        t,
        match kind {
            "requirements" => &[
                "nop",
                "yeu cau",
                "dinh dang",
                "checklist",
                "file",
                "tep",
                "dinh kem",
                "bao cao",
                "ma nguon",
                "gui kem",
                "ban chup",
                "duong dan",
                "tai lieu",
                "slide",
                "video",
                "pdf",
                "zip",
            ],
            "free" => &[
                "ranh",
                "trong",
                "ban khong",
                "di choi",
                "nghi giua",
                "khoang nghi",
                "giua hai",
                "khoang nao",
                "chen duoc",
                "ban toi",
                "ban kin",
                "ho ra",
                "ho tiet",
                "nghi tay",
                "vuong lich",
                "gap giua",
                "tien gap",
                "hen duoc",
                "ban suot",
                "co the chen",
            ],
            "news" => &[
                "tin",
                "truong",
                "thong bao",
                "hoc bong",
                "ban tin",
                "khoa",
                "dien dan",
                "bai dang",
                "dang gi",
                "ho tro sinh vien",
                "bai viet",
            ],
            "exams" => &[
                "thi", "kiem tra", "giua ky", "cuoi ky", "van dap", "sat hach", "len thot",
            ],
            "draft" => &["nhap", "lam do", "luu", "viet do", "chua gui", "cho gui"],
            "submitted" => &["nop", "gui", "da nhan", "hoan thanh"],
            "group" => &[
                "nhom",
                "doi",
                "team",
                "lam chung",
                "lam cung",
                "tap the",
                "theo to",
                "ca to",
                "cap",
                "de tai chung",
            ],
            "open" => &[
                "bai", "han", "deadline", "nop", "lab", "quiz", "do an", "can lam", "viec",
                "con no", "di minh", "toi tay",
            ],
            "lessons" => &[
                "hoc",
                "lich",
                "mon",
                "tiet",
                "tkb",
                "lop",
                "giang duong",
                "len truong",
                "den truong",
                "phai co mat",
            ],
            _ => return false,
        },
    )
}

// An accepted prediction may correct a weak rule. Below the model's class
// threshold, require independent rule agreement and separation from runner-up.
fn arbitrate(t: &str, rule: &'static str, prediction: Option<hybrid::Prediction>) -> &'static str {
    if let Some(p) = prediction {
        if p.label == "unsupported" && (p.accepted || p.corroborated()) {
            return "unsupported";
        }
        // Generic lesson terms also occur in device settings and requests for advice.
        let peripheral = any(
            t,
            &[
                "mui gio",
                "co nen",
                "lam cach nao",
                "lam the nao",
                "lam sao de",
                "cai dat",
                "trong ung dung",
                "dung su that",
                "kiem chung",
            ],
        );
        if peripheral {
            return "unsupported";
        }
        if rule == p.label && p.corroborated() {
            return rule;
        }
        if p.accepted && supported(t, p.label) {
            return p.label;
        }
        // General study context can anchor a confident paraphrase missing
        // the label-specific keywords. A date alone is not study context.
        if p.high()
            && any(
                t,
                &[
                    "bai",
                    "mon",
                    "lop",
                    "hoc phan",
                    "do an",
                    "lab",
                    "quiz",
                    "de tai",
                    "tiet",
                    "lich",
                    "buoi hoc",
                    "ca hoc",
                    "giang vien",
                    "giang duong",
                    "thuc hanh",
                    "tieu luan",
                    "han nop",
                    "con no",
                    "ban thao",
                    "tai lieu",
                    "bao cao",
                    "kiem tra",
                ],
            )
        {
            return p.label;
        }
    }
    if any(
        t,
        &[
            "hoc bong",
            "thong bao",
            "tin moi",
            "giua ky",
            "cuoi ky",
            "van dap",
            "nop gi",
            "yeu cau",
            "lab",
            "quiz",
            "bai tap",
            "bai nao",
            "thi gi",
            "hoc gi",
            "hoc luc",
            "hoc o dau",
            "co tiet gi",
            "hoc tiet gi",
            "ca hoc nao",
            "ca hoc gi",
            "buoi hoc nao",
        ],
    ) {
        rule
    } else {
        "unsupported"
    }
}

fn resolve_query(t: &str) -> QueryPlan {
    let kind = rule_kind(t);
    let plain = |kind| QueryPlan { kind, filler: None };
    if let Some(special) = dialogue::frame(t).or_else(|| conditions::special(t)) {
        let read_only = t.replace("da danh dau xong", "da xong");
        return plain(if ood::query(&read_only, special) {
            "unsupported"
        } else {
            special
        });
    }
    if let Some((left, right)) = [" va ", " hoac ", ";", "? "]
        .iter()
        .find_map(|sep| t.split_once(sep))
    {
        let a = rule_kind(left);
        let b = rule_kind(right);
        if a != "unsupported" && b != "unsupported" && a != b {
            return plain("unsupported");
        }
    }
    if ood::query(t, kind)
        || any(
            t,
            &["troi mua", "troi co mua", "du bao mua", "co mua khong"],
        )
    {
        return plain("unsupported");
    }
    // Do not let an unfamiliar course name turn an explicit schedule or
    // assignment lookup into an unrelated question. Capability checks above
    // still see the entire input, as does retrieval below.
    let domain_text = t
        .split_once(" mon ")
        .filter(|(prefix, subject)| {
            !subject.is_empty()
                && subject.split_whitespace().count() <= 8
                && any(
                    prefix,
                    &[
                        "lich hoc",
                        "lich thi",
                        "deadline",
                        "bai nhap",
                        "da nop",
                        "chua nop",
                        "can nop gi",
                        "bai nhom",
                    ],
                )
                && !any(
                    subject,
                    &[
                        "giup", "ho", "ai", "duoc", "khong", "chua", "nen", "sao", "doi lich",
                        "doi han", "diem", "dang ky", "kho", "de", "gui", "mua", "lam", "xin",
                        "gi", "the nao",
                    ],
                )
        })
        .map_or(t, |(prefix, _)| prefix);
    let prediction = retrieval::predict(domain_text);
    // A classifier can recognize an academic subject in an unrelated
    // request. Never let intent agreement override a scope veto.
    let agrees = prediction.intent == Some(kind)
        && supported(t, kind)
        && (time::date_mentioned(t)
            || any(t, &["tuan nay", "tuan sau", "tuan toi", "hom qua", "lab"])
            || t.split_whitespace()
                .any(|w| w.chars().any(char::is_numeric)));
    let explicit_news = kind == "news"
        && (tuition_notice(t) || any(t, &["thong bao", "tin dang ky", "tin truong", "ban tin"]));
    if (prediction.outside && !explicit_news) || hybrid::outside(domain_text, hybrid::Domain::Query)
    {
        return plain("unsupported");
    }
    if kind == "unsupported" && (any(t, &["va", "hoac"]) || t.contains(';')) {
        return plain("unsupported");
    }
    let campus = [
        "co phai vac xac len truong khong",
        "co phai len truong khong",
        "vac xac len truong",
    ];
    if let Some(filler) = campus.into_iter().find(|phrase| has(t, phrase)) {
        return QueryPlan {
            kind: "lessons",
            filler: Some(filler),
        };
    }
    let model_available = hybrid::query_available();
    let kind = if !model_available || strong(t, kind) {
        kind
    } else {
        let prior = arbitrate(t, kind, hybrid::query_prediction(t));
        if prior == "unsupported" && agrees {
            kind
        } else {
            prior
        }
    };
    let phrases: &[&str] = match kind {
        "open" => &[
            "co gi di minh",
            "sap di minh",
            "con no gi",
            "gi sap toi tay",
        ],
        "lessons" => &["len truong", "den truong", "phai co mat"],
        "free" => &["co keo di choi", "co ban", "thoi gian trong"],
        "exams" => &["dia diem thi", "len thot", "vao phong khao"],
        "news" => &["truong bao gi", "co gi moi"],
        "submitted" => &["gui roi", "da gui"],
        "draft" => &[
            "dang lam do",
            "lam do",
            "viet do",
            "luu tam",
            "ban nhap",
            "da luu file cho gui",
            "moi luu thoi",
            "cho gui",
        ],
        "group" => &[
            "lam chung",
            "lam cung nhau",
            "tap the",
            "theo cap",
            "theo to",
            "ca to",
        ],
        "requirements" => &["can gui gi", "doi hoi gi", "can dinh kem gi"],
        _ => return plain("unsupported"),
    };
    let paraphrases: &[&str] = match kind {
        "draft" => &[
            "van dang do",
            "chua bam gui",
            "ban thao",
            "lam dang do",
            "dang do",
            "chua hoan tat",
        ],
        "open" => &[
            "van con no",
            "chua hoan thanh",
            "van con thieu",
            "con thieu",
            "phai xu ly",
        ],
        "submitted" => &[
            "gui thanh cong",
            "da hoan tat",
            "da gui di",
            "da hoan thanh",
        ],
        "lessons" => &["co mat tren lop", "den lop", "di hoc", "bat dau luc"],
        "group" => &["lam voi cac ban", "ghep cap", "lam theo doi"],
        "requirements" => &["doi hoi nhung gi", "phai gui kem gi", "can gui kem gi"],
        "news" => &["co bai dang nao", "truong vua dang gi"],
        _ => &[],
    };
    let extra = if model_available { paraphrases } else { &[] };
    let filler = extra.iter().chain(phrases).copied().find(|p| has(t, p));
    QueryPlan { kind, filler }
}

// Drop a conversational aside only if it has no identifier, calendar
// constraint or separate study request. The remaining clause stands alone.
fn foreground(t: &str) -> &str {
    let Some((left, right)) = t.split_once(',') else {
        return t;
    };
    let (left, right) = (left.trim(), right.trim());
    let aside = |part: &str| {
        !part.chars().any(char::is_numeric)
            && !time::date_mentioned(part)
            && !any(
                part,
                &[
                    "mon",
                    "bai",
                    "hoc",
                    "thi",
                    "lop",
                    "lab",
                    "nhap",
                    "nop",
                    "tuan",
                    "hom qua",
                    "thong bao",
                ],
            )
            && [
                "minh tinh ",
                "to tinh ",
                "tinh ",
                "minh dinh ",
                "to dinh ",
                "dang tinh ",
                "so nho ",
                "minh bo lo ",
                "de minh ",
                "de to ",
            ]
            .iter()
            .any(|prefix| part.starts_with(prefix))
    };
    if aside(left) && rule_kind(right) != "unsupported" {
        right
    } else if aside(right) && rule_kind(left) != "unsupported" {
        left
    } else {
        t
    }
}

// Expand whole chat tokens only. Keep punctuation, subject codes and numbers
// intact for the time parser and the strict identifier checks below.
pub(super) fn query_text(text: &str) -> String {
    static SHORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:gi z|j z|hc|hco|hojc|tih|thj|j|ko|khum|hong|hnay|submit|chua up|da up|dl|dline|deadlin|dealine|deadine|deadlien|dedline|lichh|lih hoc|lich hco|lich tih|lich kt|kt gi|kt j|thong bao moi nhat|thoi khoa bieu|truong dang gi|tiet hoc nao|co dang tin|co dang thong bao|dang tin gi|diem qua|nop file loai nao|yeu cau nop gi|mon db|co trong (?:ko|khong))\b").unwrap()
    });
    let original = limited(text).trim_end_matches(['?', '!', '.', ' ']);
    let t = normalize(original.strip_suffix(" ạ").unwrap_or(original));
    // A reason for asking about a schedule is not a second action.
    let t = if original.to_lowercase().contains(" để ") {
        t.rsplit_once(" de ")
            .filter(|(request, why)| {
                matches!(rule_kind(request), "lessons" | "exams" | "open")
                    && !why.chars().any(char::is_numeric)
                    && !time::date_mentioned(why)
                    && !any(why, &["mon", "lab", "thi", "tuan", "lop"])
                    && any(
                        why,
                        &[
                            "dat xe",
                            "chuan bi",
                            "dem giao trinh",
                            "sap xep",
                            "len ke hoach",
                            "di xe",
                        ],
                    )
            })
            .map_or(t.as_str(), |(request, _)| request)
    } else {
        &t
    };
    let t = foreground(t);
    static COLLOQUIAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:",
            r"(?:co )?(?:can |phai )?(?:vac xac )?(?:len truong|di hoc|len lop)(?: (?:k|khong|ko|hay) (?:hay )?(?:duoc )?nghi| (?:k|khong|ko))|",
            r"(?:di hoc|hoc) hay (?:duoc )?nghi|(?:co )?tiet (?:ko|k|khong)|",
            r"lich (?:hco|hok|hock|h0c|hojc)|(?:co )?lich (?:kt|thj)|",
            r"(?:(?:con |dang )?no |sap chay )?(?:deadl|dleadline|deadlline|ddl|dln|dlne|d[e3]adlin[e3]s)|",
            r"(?:chua|da) (?:subm[i1]t|up bai|gui di|gui thanh cong)|",
            r"(?:co )?bai (?:nao )?(?:lam tap the|lam cung nhom|tap the|theo nhom)|",
            r"bai (?:nao )?(?:viet do|lam dang do|moi luu tam)|",
            r"(?:phai |can )?(?:gui|nop|dinh kem|tai len) (?:nhung )?(?:tep|file) (?:nao|gi)|",
            r"(?:ma )?sap (?:dong|het han)|(?:nha )?truong co tin moi gi|",
            r"(?:xin |cho )?(?:minh|tui|to|em) (?:hoi nho|hoi ti|hoi cai|hoi xiu)|",
            r"hom nai|h\.nay|ngay mai kia|tuan nayy|tuan sauu",
            r")\b"
        )).unwrap()
    });
    let t = COLLOQUIAL.replace_all(t, |m: &regex_lite::Captures<'_>| {
        let s = &m[0];
        match s {
            "hom nai" | "h.nay" => "hom nay",
            "ngay mai kia" => "ngay kia",
            "tuan nayy" => "tuan nay",
            "tuan sauu" => "tuan sau",
            "lich kt" | "lich thj" | "co lich kt" | "co lich thj" => "lich thi",
            "truong co tin moi gi" | "nha truong co tin moi gi" => "tin truong",
            _ if has(s, "hoi") => "",
            _ if any(s, &["file", "tep"]) => "nop file gi",
            _ if s.starts_with("chua ") => "chua nop",
            _ if s.starts_with("da ") => "da nop",
            _ if any(s, &["tap the", "nhom"]) => "bai nhom",
            _ if s.starts_with("bai ") => "bai nhap",
            _ if any(s, &["truong", "hoc", "lop", "tiet", "lich"]) => "lich hoc",
            _ => "deadline",
        }
        .to_owned()
    });
    let t = t.as_ref();
    // Correct whole conversational phrases before classification. Never edit
    // course codes, individual digits, or arbitrary words in course names.
    static SPOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:co phai len (?:truong|lop) k|phai di hoc k|",
            r"(?:cai )?(?:dl|deadline) nao (?:sap )?(?:chay|gap)(?: nhat)?|",
            r"(?:cai )?bai (?:luc nay|vua roi|day|kia|do) (?:han bao gio|khi nao (?:nop|den han)|may gio nop)|",
            r"(?:cai )?bai (?:luc nay|vua roi|day|do) (?:phai |can )?nop (?:nhung )?(?:gi|j)|",
            r"hom ni|hom nayy|hnai|ngay mai (?:t |tui )?hc|tuan toi nua|",
            r"lich h0c|lich hocc|lich hojc|lich hox|lic hoc|lich thy|ljch thi|",
            r"thoi khoa bieu|co tiet (?:nao |gi )?buoi|lich kiem tra|",
            r"tuan (?:sau|toi|nay) (?:kiem tra|kt)|(?:dang |con )?no bt|bt nhom|bt nao|",
            r"chua (?:noppp?|sub|gui bai)|(?:da |chua )?submit bai|dealdine|dedlain|deadln|d[e3]adlinee|",
            r"giua ki|cuoi ki|truong co dang tin|thong bao moi|tb moi|tin tuc moi|",
            r"trong (?:hai|ba|bon|nam) ngay toi)\b"
        )).unwrap()
    });
    let t = SPOKEN.replace_all(t, |m: &regex_lite::Captures<'_>| {
        let s = &m[0];
        match s {
            "co phai len truong k" | "co phai len lop k" | "phai di hoc k" => {
                "co phai len truong khong"
            }
            "hom ni" | "hom nayy" | "hnai" => "hom nay",
            "tuan toi nua" => "tuan toi",
            "lich kiem tra" => "lich thi",
            "lich thy" | "ljch thi" => "lich thi",
            "bt nhom" => "bai nhom",
            "bt nao" => "bai nao",
            "da submit bai" => "da nop bai",
            "submit bai" => "nop bai",
            "giua ki" => "giua ky",
            "cuoi ki" => "cuoi ky",
            "tb moi" | "tin tuc moi" | "thong bao moi" | "truong co dang tin" => "thong bao moi",
            "trong hai ngay toi" => "trong 2 ngay toi",
            "trong ba ngay toi" => "trong 3 ngay toi",
            "trong bon ngay toi" => "trong 4 ngay toi",
            "trong nam ngay toi" => "trong 5 ngay toi",
            _ if s.starts_with("ngay mai") => "ngay mai hoc",
            _ if s.starts_with("co tiet") => "co tiet nao buoi",
            _ if s.starts_with("tuan nay") => "tuan nay lich thi",
            _ if s.starts_with("tuan") => "tuan sau lich thi",
            _ if s.ends_with("no bt") || s.starts_with("chua") => "chua nop",
            _ if s.starts_with("li") || s == "thoi khoa bieu" => "lich hoc",
            _ if has(s, "bai") && any(s, &["gi", "j"]) => "bai do can nop gi",
            _ if has(s, "bai") => "bai do khi nao den han",
            _ => "deadline",
        }
    });
    static FILLER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?:^(?:alo |hey )?(?:lumus(?: oi)?|ban oi|cho (?:minh|to|em) hoi(?: chut)?)[, !]+|",
            r"\b(gi|j|nao) (?:v|z|k)[ ?!.]*$|\b(?:t|tui) (hc|hoc|thi|co|con|phai|can)\b|",
            r"\b(?:cho (?:minh|to|tui|em) xin|noi (?:minh|to|tui|em) nghe|toi quen roi|minh quen roi|giup (?:to|tui|em|minh) voi)\b|",
            r"\b(?:ay nhi|ay nhe|thi sao|nha ban|vay ban|giup minh voi|duoc (?:ko|khong)|ak|a nha|moi nguoi|may ba|voi a|cho (?:to|minh|em) nghe voi)[ ?!.]*$)"
        )).unwrap()
    });
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = FILLER.replace_all(&t, "$1$2");
    let t = t.trim();
    let t = t
        .strip_prefix("nay ")
        .map(|rest| format!("hom nay {rest}"))
        .unwrap_or_else(|| t.to_owned());
    SHORT
        .replace_all(&t, |m: &regex_lite::Captures<'_>| {
            let token = m.get(0).unwrap();
            if t[token.end()..]
                .strip_prefix('-')
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
            {
                return token.as_str().to_owned();
            }
            match &m[0] {
                "hc" | "hco" | "hojc" => "hoc",
                "tih" | "thj" => "thi",
                "j" | "gi z" | "j z" => "gi",
                "ko" | "khum" | "hong" => "khong",
                "lichh" => "lich",
                "lih hoc" | "lich hco" => "lich hoc",
                "lich tih" | "lich kt" | "kt gi" | "kt j" => "lich thi",
                "chua up" => "chua nop",
                "da up" => "da nop",
                "thong bao moi nhat" => "thong bao moi",
                "thoi khoa bieu" => "lich hoc",
                "truong dang gi" => "tin truong",
                "tiet hoc nao" => "tiet nao",
                "co dang tin" => "co tin",
                "co dang thong bao" => "co thong bao",
                "dang tin gi" => "tin moi",
                "diem qua" => "xem",
                "nop file loai nao" => "nop file gi",
                "yeu cau nop gi" => "can nop gi",
                "hnay" => "hom nay",
                "submit" => "nop",
                "mon db" => "mon csdl",
                "co trong ko" | "co trong khong" => "co ranh khong",
                _ => "deadline",
            }
            .to_owned()
        })
        .into_owned()
}

pub(super) fn course_name(text: &str) -> String {
    rank::canonical(&normalize(text))
}

// Protect a complete dictionary title in both planning and retrieval. An
// extra date, course, Lab number or other qualifier must still be parsed.
pub(super) fn deadline_topic(text: &str) -> Option<(String, &'static str)> {
    let literal = normalize(limited(text).trim_end_matches(['?', '!', ' ', '.']));
    let title = literal.strip_prefix("deadline ")?;
    let other = faculty::equivalent(title)?;
    Some((title.to_owned(), other))
}

pub(crate) fn query_kind(text: &str) -> String {
    if deadline_topic(text).is_some() {
        return "open".into();
    }
    resolve_query(&query_text(text)).kind.to_owned()
}

// Preserve course names and lab numbers. Ignore question words and dates, which
// already constrain the structured date fields.
fn terms(t: &str, kind: &str) -> Vec<String> {
    static DATES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:",
            r"ngay \d{1,2} thang \d{1,2}(?: nam \d{4})?|",
            r"thu (?:hai|ba|tu|nam|sau|bay|[2-7])|chu nhat|cn|t[2-7]|",
            r"\d{1,2}[/.\-]\d{1,2}(?:[/.\-]\d{2,4})?|",
            r"cuoi tuan (?:sau|toi|nay|truoc)|tuan (?:sau|toi|nay|truoc)|ngay (?:kia|mai|mot|hom nay|hom qua)|",
            r"hom qua|bay gio|hien tai|hien nay|luc nay|buoi (?:sang|trua|chieu|toi)|cuoi tuan|",
            r"thong bao ve|thong bao|tin moi ve|tin truong|tin tuc|ve hoc bong|hoc bong|hoc ky|",
            r"kiem tra lai|kiem tra giup|kiem tra|giua ky|cuoi ky|van dap|",
            r"co ban khong|bao nhieu|thoi khoa bieu|do an|",
            r"yeu cau ve|yeu cau|theo dinh dang|dinh dang|quy dinh ve|quy dinh|quy cach|",
            r"ca hoc|ca thi|buoi hoc|buoi thi|tiet hoc|gio hoc|gio thi|",
            r"lich hoc|lich thi|phong hoc|phong thi|ngay thi|dia diem thi|dia diem|",
            r"mon hoc|hoc phan|",
            r"bai tap|bai nop|bai lam|bai thi|bai nhom|",
            r"ban nhap|bai nhap|soan nhap|dang soan|luu nhap|luu tam|ban thao|",
            r"han nop|han chot|han cuoi|den han|het han|qua han|sap den|sap het|sap toi|",
            r"chua bam gui|chua gui|da gui|gui roi|gui xong|phai gui kem|can gui kem|phai gui|can gui|gui bai|gui nop|cho gui|",
            r"chua nop|da nop|nop roi|nop xong|phai nop|can nop|nop bai|nop lai|nop gi|",
            r"con dang mo|dang mo|con mo|van mo|mo nop|",
            r"hoan thanh|hoan tat|thanh cong|chua xong|da xong|lam xong|",
            r"xem lai|tra cuu|tra lai|coi lai|hoi lai|cho biet|liet ke|ke ten|xem giup|tim giup|",
            r"gom nhung|gom co|gom gi|bao gom|",
            r"o dau|o phong|o lop|o giang duong|tai phong|tai lop|len lop|di hoc|co mat|bat dau|ket thuc|",
            r"van con|van dang|van chua|dang con|hien dang|hien co|con lai|tat ca|toan bo|nhung gi|co gi|",
            r"hoi ve|moi ve|ve mon|ve bai|ve lich|ve hoc phan|ve lop|",
            r"cua mon|cua bai|cua lop|cua hoc phan|trong mon|trong lop|trong tuan",
            r")\b"
        ))
        .unwrap()
    });
    // Strip requests before shorter expressions consume part of a phrase.
    // Don't drop individual words like "ban" or "ve" inside a course title.
    static CHAT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:",
            r"(?:loc|xem|tim|kiem tra|tra|liet ke|nhac|doc|ke|noi|bao|cho) (?:(?:ho|gium|giup|cho) )?(?:minh|to|em|toi)|",
            r"(?:loc|xem|tim|kiem tra|tra|liet ke|luc|soat) (?:ho|gium|dum|giup)|",
            r"(?:bat dau|ket thuc|vao hoc|vao thi) (?:luc |tu )?(?:may gio|khi nao)|",
            r"(?:thi|hoc) (?:o |tai )?phong (?:may|nao)|(?:co |con )?(?:ca|tiet|buoi) (?:hoc |thi )?nao|",
            r"(?:lich hoc|lich thi) (?:cua )?(?:minh|em|tui)|(?:xem|tra|kiem tra) lai giup|",
            r"xin so phong|so phong hoc|muc nhap|he thong ghi nhan|xep sat nhau|(?:nho mang mang|ghi nhan|luu do|nam do|chua gui|chua xong|lam chung|con treo|khoa nop|ca nhom)|",
            r"(?:tu|toi) may gio|may h|ca nao (?:truoc|sau)|ca thi tu|toi han|han toi|",
            r"(?:ho|giup) (?:tui|bon) (?:em|minh)|dung (?:hong|ko)|",
            r"(?:minh|to|em|toi) (?:muon|xin|phai|hoi)|",
            r"(?:cho|giup|ho|gium) (?:minh|to|em|toi)|",
            r"(?:cho|gui) (?:minh|em|to) xin|(?:mo|doc|xem|tim|coi|liet ke) (?:gium|dum|ho|giup)|",
            r"(?:vay troi|vay a|khong bo|khong ban|chua a|di nha|ban nhi|nhe ban)|",
            r"(?:dang o dang|dang o trang thai) nhap|tren he thong|len he thong|lam theo nhom|dang lam do|",
            r"bo sot|con thieu|loc rieng|liet ke ca|(?:tui|to|em|minh) co|tui minh|den luot|duoc chua|cho lop minh|",
            r"ban (?:oi|xem|tim|giup)|cho hoi|luc lai|loc ra|cho xem ca|cho xem|",
            r"(?:minh|to|em) quen (?:mat )?roi|hinh nhu|(?:thay|co) dan|",
            r"(?:ma )?(?:tui |bon )?(?:to|minh|em|tui) (?:dang giu|da|dang|van|con|chua)|",
            r"(?:ma |de )(?:to|minh|em)|may ca|toi han|ngay nao|chot may gio|",
            r"ben lop|ben mon|o lop|o nhung phong|ca thi|gio len lop|",
            r"khoanh rieng|tim lai|cho (?:to|em|minh) nghe|mo danh sach|tinh ca|ke ca|",
            r"lien hai ca|hay cach buoi|may mon lan|vay bo|",
            r"cho xin|cho coi|loc giup|moi chi|trong muc|theo ngay|danh sach|",
            r"ghi phai|loai gi|bao nop|dinh kem tep gi|chua xu ly xong|",
            r"(?:cua |lop )?ben|lam nhom|thuoc nhom|vuong|giup tui|dung khong|ko ta|",
            r"(?:dang )?giu ban nhap|giu bai nhap|",
            r"(?:doc|xem) (?:may |cac )?(?:thong bao|yeu cau)|lich su (?:bai )?da nop|",
            r"to (?:hoc|thi)|(?:bai nao|roi) ben|^ben|(?:thay|co) yeu cau|nop thanh cong|",
            r"rieng mon|rieng hoc phan|ngay hom nay|tren truong|",
            r"(?:nhung |may )?ca nao|ca may|may buoi|may gio|(?:trang thai|dang) nhap|",
            r"lien quan (?:den|toi)|(?:hoi )?ve (lab)|",
            r"(?:check|tra cuu|xem|tim|loc|tra|coi|soi) (?:dum|ho|giup|gium) (?:to|minh|em|tui|t)|",
            r"(?:co |con )?(?:cai |nhung )?(?:deadline|bai nao)|",
            r"chua (?:hoan thanh|lam xong)|phai (?:di hoc|len truong)|",
            r"tiet nao|cai bai|cai tin|o nhung phong|tiet hoc nao|ngoi phong nao|vao hoc|toi lop|len giang duong|",
            r"(?:xem |tim )?tin (?:gi |nao )?moi|ngay (?:hom nay|mai)|",
            r"(?:bai tap|bai|thong bao|tin moi|tin) (?:lien quan den|ve)|",
            r"^check |",
            r"(?:co |con )?(?:can |phai )?(?:du |di )?thi (?:tai )?phong nao|",
            r"(?:hoc|thi) (?:ca may|may ca|may buoi)|(?:hoc|thi) may tiet|can xu ly|phai xu ly|con no deadline|",
            r"(?:co |con )?bai (?:nao )?(?:phai lam chung|theo nhom)|(?:co )?tin nao vua len|",
            r"(?:co |con )?bai nao (?:ma )?sap|(?:gi|nao|khong) (?:ha ban|a ban|nha ban|day nhi)|",
            r"(?:phan|danh sach) (?:cac )?thong bao|tin gi moi|vua roi|",
            r"(?:co |con )?(?:ca|buoi|tiet) (?:hoc |thi )?(?:gi|may)|",
            r"vao (?:luc|phong)|o (?:dau|cho nao)|hoc tai dau|(?:chay|gap) nhat|",
            // Keep an isolated course suffix such as "Giải tích A".
            r"(?:nao|gi|khong|voi|nhi|sao|dau|the) a[?!., ]*$|",
            r"(?:(?:nua|ay|the|vay|di|voi|khong) )?(?:ban(?: oi)?|nha|nhe|nhi|ha|vay|di|voi|ay|ta)[?!., ]*$",
            r")(?:\b|$)"
        ))
        .unwrap()
    });
    static NEWS_STRIP: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:dot nay|lien quan|tim lai|dang kiem|cua truong ve|tu nha truong|cua nha truong|nha truong|tu truong|cua truong|ben truong|tai truong|o truong|truong|ban tin|bai dang|bai viet|moi nhat|gan day|vua dang|vua moi|dang gi|nao ve|gi ve|cap nhat)\b").unwrap()
    });
    static REQ_STRIP: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\b(?:(?:tha |gui )?file code|nen (?:ca )?thu muc|slide hay bao cao|upload gi|nop dang gi|file duoi nao|de keu|chuan bi file|gui nhung gi|co ghi|ben|can tai len|tai len|phai up|loai file nao|nop duoi gi|duoi gi|file loai nao|tep loai nao|huong dan nop|huong dan lam|gom|can co|phai co|dinh kem|gui kem|nop kem|tai lieu gi|file gi|tep gi|doi nop|ra sao)\b",
        )
        .unwrap()
    });
    const STOP: &str = "hom nay mai ngay sang trua chieu toi dem tuan gio luc khi nao co con duoc da se chua dang nop roi cho minh toi cua gi bai mon hoc hocphan han nhom lam can thi tiet xem tim hay mot de thu khong la nhung cac may dau sao nhu the deadline dealine deadine viec nhap luu lich tkb phong lop hoc ranh trong vao tin moi checklist va phai xong nua sap den nhe nhi oi giup voi buoi em coi biet them";
    // Match the full phrase before generic words like "van con" or "mon hoc"
    // disappear. Keep course titles such as "Bao cao tai chinh" intact.
    static OWED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(?:(?:van )?(?:con|dang) no|no bai)\b").unwrap());
    static REPORT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bbai bao cao (?:mon|hoc phan)\b").unwrap());
    let chat = CHAT.replace_all(t, " $1 ");
    let scoped = match kind {
        "open" | "group" => OWED.replace_all(&chat, " "),
        "requirements" => REPORT.replace_all(&chat, " "),
        _ => std::borrow::Cow::Borrowed(chat.as_ref()),
    };
    let cleaned = DATES.replace_all(&scoped, " ");
    let cleaned = match kind {
        "news" => NEWS_STRIP.replace_all(&cleaned, " "),
        "requirements" => REQ_STRIP.replace_all(&cleaned, " "),
        _ => cleaned,
    };
    cleaned
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty() && !STOP.split_whitespace().any(|w| w == *s))
        .take(13)
        .map(String::from)
        .collect()
}

// Lab numbers belong to the label, never to a room, chapter or course code.
pub(super) static LAB_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\blab\s*(?:so\s*)?[-#:]?\s*0*([0-9]+)\b").unwrap());

#[path = "concepts.rs"]
mod concepts;
#[cfg(test)]
#[path = "diagnostics.rs"]
pub(super) mod diagnostics;
#[path = "entities.rs"]
mod entities;
#[path = "learned.rs"]
pub(super) mod learned;
#[path = "rank.rs"]
mod rank;
#[path = "retrieval.rs"]
mod retrieval;

// Both adapters put the real course on the first line. A title like
// "Cơ học" consists entirely of common question words once accents are
// folded. Bind it before stop-word removal, without using a faculty list.
fn source_course(f: &Fact) -> Option<&str> {
    let heading = f.text.lines().next()?;
    match f.kind.as_str() {
        "lesson" | "exam" => Some(heading.split_once(" · ").map_or(heading, |(c, _)| c)),
        "open" | "draft" | "submitted" | "unknown" | "personal" => {
            heading.rsplit_once(" · ").map(|(_, c)| c)
        }
        _ => None,
    }
    .filter(|name| !name.is_empty())
}

fn bound_course(t: &str, facts: &[Fact]) -> Option<(String, String)> {
    let (before, after) = t
        .split_once(" mon ")
        .or_else(|| t.strip_prefix("mon ").map(|s| ("", s)))?;
    if has(after, "mon") {
        return None;
    }
    let name = facts
        .iter()
        .filter_map(source_course)
        .map(normalize)
        .filter(|c| {
            after.strip_prefix(c).is_some_and(|tail| {
                (tail.is_empty() || tail.starts_with(' ')) && !any(tail, &["va", "hoac"])
            })
        })
        .max_by_key(String::len)?;
    let query = format!("{before} {}", &after[name.len()..]);
    Some((name, query.split_whitespace().collect::<Vec<_>>().join(" ")))
}

pub(crate) fn ask(text: &str, today: NaiveDate, facts: &[Fact]) -> Vec<usize> {
    ask_at(text, today.and_time(NaiveTime::MIN), facts)
}

pub(crate) fn ask_at(text: &str, now: chrono::NaiveDateTime, facts: &[Fact]) -> Vec<usize> {
    let today = now.date();
    // Whole bilingual assignment titles may themselves contain an intent
    // word or date. Protect the topic before classifying a bare deadline.
    if let Some((title, other)) = deadline_topic(text) {
        let mut exact = facts
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                if !Submission::Pending.accepts("open", &f.kind) {
                    return None;
                }
                let heading = normalize(f.text.lines().next().unwrap_or_default());
                (has(&heading, &title) || has(&heading, other)).then_some(i)
            })
            .collect::<Vec<_>>();
        if !exact.is_empty() {
            exact.sort_by_key(|&i| (&facts[i].date, &facts[i].time, i));
            return exact;
        }
    }
    let t = query_text(text);
    let plan = resolve_query(&t);
    let kind = plan.kind;
    let binding = if kind == "unsupported" || !has(&t, "mon") {
        None
    } else {
        bound_course(&t, facts)
    };
    let accent = if binding.as_ref().is_some_and(|(name, _)| has(name, "vi mo")) {
        let original = limited(text).to_lowercase();
        ["vi mô", "vĩ mô"]
            .into_iter()
            .find(|s| original.contains(s))
    } else {
        None
    };
    let mut matches: Vec<_> = if let Some((_, short)) = &binding {
        candidates(short, short.clone(), today, facts, plan)
    } else {
        candidates(text, t, today, facts, plan)
    }
    .into_iter()
    .filter(|(i, _)| {
        binding.as_ref().is_none_or(|(name, _)| {
            source_course(&facts[*i]).is_some_and(|c| {
                normalize(c) == *name && accent.is_none_or(|s| c.to_lowercase().contains(s))
            })
        })
    })
    .filter_map(|(i, features)| rank::intent_score(kind, features).map(|score| (i, score)))
    .collect();
    if matches.is_empty()
        && matches!(
            kind,
            "open" | "draft" | "submitted" | "group" | "requirements" | "news"
        )
    {
        let raw = query_text(text);
        if binding.is_none()
            && let Some((phrase, other)) = faculty::topic(&raw)
        {
            let short = raw.replacen(phrase, " ", 1);
            let short = short.split_whitespace().collect::<Vec<_>>().join(" ");
            let short = short.trim_end_matches(" ve").trim_end_matches(" phan");
            // Keep the original plan and recheck every structured filter.
            for (i, x) in candidates(short, short.to_string(), today, facts, plan) {
                if let Some(score) = rank::intent_score(kind, x)
                    && has(&normalize(limited(&facts[i].text)), other)
                {
                    matches.push((i, score));
                }
            }
        }
    }
    matches.sort_by(|&(i, a), &(j, b)| {
        b.total_cmp(&a).then_with(|| {
            let key = |k: usize| (&facts[k].date, &facts[k].time, k);
            if matches!(kind, "news" | "inbox") {
                key(j).cmp(&key(i))
            } else {
                key(i).cmp(&key(j))
            }
        })
    });
    let mut hits = matches.into_iter().map(|(i, _)| i).collect();
    conditions::constrain(&query_text(text), kind, now, facts, &mut hits);
    hits
}

enum FollowUp {
    Nearest,
    Group,
    Draft,
    Filter(String),
    Requirements,
}

// Only an unqualified reference can inherit the last set of assignments.
// Explicit course, lab and time questions otherwise start a fresh lookup.
fn continuation(text: &str) -> Option<FollowUp> {
    let t = query_text(text);
    let phrase = t.trim_end_matches(['?', '!', '.', ' ']);
    let phrase = phrase.strip_suffix(" thoi").unwrap_or(phrase);
    Some(match phrase {
        "gan nhat"
        | "cai nao gan nhat"
        | "cai nao gap nhat"
        | "cai nao can lam truoc"
        | "bai nao can lam truoc"
        | "bai nao gap hon"
        | "cai gap nhat"
        | "uu tien bai nao"
        | "cai nao sap het han"
        | "bai nao gap nhat"
        | "han gan nhat"
        | "deadline gan nhat"
        | "bai nao gan nhat"
        | "han nao gan nhat"
        | "cai nao truoc"
        | "bai nao den han truoc"
        | "sap den han nhat" => FollowUp::Nearest,
        "chi hien bai nhom" | "chi bai nhom" | "bai nhom" | "loc bai nhom" | "chi lay bai nhom" => {
            FollowUp::Group
        }
        "chi bai nhap" | "chi hien bai nhap" | "bai nhap" => FollowUp::Draft,
        "can nop nhung gi" | "can nop gi" | "nop gi" | "nop nhung gi" | "yeu cau la gi"
        | "bai do can nop gi" | "bai nay can nop gi" | "can nop file gi" | "nop file gi"
        | "yeu cau nop bai" => FollowUp::Requirements,
        "hom nay" | "mai" | "ngay mai" | "tuan nay" | "tuan sau" => {
            FollowUp::Filter(phrase.to_owned())
        }
        _ if phrase.starts_with("chi mon ") || phrase.starts_with("con mon ") => {
            FollowUp::Filter(phrase[4..].to_owned())
        }
        _ => return None,
    })
}

pub(crate) fn is_follow_up(text: &str) -> bool {
    continuation(text).is_some()
}

pub(crate) fn asks_requirements(text: &str) -> bool {
    matches!(continuation(text), Some(FollowUp::Requirements))
}

// The UI resolves the preceding results by stable assignment IDs against
// the current account. A follow-up may only narrow this slice.
pub(crate) fn follow_up(text: &str, now: chrono::NaiveDateTime, facts: &[Fact]) -> Vec<usize> {
    use chrono::Timelike;
    match continuation(text) {
        Some(FollowUp::Nearest) => {
            let mut hits = ask("Bài nào chưa nộp?", now.date(), facts);
            let due = |i: usize| conditions::due(&facts[i]);
            let minute = now
                .with_second(0)
                .and_then(|n| n.with_nanosecond(0))
                .unwrap_or(now);
            let next = hits
                .iter()
                .filter_map(|&i| due(i))
                .filter(|&d| d >= minute)
                .min();
            hits.retain(|&i| next.is_some() && due(i) == next);
            hits
        }
        Some(FollowUp::Group) => ask("Bài nhóm?", now.date(), facts),
        Some(FollowUp::Draft) => ask("Bài nháp?", now.date(), facts),
        Some(FollowUp::Requirements) => ask("Cần nộp những gì?", now.date(), facts),
        Some(FollowUp::Filter(filter)) => ask(&format!("Bài chưa nộp {filter}"), now.date(), facts),
        None => Vec::new(),
    }
}

#[cfg(test)]
fn fixture(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(if env!("CARGO_PKG_NAME") == "lumus-core" {
            "../../../scripts"
        } else {
            "../../scripts"
        })
        .join("intelligence/fixtures")
        .join(name)
}

fn candidates(
    text: &str,
    t: String,
    today: NaiveDate,
    facts: &[Fact],
    plan: QueryPlan,
) -> Vec<(usize, rank::Features)> {
    if plan.kind == "unsupported" {
        return Vec::new();
    }
    #[cfg(test)]
    diagnostics::parsed();
    if !has(&t, "ctdl va gt")
        && let Some(pair) = entities::course_pair(limited(text))
    {
        let mut rows: Vec<_> = pair
            .iter()
            .flat_map(|q| single_course(q, query_text(q), today, facts, plan))
            .collect();
        rows.sort_by(|(i, a), (j, b)| i.cmp(j).then_with(|| b[2].total_cmp(&a[2])));
        rows.dedup_by_key(|r| r.0);
        return rows;
    }
    single_course(text, t, today, facts, plan)
}

#[path = "query_time.rs"]
mod query_time;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Submission {
    Pending,
    Draft,
    Submitted,
    Any,
}

impl Submission {
    fn parse(t: &str, kind: &str) -> Option<Self> {
        let submitted = any(t, &["da nop", "nop roi", "da gui xong", "nop xong"]);
        let pending = any(t, &["chua nop", "chua gui", "chua xong"]);
        if submitted && pending {
            return None;
        }
        Some(match kind {
            "draft" => Self::Draft,
            "submitted" => Self::Submitted,
            "group" | "requirements" if submitted => Self::Submitted,
            "open" | "group" => Self::Pending,
            "requirements" if pending => Self::Pending,
            _ => Self::Any,
        })
    }

    fn accepts(self, kind: &str, record: &str) -> bool {
        match kind {
            "status" | "content" => {
                matches!(record, "open" | "submitted" | "done" | "unknown" | "draft")
            }
            "countdown" => matches!(record, "open" | "personal" | "draft"),
            "search" => true,
            "done" => matches!(record, "done" | "personal_done"),
            "lessons" => record == "lesson",
            "exams" => record == "exam",
            "free" | "schedule" => matches!(record, "lesson" | "exam"),
            "requirements" if record == "personal" => false,
            _ => match self {
                Self::Pending => matches!(record, "open" | "personal" | "draft"),
                Self::Draft => record == "draft",
                Self::Submitted => record == "submitted",
                Self::Any if kind == "requirements" => {
                    matches!(record, "open" | "draft" | "submitted" | "unknown")
                }
                Self::Any => record == kind,
            },
        }
    }
}

// Keep structured constraints separate from the text scored by the ranker.
struct ParsedQuery {
    kind: &'static str,
    status: Submission,
    group_only: bool,
    window: query_time::Window,
    lab: Option<String>,
    course_codes: Vec<String>,
    conflict: Option<&'static str>,
    topic: String,
    filters: Vec<String>,
    normalized: String,
}

impl ParsedQuery {
    fn parse(text: &str, mut t: String, today: NaiveDate, plan: QueryPlan) -> Option<Self> {
        let QueryPlan { kind, filler } = plan;
        // Accent folding turns the politeness particle "ạ" into the course suffix "A".
        let end = limited(text).trim_end_matches(['?', '!', '.', ',', ' ']);
        let request = end.strip_suffix(" ạ").unwrap_or(end);
        // "học máy" and "học mấy" collapse to the same ASCII phrase.
        if request.len() != limited(text).len() || t.contains("hoc may") {
            t = query_text(&request.to_lowercase().replace("học máy", "ml"));
        }
        let status = Submission::parse(&t, kind)?;
        let group_only = kind == "group"
            || (matches!(kind, "draft" | "submitted" | "requirements")
                && any(
                    &t,
                    &["bai nhom", "bai tap nhom", "do an nhom", "bai cua nhom"],
                )
                && !any(&t, &["ke ca", "tinh ca", "bao gom"]));
        let window = query_time::Window::parse(text, &mut t, today)?;
        t = dialogue::strip(&conditions::clean(&t, kind), kind);
        if kind == "news" && any(&t, &["hoc bong", "hbkk", "hbkkht", "scholarship"]) {
            t = t.replace("con han", " ").replace("het han", " ");
        }
        let mut labs = LAB_NUMBER.captures_iter(&t);
        let lab = labs.next().and_then(|m| m.get(1)).map(|m| m.as_str());
        if labs.next().is_some() {
            return None;
        }
        let topic = LAB_NUMBER.replace(&t, "lab");
        let topic = rank::canonical(&topic);
        // Remove a conversational purpose clause after the structured filters.
        // Never drop identifiers or an explicit subject from this suffix.
        let topic = topic
            .split_once(" de ")
            .filter(|(_, tail)| {
                limited(text).contains(" để ")
                    && ["minh ", "em ", "tui ", "to ", "t ", "con "]
                        .iter()
                        .any(|prefix| tail.starts_with(prefix))
                    && !tail.chars().any(char::is_numeric)
                    && !any(tail, &["mon", "lab", "hoc phan"])
            })
            .map_or(topic.as_str(), |(q, _)| q);
        let kind_for_terms = if matches!(kind, "inbox" | "search") {
            "news"
        } else {
            kind
        };
        let mut filters = match filler {
            Some(phrase) => terms(&topic.replacen(phrase, " ", 1), kind_for_terms),
            None => terms(topic, kind_for_terms),
        };
        // Remaining discourse particles cannot identify a course. Preserve short
        // subject words (e.g. "vi", "ly", "ve") and all numeric identifiers.
        filters.retain(|q| {
            !matches!(
                q.as_str(),
                "tui" | "ay" | "vay" | "dum" | "gium" | "ko" | "ha" | "hong" | "luon" | "chu"
            )
        });
        // Never silently discard a trailing course code on long questions.
        if filters.len() > 12 {
            return None;
        }
        if lab.is_some() {
            filters.retain(|q| q != "lab");
        }

        entities::refine(text, &mut filters, window.dated());
        // Folding accents merges two different course names. Reject an
        // explicit conflict while still supporting unaccented titles.
        let conflict = if has(&t, "vi mo") {
            let question = limited(text).to_lowercase();
            match (question.contains("vi mô"), question.contains("vĩ mô")) {
                (true, false) => Some("vĩ mô"),
                (false, true) => Some("vi mô"),
                _ => None,
            }
        } else {
            None
        };
        static COURSE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^[a-z]{2,8}[0-9]{2,6}[a-z]?$").unwrap());
        let course_codes = filters
            .iter()
            .filter(|w| COURSE.is_match(w))
            .cloned()
            .collect();
        Some(Self {
            kind,
            status,
            group_only,
            window,
            lab: lab.map(str::to_owned),
            course_codes,
            conflict,
            topic: topic.to_owned(),
            filters,
            normalized: t,
        })
    }
}

fn single_course(
    text: &str,
    t: String,
    today: NaiveDate,
    facts: &[Fact],
    plan: QueryPlan,
) -> Vec<(usize, rank::Features)> {
    let Some(parsed) = ParsedQuery::parse(text, t, today, plan) else {
        return Vec::new();
    };
    let ParsedQuery {
        kind,
        status,
        group_only,
        window,
        lab,
        course_codes,
        conflict,
        topic,
        filters,
        normalized: t,
    } = parsed;
    let equivalent = if kind == "search" {
        faculty::equivalent(t.trim())
    } else {
        None
    };
    let lab = lab.as_deref();
    if kind == "search" && filters.is_empty() && lab.is_none() {
        return vec![];
    }
    let topics = chat::Topics::new(&filters);
    let sentence = retrieval::Sentence::new(&filters);
    let mut semantic = Vec::new();
    let mut docs = Vec::new();
    let mut matches = Vec::new();
    for (i, f) in facts.iter().enumerate() {
        #[cfg(test)]
        diagnostics::mark(i, diagnostics::Stage::Kind);
        if !status.accepts(kind, &f.kind) {
            continue;
        }
        #[cfg(test)]
        diagnostics::mark(i, diagnostics::Stage::Date);
        if !window.accepts_date(&f.date) {
            continue;
        }
        #[cfg(test)]
        diagnostics::mark(i, diagnostics::Stage::Time);
        if !window.accepts_time(&f.time) {
            continue;
        }
        #[cfg(test)]
        diagnostics::mark(i, diagnostics::Stage::Course);
        if conflict.is_some_and(|other| limited(&f.text).to_lowercase().contains(other)) {
            continue;
        }
        if filters.is_empty() && !group_only && lab.is_none() {
            #[cfg(test)]
            diagnostics::mark(i, diagnostics::Stage::Ranked);
            matches.push((i, [1.; 5]));
            continue;
        }
        let words = normalize(limited(&f.text));
        let words = if matches!(kind, "news" | "inbox" | "search")
            && any(&words, &["hbkk", "hbkkht", "hoc bong khuyen khich"])
        {
            format!("{words} hoc bong khuyen khich hoc tap hbkk hbkkht")
        } else {
            words
        };
        let words = if words.contains("hoc may") {
            normalize(&limited(&f.text).to_lowercase().replace("học máy", "ml"))
        } else {
            words
        };
        #[cfg(test)]
        diagnostics::mark(i, diagnostics::Stage::Group);
        if group_only && !any(&words, &["bai nhom", "bai tap nhom", "do an nhom"]) {
            continue;
        }
        #[cfg(test)]
        diagnostics::mark(i, diagnostics::Stage::Lab);
        if let Some(number) = lab {
            // A link to another Lab in a description cannot prove that
            // Lab's submission status, due time, or requirements.
            let identity = if matches!(kind, "status" | "requirements" | "countdown" | "content") {
                words.lines().next().unwrap_or_default()
            } else {
                &words
            };
            if !LAB_NUMBER.captures_iter(identity).any(|m| &m[1] == number) {
                continue;
            }
        }
        #[cfg(test)]
        diagnostics::mark(i, diagnostics::Stage::Identifier);
        if !course_codes.is_empty() {
            let title = rank::canonical(&words);
            if !course_codes.iter().all(|code| has(&title, code)) {
                continue;
            }
        }
        // Exact bilingual glossary matches are valid alongside same-language
        // results. Keep date, code and Lab checks above this branch.
        let words = if equivalent.is_some_and(|alt| has(&words, alt)) {
            format!("{words} {}", t.trim())
        } else {
            words
        };
        if filters.is_empty() {
            #[cfg(test)]
            diagnostics::mark(i, diagnostics::Stage::Ranked);
            matches.push((i, [1.; 5]));
        } else if let Some(doc) =
            rank::Document::new(i, &LAB_NUMBER.replace_all(&words, "lab"), &filters)
        {
            #[cfg(test)]
            diagnostics::mark(i, diagnostics::Stage::Lexical);
            let phrase = topics.as_ref().and_then(|topics| {
                doc.matching_index(topics.required())?;
                topics.similarity(&rank::canonical(&words))
            });
            let dense = sentence.as_ref().and_then(|s| s.score(&doc, &words));
            if let Some(score) = phrase.into_iter().chain(dense).reduce(f32::max) {
                semantic.push((i, score));
            }
            docs.push(doc);
        }
    }
    if filters.is_empty() {
        matches
    } else {
        let mut ranked = rank::features(&docs, &filters);
        // Only score candidates that passed the structured constraints.
        // Both input vectors are in source order.
        let mut semantic = semantic.into_iter().peekable();
        for (i, features) in &mut ranked {
            let similarity = semantic
                .next_if(|(index, _)| *index == *i)
                .map_or(0., |(_, sim)| sim);
            retrieval::rerank(features, similarity, &filters, &facts[*i].text);
        }
        #[cfg(test)]
        if std::env::var_os("LUMUS_EXPORT_PAIRS").is_some() {
            return ranked;
        }
        #[cfg(test)]
        for (i, x) in &ranked {
            if rank::intent_score(kind, *x).is_some() {
                diagnostics::mark(*i, diagnostics::Stage::Ranked);
            }
        }
        #[cfg(test)]
        if std::env::var_os("LUMUS_NO_RETRY").is_some() {
            return ranked;
        }
        if docs.is_empty()
            || ranked
                .iter()
                .any(|(_, x)| rank::intent_score(kind, *x).is_some())
        {
            return ranked;
        }
        let anchored = lab.is_some() || window.dated();
        if kind == "search" {
            return concepts::recover(&topic, &filters, &docs, facts);
        }
        let mut retry = rank::retry(&docs, &filters, &t, anchored);
        if retry.is_empty() {
            retry = retrieval::retry(text, &filters, &docs, anchored);
        }
        if !retry.is_empty() {
            #[cfg(test)]
            for (i, _) in &retry {
                diagnostics::mark(*i, diagnostics::Stage::Retry);
            }
            return retry;
        }
        let recovered = concepts::recover(&topic, &filters, &docs, facts);
        #[cfg(test)]
        for (i, _) in &recovered {
            diagnostics::mark(*i, diagnostics::Stage::Semantic);
        }
        recovered
    }
}

// Lesson times include the end of the period. Exams follow the calendar's
// 90-minute estimate. Only report gaps for days with a known timetable.
pub(crate) fn lesson_window(text: &str, today: NaiveDate) -> (NaiveDate, u32) {
    let mut t = query_text(text);
    query_time::Window::parse(text, &mut t, today)
        .and_then(|w| w.bounds())
        .unwrap_or((today, 36))
}

// The days a question is about, and the part of the day.
pub(crate) struct When {
    pub from: NaiveDate,
    pub to: NaiveDate,
    // Nothing else is said: "chiều thứ ba".
    pub alone: bool,
    window: Option<query_time::Window>,
}
impl When {
    pub(crate) fn days(from: NaiveDate, to: NaiveDate) -> Self {
        Self {
            from,
            to,
            alone: false,
            window: None,
        }
    }
    pub(crate) fn day(day: NaiveDate) -> Self {
        Self::days(day, day)
    }
    // "chiều ", or nothing for the whole day.
    pub(crate) fn part(&self) -> &'static str {
        self.window.as_ref().map_or("", |w| w.part())
    }
    pub(crate) fn holds(&self, day: NaiveDate, at: NaiveTime) -> bool {
        (self.from..=self.to).contains(&day)
            && self.window.as_ref().is_none_or(|w| {
                w.accepts_date(&day.to_string()) && w.accepts_time(&at.format("%H:%M").to_string())
            })
    }
}
pub(crate) fn asked_when(text: &str, today: NaiveDate) -> Option<When> {
    static MONTH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bthang (nay|sau|1[0-2]|[1-9])\b").unwrap());
    static FILLER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:hom (?:nay|qua|kia)|(?:cuoi )?tuan (?:nay|sau|toi|truoc)|cuoi tuan|ngay (?:mai|kia)|mai|",
            r"thu (?:hai|ba|tu|nam|sau|bay|[2-7])|t[2-7]|chu nhat|cn|\d{1,2}/\d{1,2}(?:/\d{2,4})?|",
            r"sang|trua|chieu|toi|dem|nay|buoi|ngay|con|thi|sao|vao|nhe|nha|a|ha|nhi)\b"
        ))
        .unwrap()
    });
    let mut t = query_text(text);
    let original = t.clone();
    if let Some(window) = query_time::Window::parse(text, &mut t, today)
        && let Some((mut from, count)) = window.bounds()
    {
        // "Thứ năm tới", said on a Thursday, is next week's. Without its marks "toi" may be the evening.
        static NEXT: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?:thứ \S+|t[2-7]|chủ nhật|cn) tới(?: |$)").unwrap());
        if from == today && count == 1 && NEXT.is_match(&text.to_lowercase()) {
            from = from + chrono::Days::new(7);
        }
        return Some(When {
            from,
            to: from + chrono::Days::new(u64::from(count) - 1),
            alone: FILLER.replace_all(&t, " ").trim().is_empty(),
            window: Some(window.any_clock()),
        });
    }
    let now = today.with_day(1)?;
    static DAY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bngay (\d{1,2})(?: thang (\d{1,2}))?\b").unwrap());
    if let Some(day) = DAY.captures(&original) {
        let n: u32 = day[1].parse().ok()?;
        // "Ngày 9" is the next one.
        let months = match day.get(2) {
            Some(m) => (m.as_str().parse::<u32>().ok()? + 12 - today.month()) % 12,
            None => u32::from(n < today.day()),
        };
        return Some(When::day((now + chrono::Months::new(months)).with_day(n)?));
    }
    let month = &MONTH.captures(&original)?[1];
    let first = match month {
        "nay" => now,
        "sau" => now + chrono::Months::new(1),
        n => {
            let n: u32 = n.parse().ok()?;
            now + chrono::Months::new((n + 12 - today.month()) % 12)
        }
    };
    Some(When::days(
        first,
        (first + chrono::Months::new(1)).pred_opt()?,
    ))
}

#[cfg(test)]
pub(crate) fn availability(text: &str, today: NaiveDate, facts: &[Fact]) -> String {
    availability_at(text, today.and_time(NaiveTime::MIN), facts)
}
pub(crate) fn availability_at(text: &str, now: chrono::NaiveDateTime, facts: &[Fact]) -> String {
    use chrono::Timelike;
    let today = now.date();
    let t = query_text(text);
    let (day, count) = lesson_window(text, today);
    if count != 1 {
        return "Chọn một ngày cụ thể, ví dụ “Chiều thứ Sáu có rảnh không?”.".into();
    };
    let missing = "Chưa đủ dữ liệu lịch học cho ngày này. Hãy kiểm tra lịch gốc.";
    let (mut cursor, limit) = if has(&t, "chieu") {
        (720, 1080)
    } else if has(&t, "sang") {
        (420, 720)
    } else if any(&t, &["toi nay", "toi mai", "buoi toi", "toi thu"]) {
        (1080, 1320)
    } else {
        (420, 1320)
    };
    if day == today {
        cursor = cursor.max(now.time().num_seconds_from_midnight() / 60);
        if cursor >= limit {
            return "Khung giờ bạn hỏi đã qua rồi.".into();
        }
    }
    let minutes = |s: &str| {
        NaiveTime::parse_from_str(s, "%H:%M")
            .ok()
            .map(|t| t.num_seconds_from_midnight() / 60)
    };
    let clock = |m: u32| format!("{:02}:{:02}", m / 60, m % 60);
    let date = day.to_string();
    let mut busy = Vec::new();
    let mut personal = Vec::new();
    for f in facts
        .iter()
        .filter(|f| f.kind == "personal" && f.date == date)
    {
        if let Some(m) = minutes(&f.time).filter(|&m| m >= cursor && m < limit) {
            personal.push(clock(m))
        }
    }
    let mut exams = false;
    let mut lessons = false;
    for f in facts
        .iter()
        .filter(|f| f.date == date && matches!(f.kind.as_str(), "lesson" | "exam"))
    {
        let (start, end) = f.time.split_once('-').unwrap_or((&f.time, ""));
        let Some(a) = minutes(start) else {
            return missing.into();
        };
        let b = if f.kind == "exam" {
            exams = true;
            a + 90
        } else if let Some(b) = minutes(end).filter(|b| *b > a) {
            lessons = true;
            b
        } else {
            return missing.into();
        };
        busy.push((a, b));
    }
    if !lessons && !exams {
        return missing.into();
    }
    busy.sort_unstable();
    let mut gaps = Vec::new();
    for (a, b) in busy.into_iter().chain([(limit, limit)]) {
        if cursor >= limit {
            break;
        }
        if a > cursor {
            gaps.push(format!("{}–{}", clock(cursor), clock(a.min(limit))))
        }
        cursor = cursor.max(b);
    }
    let note = if gaps.is_empty() {
        "Chưa thấy khoảng trống".into()
    } else {
        format!("Khoảng trống theo lịch đã lưu: {}", gaps.join(", "))
    };
    personal.sort();
    personal.dedup();
    let reminders = if personal.is_empty() {
        String::new()
    } else {
        format!(
            " Việc cá nhân đến hạn lúc {}. Chưa có thời lượng để trừ vào giờ rảnh.",
            personal.join(", ")
        )
    };
    let caveat = if lessons {
        ""
    } else {
        " Chưa thấy buổi học trong ngày, bạn kiểm tra thêm lịch học nhé."
    };
    format!(
        "{} · {note}. Chỉ tính lịch học và thi.{}{caveat}{reminders}",
        day.format("%d/%m"),
        if exams {
            " Mỗi ca thi ước tính 90 phút."
        } else {
            ""
        }
    )
}

#[cfg(test)]
mod fusion {
    use super::*;

    #[test]
    fn retrieval_binds_identifiers_and_ranks_direct_matches() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let facts = [
            ("open", "Lab 12 CS101 phần 2", "2026-12-22", "09:00"),
            ("open", "Lab02 CS101", "2026-12-22", "10:00"),
            ("open", "Lab 2 CS1010", "2026-12-22", "11:00"),
            ("lesson", "Cơ sở dữ liệu", "2026-12-22", "08:00-09:30"),
            ("lesson", "CSDL", "2026-12-22", "09:30-11:00"),
            ("submitted", "CS101", "2026-12-20", "17:00"),
            ("submitted", "CS101", "2026-12-19", "17:00"),
        ]
        .map(|(kind, text, date, time)| Fact {
            kind: kind.into(),
            text: text.into(),
            date: date.into(),
            time: time.into(),
        });
        assert_eq!(ask("Yêu cầu của Lab 2 môn CS101?", today, &facts), [1]);
        assert!(ask("Lab 02 CS102 cần nộp gì?", today, &facts).is_empty());
        assert_eq!(ask("Lịch học CSDL mai", today, &facts), [4, 3]);
        assert_eq!(ask("Lịch học lúc 8h mai", today, &facts), [3]);
        assert_eq!(ask("Lịch học lúc 8h mai ạ?", today, &facts), [3]);
        assert_eq!(ask("Hôm qua đã nộp bài nào?", today, &facts), [5]);
    }

    #[test]
    fn course_numbers_and_date_ranges_are_independent_of_lab_numbers() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let facts = [
            ("Lab 1 Vật lý 2", "2026-12-21"),
            ("Lab 01 Vật lý 1", "2026-12-22"),
            ("Lab 11 Vật lý 1", "2026-12-23"),
        ]
        .map(|(text, date)| Fact {
            kind: "open".into(),
            text: text.into(),
            date: date.into(),
            time: "09:00".into(),
        });
        assert_eq!(ask("Lab 1 Vật lý 1 cần nộp gì?", today, &facts), [1]);
        assert_eq!(
            ask("Bài nào chưa nộp từ 22/12 đến 23/12?", today, &facts),
            [1, 2]
        );
        assert!(ask("Bài nào chưa nộp từ 23/12 đến 22/12?", today, &facts).is_empty());
    }

    #[test]
    fn distinguish_weak_and_strong_rules() {
        hybrid::with_prediction(Some("draft"), None, || {
            assert_eq!(query_kind("Bài nào đang làm dở?"), "draft");
            assert_eq!(query_kind("Mai thi phòng nào?"), "exams");
            assert_eq!(query_kind("Bài hát nào đang hot?"), "unsupported");
            assert_eq!(query_kind("Mua trà sữa ở đâu?"), "unsupported");
        });
        hybrid::with_prediction(Some("unsupported"), None, || {
            assert_eq!(query_kind("Phòng còn chỗ không?"), "unsupported");
            assert_eq!(query_kind("Lịch thi CSDL"), "exams");
            assert_eq!(query_kind("Địa điểm thi CSDL?"), "exams");
        });
    }

    #[test]
    fn chat_terms_preserve_subject_and_identifiers() {
        assert_eq!(
            terms("loc ho minh bai mon ban ve chua xong di nhe!", "open"),
            ["ban", "ve"]
        );
        assert_eq!(
            terms(
                "cho to xem yeu cau cua lab 03 mon cs201 voi a?",
                "requirements"
            ),
            ["lab", "03", "cs201"]
        );
        assert_eq!(
            terms("hoi ve lab 11 mon cs201 can nop file gi", "requirements"),
            ["lab", "11", "cs201"]
        );
        assert_eq!(
            terms("tim giup em thong bao lien quan den ky tuc xa nha", "news"),
            ["ky", "tuc", "xa"]
        );
    }

    #[test]
    fn scoped_query_terms_keep_subject_and_lab_filters() {
        assert_eq!(terms("con no bai nao mon cs201", "open"), ["cs201"]);
        assert_eq!(
            terms("lich hoc mon giai tich a?", "lessons"),
            ["giai", "tich", "a"]
        );
        assert_eq!(terms("tin truong nao ve hoc bong asean", "news"), ["asean"]);
        assert_eq!(
            terms(
                "bai bao cao mon cs201 nop theo dinh dang gi",
                "requirements"
            ),
            ["cs201"]
        );
        assert_eq!(
            terms("yeu cau bai mon bao cao tai chinh", "requirements"),
            ["bao", "cao", "tai", "chinh"]
        );
        hybrid::with_prediction(Some("unsupported"), None, || {
            assert_eq!(query_kind("Yêu cầu của Lab 7 môn CS201?"), "requirements");
        });
        hybrid::with_prediction(Some("free"), None, || {
            assert_eq!(query_kind("Phòng máy A8 còn trống không?"), "unsupported");
            assert_eq!(query_kind("Tôi rảnh trước lúc vào phòng máy chứ?"), "free");
        });
    }

    #[test]
    fn confidence_requires_an_anchor_and_margin() {
        let draft = |score, margin, accepted| {
            Some(hybrid::Prediction {
                label: "draft",
                score,
                margin,
                accepted,
            })
        };
        hybrid::with_scores(draft(0.52, 0.29, false), None, || {
            assert_eq!(query_kind("Nháp"), "draft");
        });
        hybrid::with_scores(draft(0.50, 0.01, false), None, || {
            assert_eq!(query_kind("Nháp"), "unsupported");
        });
        hybrid::with_scores(draft(0.73, 0.58, true), None, || {
            assert_eq!(query_kind("Bản thảo CS101"), "unsupported");
        });
        hybrid::with_scores(draft(0.92, 0.87, true), None, || {
            assert_eq!(query_kind("Bản thảo CS101"), "draft");
            assert_eq!(query_kind("Mai mua gì?"), "unsupported");
            assert_eq!(query_kind("Xóa lịch học CS101"), "unsupported");
        });
        hybrid::with_prediction(None, None, || {
            assert_eq!(query_kind("Bản thảo CS101"), "unsupported");
            assert_eq!(query_kind("Nháp"), "draft");
        });
    }

    #[test]
    fn generic_context_is_not_independent_support() {
        let p = hybrid::Prediction {
            label: "lessons",
            score: 0.68,
            margin: 0.36,
            accepted: false,
        };
        hybrid::with_scores(Some(p), None, || {
            assert_eq!(query_kind("Giờ học hiện theo múi giờ nào?"), "unsupported");
            assert_eq!(query_kind("Mai học lúc nào?"), "lessons");
        });
    }

    #[test]
    fn corrected_kind_still_needs_matching_records() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let facts = ["Lab 01 CS101", "Lab 02 CS101", "Lab 01 CS102"].map(|name| Fact {
            kind: "draft".into(),
            text: name.into(),
            date: "2026-12-22".into(),
            time: "14:00".into(),
        });
        hybrid::with_prediction(Some("draft"), None, || {
            assert_eq!(ask("Mai Lab 1 CS101 đang làm dở?", today, &facts), [0]);
            assert_eq!(ask("Mai Lab 1 CS101 vẫn đang dở?", today, &facts), [0]);
            assert!(ask("Mai Lab 1 CS103 vẫn đang dở?", today, &facts).is_empty());
            assert!(ask("Lab 1 CS103 đang làm dở?", today, &facts).is_empty());
            assert!(ask("Hôm nay Lab 1 CS101 đang làm dở?", today, &facts).is_empty());
        });
    }
}

#[cfg(test)]
mod structured_tests {
    use super::*;
    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
    }
    fn fact(kind: &str, text: &str, date: &str, time: &str) -> Fact {
        Fact {
            kind: kind.into(),
            text: text.into(),
            date: date.into(),
            time: time.into(),
        }
    }

    #[test]
    fn submission_scope_and_identifiers() {
        let records = [
            fact("submitted", "Bài nhóm Lab 02 CS221", "2026-12-21", "08:00"),
            fact("draft", "Bài nhóm Lab 2 CS221", "2026-12-21", "08:00"),
            fact("submitted", "Lab 2 CS221", "2026-12-21", "08:00"),
            fact("submitted", "Bài nhóm Lab 20 CS221", "2026-12-21", "08:00"),
            fact("submitted", "Bài nhóm Lab 2 CS2210", "2026-12-21", "08:00"),
        ];
        assert_eq!(
            ask("Bài nhóm Lab 2 CS221 đã nộp hôm nay", today(), &records),
            [0]
        );
        assert_eq!(
            ask("Bản nháp bài nhóm Lab 2 CS221 hôm nay", today(), &records),
            [1]
        );
        assert!(ask("Lab 2 CS221 đã nộp và chưa nộp", today(), &records).is_empty());
    }

    #[test]
    fn weekday_window_and_start_time_are_both_required() {
        let records = [
            fact("lesson", "IT215", "2026-12-29", "08:00-11:00"),
            fact("lesson", "IT215", "2026-12-30", "09:00-11:00"),
            fact("lesson", "IT215", "2026-12-31", "07:15-11:00"),
            fact("lesson", "IT215", "2026-12-22", "07:15-11:00"),
            fact("lesson", "IT2150", "2026-12-29", "07:15-11:00"),
        ];
        assert_eq!(
            ask(
                "Lịch học IT215 từ thứ hai đến thứ tư tuần sau trước 9h",
                today(),
                &records
            ),
            [0]
        );
        assert_eq!(
            ask("Lịch học IT215 trong 3 ngày tới", today(), &records),
            [3]
        );
        assert!(ask("Lịch học IT215 từ 28/12 đến 23/12", today(), &records).is_empty());
    }
}
