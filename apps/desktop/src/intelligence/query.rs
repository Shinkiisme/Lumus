use super::*;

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
        "tin hoc phi",
        "tin dang ky",
        "ban tin",
    ]) || (has(t, "thu vien") && has(t, "dang gi"))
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
    } else if has(t, "luu nhap") || has(&t.replace("nhap hoc", " "), "nhap") {
        "draft"
    } else if is(&["da nop", "nop roi", "da gui xong", "nop xong"]) {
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
            "news" => &["tin truong", "tin tuc", "thong bao moi", "tin dang ky"],
            "exams" => &[
                "lich thi",
                "xem ngay thi",
                "thi mon",
                "thi phong",
                "phong thi",
                "ca thi",
                "buoi thi",
                "thi luc",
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
    if ood::query(t, kind) || hybrid::outside(t, hybrid::Domain::Query) {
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
        arbitrate(t, kind, hybrid::query_prediction(t))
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

pub(crate) fn query_kind(text: &str) -> String {
    resolve_query(&normalize(limited(text))).kind.to_owned()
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
            r"lien quan den|(?:hoi )?ve (lab)|",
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
static LAB_NUMBER: LazyLock<Regex> =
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

pub(crate) fn ask(text: &str, today: NaiveDate, facts: &[Fact]) -> Vec<usize> {
    let t = normalize(limited(text));
    let plan = resolve_query(&t);
    let kind = plan.kind;
    let mut matches: Vec<_> = candidates(text, t, today, facts, plan)
        .into_iter()
        .filter_map(|(i, features)| rank::intent_score(kind, features).map(|score| (i, score)))
        .collect();
    matches.sort_by(|&(i, a), &(j, b)| {
        b.total_cmp(&a).then_with(|| {
            let key = |k: usize| (&facts[k].date, &facts[k].time, k);
            if kind == "news" {
                key(j).cmp(&key(i))
            } else {
                key(i).cmp(&key(j))
            }
        })
    });
    matches.into_iter().map(|(i, _)| i).collect()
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
    if let Some(pair) = entities::course_pair(limited(text)) {
        let mut rows: Vec<_> = pair
            .iter()
            .flat_map(|q| single_course(q, normalize(q), today, facts, plan))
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
            "lessons" => record == "lesson",
            "exams" => record == "exam",
            "free" => matches!(record, "lesson" | "exam"),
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
            t = normalize(&request.to_lowercase().replace("học máy", "ml"));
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
        let mut filters = match filler {
            Some(phrase) => terms(&topic.replacen(phrase, " ", 1), kind),
            None => terms(topic, kind),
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
    let lab = lab.as_deref();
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
        if let Some(number) = lab
            && !LAB_NUMBER.captures_iter(&words).any(|m| &m[1] == number)
        {
            continue;
        }
        #[cfg(test)]
        diagnostics::mark(i, diagnostics::Stage::Identifier);
        if !course_codes.is_empty() {
            let title = rank::canonical(&words);
            if !course_codes.iter().all(|code| has(&title, code)) {
                continue;
            }
        }
        if filters.is_empty() {
            #[cfg(test)]
            diagnostics::mark(i, diagnostics::Stage::Ranked);
            matches.push((i, [1.; 5]));
        } else if let Some(doc) =
            rank::Document::new(i, &LAB_NUMBER.replace_all(&words, "lab"), &filters)
        {
            #[cfg(test)]
            diagnostics::mark(i, diagnostics::Stage::Lexical);
            docs.push(doc);
        }
    }
    if filters.is_empty() {
        matches
    } else {
        let ranked = rank::features(&docs, &filters);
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
        let retry = rank::retry(&docs, &filters, &t, lab.is_some() || window.dated());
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
pub(crate) fn availability(text: &str, today: NaiveDate, facts: &[Fact]) -> String {
    use chrono::Timelike;
    let t = normalize(limited(text));
    let Some(day) = time::calendar(&t, Some(today)) else {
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
    let minutes = |s: &str| {
        NaiveTime::parse_from_str(s, "%H:%M")
            .ok()
            .map(|t| t.num_seconds_from_midnight() / 60)
    };
    let clock = |m: u32| format!("{:02}:{:02}", m / 60, m % 60);
    let date = day.to_string();
    let mut busy = Vec::new();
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
    if !lessons {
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
    format!(
        "{} · {note}. Chỉ tính lịch học và thi.{}",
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
