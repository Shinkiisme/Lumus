use super::*;
use regex_lite::Regex;
use std::collections::BTreeSet;

pub(super) fn has_phrase(haystack: &str, phrase: &str) -> bool {
    if phrase.is_empty() || haystack.len() < phrase.len() {
        return false;
    }
    let hb = haystack.as_bytes();
    haystack.match_indices(phrase).any(|(pos, _)| {
        (pos == 0 || hb[pos - 1] == b' ')
            && (pos + phrase.len() == hb.len() || hb[pos + phrase.len()] == b' ')
    })
}

fn char_prefix(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => &s[..idx],
        None => s,
    }
}

fn char_slice(s: &str, start_byte: usize, max_chars: usize) -> &str {
    let rest = s.get(start_byte..).unwrap_or_default();
    char_prefix(rest, max_chars)
}

fn floor_char(s: &str, mut byte_idx: usize) -> usize {
    byte_idx = byte_idx.min(s.len());
    while byte_idx > 0 && !s.is_char_boundary(byte_idx) {
        byte_idx -= 1;
    }
    byte_idx
}

pub(super) fn audience_clauses(title_w: &str, body_w: &str) -> String {
    static MARKER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:doi tuong(?: tham gia| xet| duoc| sinh vien| ap dung)?|dieu kien(?: dang ky| xet| tham gia)?|thanh phan tham|pham vi ap dung|danh cho sinh vien|ap dung cho)\b").unwrap()
    });
    let mut parts = vec![title_w.to_owned()];
    for m in MARKER.find_iter(body_w) {
        parts.push(char_slice(body_w, m.start(), 380).to_owned());
    }
    parts.join(" ")
}

pub(super) fn audience_window(title_w: &str, body_w: &str) -> String {
    static MARKER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:doi tuong|dieu kien|thanh phan tham|pham vi ap dung|danh cho sinh vien|ap dung cho)\b").unwrap()
    });
    let mut parts = vec![title_w.to_owned(), char_prefix(body_w, 600).to_owned()];
    for m in MARKER.find_iter(body_w) {
        if m.start() >= 450 {
            let back = floor_char(body_w, m.start().saturating_sub(40));
            parts.push(char_slice(body_w, back, 460).to_owned());
        }
    }
    parts.join(" ")
}

pub(super) fn preamble(body_w: &str) -> &str {
    static SPLIT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^| )(?:i doi voi|1 )").unwrap());
    let head = char_prefix(body_w, 450);
    if let Some(m) = SPLIT.find(head)
        && m.start() > 40
    {
        return &head[..m.start()];
    }
    head
}

const FACULTY_KHOA_ALIASES: &[(&str, &[&str])] = &[
    (
        "cntt",
        &["khoa cong nghe thong tin", "khoa cntt", "fit hcmus"],
    ),
    ("toan", &["khoa toan tin hoc", "khoa toan tin", "khoa toan"]),
    (
        "vatly",
        &[
            "khoa vat ly vat ly ky thuat",
            "khoa vat ly vlkt",
            "khoa vat ly",
            "bo mon vat ly",
        ],
    ),
    ("dtvt", &["khoa dien tu vien thong", "khoa dtvt", "fetel"]),
    (
        "vatlieu",
        &[
            "khoa khoa hoc va cong nghe vat lieu",
            "khoa hoc va cong nghe vat lieu",
            "khoa hoc cnvl",
            "kh cnvl",
            "khoa vat lieu",
            "khoa kh cnvl",
        ],
    ),
    ("hoa", &["khoa hoa hoc", "khoa hoa"]),
    (
        "sinh",
        &[
            "khoa sinh hoc cong nghe sinh hoc",
            "khoa sinh hoc cnsh",
            "khoa sinh hoc",
            "khoa cnsh",
        ],
    ),
    ("diachat", &["khoa dia chat"]),
    ("moitruong", &["khoa moi truong"]),
    (
        "liennganh",
        &["khoa khoa hoc lien nganh", "khoa hoc lien nganh"],
    ),
];

const FACULTY_LIST_ALIASES: &[(&str, &[&str])] = &[
    ("cntt", &["cong nghe thong tin", "cntt"]),
    ("toan", &["toan tin hoc", "toan tin"]),
    (
        "vatly",
        &["vat ly vat ly ky thuat", "vat ly vlkt", "vat ly"],
    ),
    ("dtvt", &["dien tu vien thong", "dtvt"]),
    (
        "vatlieu",
        &[
            "khoa hoc va cong nghe vat lieu",
            "khoa hoc cnvl",
            "kh cnvl",
            "cong nghe vat lieu",
            "vat lieu",
        ],
    ),
    ("hoa", &["hoa hoc"]),
    (
        "sinh",
        &[
            "sinh hoc cong nghe sinh hoc",
            "sinh hoc cnsh",
            "sinh hoc",
            "cnsh",
        ],
    ),
    ("diachat", &["dia chat"]),
    ("moitruong", &["moi truong"]),
    ("liennganh", &["khoa hoc lien nganh"]),
];

fn has_khoa_alias(text: &str, alias: &str) -> bool {
    if !alias.starts_with("khoa ") {
        return has_phrase(text, alias);
    }
    text.match_indices(alias).any(|(pos, _)| {
        let hb = text.as_bytes();
        let right_ok = pos + alias.len() == hb.len() || hb[pos + alias.len()] == b' ';
        let left_ok = pos == 0 || hb[pos - 1] == b' ';
        if !left_ok || !right_ok {
            return false;
        }
        let prev = text[..pos].trim_end().rsplit(' ').next().unwrap_or("");
        !matches!(prev, "y" | "da" | "nha" | "chuyen" | "phu")
    })
}

fn extract_faculties(text: &str) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    for &(key, aliases) in FACULTY_KHOA_ALIASES {
        if aliases.iter().any(|&a| has_khoa_alias(text, a)) {
            found.insert(key);
        }
    }
    // Enumerated lists following "khoa <name1>, <name2>..." (including two or more faculties).
    for (pos, _) in text.match_indices("khoa") {
        let left_ok = pos == 0 || text.as_bytes()[pos - 1] == b' ';
        let after = pos + "khoa".len();
        let right_ok = text.as_bytes().get(after) == Some(&b' ');
        if !left_ok || !right_ok {
            continue;
        }
        let prev = text[..pos].trim_end().rsplit(' ').next().unwrap_or("");
        if matches!(prev, "y" | "da" | "nha" | "chuyen" | "phu") {
            continue;
        }
        let after_text = text[after..].trim_start();
        if !FACULTY_LIST_ALIASES
            .iter()
            .flat_map(|(_, list)| list.iter())
            .any(|&a| {
                after_text.starts_with(a) && has_phrase(char_prefix(after_text, a.len() + 1), a)
            })
        {
            continue;
        }
        let seg = char_slice(text, pos, 180);
        let hits: BTreeSet<&'static str> = FACULTY_LIST_ALIASES
            .iter()
            .filter_map(|&(key, list)| list.iter().any(|&a| has_phrase(seg, a)).then_some(key))
            .collect();
        if hits.len() >= 2 {
            found.extend(hits);
        }
    }
    found
}

fn excludes_faculty(text: &str, faculty_key: &str) -> bool {
    static EXCLUDE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:khong ap dung (?:cho|voi)|ngoai tru|tru (?:sinh vien |cac )?khoa)\b")
            .unwrap()
    });
    let list_aliases = FACULTY_LIST_ALIASES
        .iter()
        .find(|&&(k, _)| k == faculty_key)
        .map_or(&[][..], |x| x.1);
    let khoa_aliases = FACULTY_KHOA_ALIASES
        .iter()
        .find(|&&(k, _)| k == faculty_key)
        .map_or(&[][..], |x| x.1);
    for m in EXCLUDE.find_iter(text) {
        let seg = char_slice(text, m.end(), 100).trim_start();
        let rest = seg.strip_prefix("sinh vien ").unwrap_or(seg);
        let rest_no_khoa = rest.strip_prefix("khoa ").unwrap_or(rest);
        let head = char_prefix(rest_no_khoa, 32);
        let matches = list_aliases
            .iter()
            .chain(khoa_aliases.iter())
            .any(|&a| has_phrase(head, a))
            || has_phrase(head, faculty_key);
        if matches {
            return true;
        }
    }
    false
}

fn for_program_inner(text: &str, program: crate::Program, file_shorthands: bool) -> Option<bool> {
    let has = |p: &str| has_phrase(text, p);
    let standard = has("dai tra")
        || has("chuong trinh chuan")
        || has("ct chuan")
        || has("cq chuan")
        || has("chuong trinh dai tra")
        || has("he chuan")
        || (file_shorthands && has("dt tn"));
    let project = has("chuong trinh de an")
        || has("ct de an")
        || has("ctda")
        || (file_shorthands && has("de an") && !has("de an tuyen sinh") && !has("de an mon hoc"));
    let has_talent = has("chuong trinh tai nang")
        || has("cu nhan tai nang")
        || has("ct tai nang")
        || has("cntn");
    let clc_combo = has("tcta chat luong cao") || has("chat luong cao tcta");
    let has_clc =
        has("chat luong cao") || has("clc") || has("clcao") || has("ct clcao") || clc_combo;
    let has_english = has("tang cuong tieng anh") || has("tcta") || has("ct tcta") || clc_combo;
    // Contextual Advanced-program patterns only (never bare "tien tien").
    let has_advanced = has("apcs")
        || has("cttt")
        || has("chuong trinh tien tien")
        || has("ct tien tien")
        || has("he tien tien")
        || has("lop tien tien")
        || has("tien tien va tang cuong")
        || has("tien tien va chat luong")
        || has("chat luong cao tien tien")
        || has("tcta tien tien")
        || has("clc tien tien")
        || has("tien tien tcta")
        || has("tien tien clc")
        || has("tai nang tien tien")
        || (file_shorthands && has("khmt tt"));
    let has_viet_phap = has("viet phap") || has("ctvp") || has("chuong trinh viet phap");

    let named = [
        (TALENT, has_talent),
        (CLC, has_clc),
        (ADVANCED, has_advanced),
        (ENGLISH, has_english),
        (VIET_PHAP, has_viet_phap),
    ];
    if !standard && !project && !named.iter().any(|&(_, found)| found) {
        return None;
    }
    Some(
        (standard && matches!(program, STANDARD | TALENT))
            || (project && !matches!(program, STANDARD | TALENT))
            || named.iter().any(|&(p, found)| found && p == program),
    )
}

pub(super) fn for_program(text: &str, program: crate::Program) -> Option<bool> {
    for_program_inner(text, program, false)
}

fn for_program_files(files: &str, program: crate::Program) -> Option<bool> {
    for_program_inner(files, program, true)
}

fn major_aliases(faculty_key: &str, major_name: &str) -> &'static [&'static str] {
    match (faculty_key, major_name) {
        ("cntt", "Công nghệ thông tin") => &[
            "nganh cong nghe thong tin",
            "cong nghe thong tin",
            "nganh cntt",
            "cntt",
            "may tinh va cong nghe thong tin",
        ],
        ("cntt", "Kỹ thuật phần mềm") => &["ky thuat phan mem", "ktpm"],
        ("cntt", "Hệ thống thông tin") => &["he thong thong tin", "httt"],
        ("cntt", "Khoa học máy tính") => &["khoa hoc may tinh", "khmt"],
        ("cntt", "Trí tuệ nhân tạo") => &["tri tue nhan tao", "ttnt", "nganh ai"],
        ("toan", "Toán học") => &[
            "nganh toan hoc",
            "cu nhan toan hoc",
            "chuyen nganh toan hoc",
        ],
        ("toan", "Toán ứng dụng") => &["toan ung dung"],
        ("toan", "Toán tin") => &["toan tin"],
        ("toan", "Khoa học dữ liệu") => &["khoa hoc du lieu", "khdl"],
        ("toan", "Thống kê") => &["nganh thong ke", "chuyen nganh thong ke"],
        ("vatly", "Vật lý học") => &["nganh vat ly hoc", "cu nhan vat ly hoc", "vat ly hoc"],
        ("vatly", "Công nghệ vật lý điện tử và tin học") => {
            &["cong nghe vat ly dien tu va tin hoc", "vat ly dien tu"]
        }
        ("vatly", "Công nghệ bán dẫn") => &["nganh cong nghe ban dan", "cong nghe ban dan"],
        ("vatly", "Kỹ thuật hạt nhân") => &["ky thuat hat nhan", "kthn", "vat ly hat nhan"],
        ("vatly", "Vật lý y khoa") => &["vat ly y khoa", "vlyk"],
        ("vatly", "Hải dương học") => &["hai duong hoc"],
        ("dtvt", "Kỹ thuật điện tử – viễn thông") => {
            &["ky thuat dien tu vien thong", "dien tu vien thong", "dtvt"]
        }
        ("dtvt", "Thiết kế vi mạch") => &["thiet ke vi mach", "nganh vi mach"],
        ("vatlieu", "Khoa học vật liệu") => &["nganh khoa hoc vat lieu", "khoa hoc vat lieu"],
        ("vatlieu", "Công nghệ vật liệu") => &["cong nghe vat lieu"],
        ("hoa", "Hóa học") => &[
            "nganh hoa hoc",
            "chuong trinh hoa hoc",
            "chuyen nganh hoa hoc",
            "nganh hoa",
        ],
        ("hoa", "Công nghệ kỹ thuật hóa học") => {
            &["cong nghe ky thuat hoa hoc", "ckh", "cnkt hoa hoc"]
        }
        ("sinh", "Sinh học") => &[
            "nganh sinh hoc",
            "chuyen nganh sinh hoc",
            "cu nhan sinh hoc",
        ],
        ("sinh", "Công nghệ sinh học") => {
            &["nganh cong nghe sinh hoc", "cong nghe sinh hoc", "cnsh"]
        }
        ("diachat", "Địa chất học") => &["nganh dia chat hoc", "dia chat hoc"],
        ("diachat", "Kinh tế đất đai") => &["kinh te dat dai"],
        ("diachat", "Kỹ thuật địa chất") => &["ky thuat dia chat"],
        ("moitruong", "Khoa học môi trường") => &["khoa hoc moi truong"],
        ("moitruong", "Quản lý tài nguyên và môi trường") => {
            &["quan ly tai nguyen va moi truong"]
        }
        ("moitruong", "Công nghệ kỹ thuật môi trường") => {
            &["cong nghe ky thuat moi truong"]
        }
        ("liennganh", "Công nghệ giáo dục") => &["cong nghe giao duc", "edtech"],
        _ => &[],
    }
}

fn mask_faculty_headers(text: &str, faculty_key: &str) -> String {
    let mut masked = text.to_owned();
    if let Some((_, aliases)) = FACULTY_KHOA_ALIASES
        .iter()
        .find(|&&(k, _)| k == faculty_key)
    {
        let mut sorted = aliases.to_vec();
        sorted.sort_by_key(|a| std::cmp::Reverse(a.len()));
        for alias in sorted {
            if masked.contains(alias) {
                masked = masked.replace(alias, " ");
            }
        }
    }
    masked.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn other_major_in_faculty(
    text: &str,
    faculty: Faculty,
    my_major: &str,
    allow_short_fallback: bool,
) -> bool {
    if has_phrase(text, "tat ca cac nganh")
        || has_phrase(text, "cac nganh")
        || has_phrase(text, "nhom nganh")
        || has_phrase(text, "toan khoa")
        || has_phrase(text, "toan truong")
        || has_phrase(text, "cac bo mon")
    {
        return false;
    }
    let clean_text = mask_faculty_headers(text, faculty.key);
    let mut mentioned = BTreeSet::new();
    for &(name, _) in faculty.majors {
        let hit = major_aliases(faculty.key, name)
            .iter()
            .any(|&a| has_phrase(&clean_text, a));
        if hit {
            mentioned.insert(name);
        }
    }
    if !allow_short_fallback && mentioned.is_empty() {
        return false;
    }
    !mentioned.is_empty() && !mentioned.contains(my_major)
}

fn is_staff_only(h: &str, lead: &str) -> bool {
    const STAFF: [&str; 6] = [
        "vien chuc",
        "vc nld",
        "nguoi lao dong",
        "can bo giang vien",
        "nha giao tre tieu bieu",
        "hoi nghi vien chuc",
    ];
    STAFF.iter().any(|&p| has_phrase(h, p))
        && !has_phrase(h, "sinh vien")
        && !has_phrase(lead, "sinh vien")
}

fn requires_masters_degree(text: &str) -> bool {
    [
        "da hoan thanh bang thac si",
        "da hoan thanh bang thac sy",
        "bang thac si",
        "bang thac sy",
        "trinh do thac si",
        "trinh do thac sy",
        "tot nghiep thac si",
        "tot nghiep thac sy",
        "da tot nghiep dai hoc",
        "tot nghiep trinh do dai hoc",
        "da co bang dai hoc",
        "co bang dai hoc",
        "da co bang cu nhan",
        "co bang cu nhan",
    ]
    .iter()
    .any(|&p| has_phrase(text, p))
}

fn is_postgrad_only(h: &str, aud_clauses: &str, aud_win: &str) -> bool {
    const HARD_TITLE: [&str; 20] = [
        "bao ve luan an",
        "bao ve lats",
        "bao ve de tai tot nghiep thac si",
        "bao ve de tai tot nghiep thac sy",
        "bao ve luan van",
        "xet tuyen nghien cuu sinh",
        "xet tuyen trinh do thac si",
        "xet tuyen trinh do tien si",
        "tuyen sinh sau dai hoc",
        "tuyen sinh trinh do thac si",
        "tuyen thang trinh do thac si",
        "tuyen sinh thac si",
        "dh ths",
        "lien thong thac si",
        "lien thong dai hoc thac si",
        "sinh hoat cho hoc vien",
        "sinh hoat dau khoa hoc vien",
        "bo tuc kien thuc",
        "dao tao trinh do thac si",
        "dao tao trinh do tien si",
    ];
    if HARD_TITLE.iter().any(|&p| has_phrase(h, p)) {
        return true;
    }

    const TITLE_MARKERS: [&str; 11] = [
        "sau dai hoc",
        "cao hoc",
        "thac si",
        "thac sy",
        "tien si",
        "nghien cuu sinh",
        "ncs",
        "hoc vien",
        "phd",
        "master",
        "masters",
    ];
    if TITLE_MARKERS.iter().any(|&p| has_phrase(h, p)) {
        let allow_undergrad = has_phrase(h, "sinh vien")
            || has_phrase(h, "bac dai hoc")
            || has_phrase(h, "cu nhan")
            || (has_phrase(aud_win, "sinh vien") && !requires_masters_degree(aud_win));
        if !allow_undergrad {
            return true;
        }
    }

    const BODY_MARKERS: [&str; 7] = [
        "trinh do thac si",
        "trinh do thac sy",
        "trinh do tien si",
        "da hoan thanh bang thac si",
        "hoc vien cao hoc",
        "nghien cuu sinh",
        "lien thong dai hoc thac si",
    ];
    BODY_MARKERS.iter().any(|&p| has_phrase(aud_clauses, p))
        && !has_phrase(h, "sinh vien")
        && !has_phrase(aud_clauses, "sinh vien")
        && !has_phrase(aud_clauses, "bac dai hoc")
        && !has_phrase(aud_clauses, "cu nhan")
}

fn is_unsupported_mode(h: &str, aud_clauses: &str, aud_win: &str) -> bool {
    const MODES: [&str; 15] = [
        "dao tao tu xa",
        "he tu xa",
        "tu xa qua mang",
        "dttx",
        "e learning",
        "vua lam vua hoc",
        "vlvh",
        "van bang 2",
        "van bang hai",
        "vb2",
        "hoan chinh dai hoc",
        "hoan chinh kien thuc",
        "trinh do cao dang",
        "he cao dang",
        "lien thong cao dang",
    ];
    let hit = MODES
        .iter()
        .any(|&p| has_phrase(h, p) || has_phrase(aud_clauses, p));
    hit && !has_phrase(h, "chinh quy") && !has_phrase(aud_win, "chinh quy")
}

#[derive(Default)]
struct CohortSpec {
    has_any: bool,
    allowed: BTreeSet<i32>,
}

fn parse_cohort_years(text: &str, allow_short_k: bool) -> CohortSpec {
    static RX_LONG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?P<pre>ke tu |tu )?khoa (?:tuyen |nam )?(?P<y1>20\d\d)(?P<tail>(?:\s*(?:va|den|toi|khoa|tuyen|nam)?\s*20\d\d)*)\s*(?P<dir>tro ve truoc|ve truoc|tro di|ve sau|tro len)?\b").unwrap()
    });
    static RX_SHORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?P<pre>ke tu |tu )?(?:khoa (?:tuyen |nam )?|k ?)(?P<y1>20\d\d|2[0-9])(?P<tail>(?:\s*(?:va|den|toi|khoa|tuyen|nam|k)?\s*(?:20\d\d|2[0-9]))*)\s*(?P<dir>tro ve truoc|ve truoc|tro di|ve sau|tro len)?\b").unwrap()
    });
    static YR_NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(20\d\d|2[0-9])\b").unwrap());

    let rx = if allow_short_k { &*RX_SHORT } else { &*RX_LONG };
    let mut spec = CohortSpec::default();
    for cap in rx.captures_iter(text) {
        let pre = cap.name("pre").map_or("", |m| m.as_str()).trim();
        let dir = cap.name("dir").map_or("", |m| m.as_str()).trim();
        let y1_str = cap.name("y1").map_or("", |m| m.as_str());
        let tail = cap.name("tail").map_or("", |m| m.as_str());
        let combined = format!("{y1_str} {tail}");
        let mut raw_years: Vec<i32> = YR_NUM
            .captures_iter(&combined)
            .filter_map(|c| c[1].parse::<i32>().ok())
            .map(|y| if y >= 100 { y } else { 2000 + y })
            .filter(|y| (2018..=2029).contains(y))
            .collect();
        if raw_years.is_empty() {
            continue;
        }
        spec.has_any = true;
        if dir.contains("truoc") {
            let max_y = *raw_years.iter().max().unwrap();
            spec.allowed.extend(2018..=max_y);
        } else if !dir.is_empty() || matches!(pre, "ke tu" | "tu") {
            let min_y = *raw_years.iter().min().unwrap();
            spec.allowed.extend(min_y..=2029);
        } else {
            // Check explicit range: "y1 den/toi y2" or directly adjacent "y1 y2" (e.g. "2023-2025").
            let has_range_word = has_phrase(tail, "den") || has_phrase(tail, "toi");
            let has_sep_word =
                has_phrase(tail, "va") || has_phrase(tail, "khoa") || has_phrase(tail, "k");
            if raw_years.len() == 2 && (has_range_word || !has_sep_word) {
                raw_years.sort_unstable();
                let (lo, hi) = (raw_years[0], raw_years[1]);
                if hi > lo && hi - lo <= 6 {
                    spec.allowed.extend(lo..=hi);
                    continue;
                }
            }
            spec.allowed.extend(raw_years);
        }
    }
    spec
}

fn cohort_for_doc(h: &str, files: &str, body: &str) -> CohortSpec {
    let with_files = if files.is_empty() {
        h.to_owned()
    } else {
        format!("{h} {}", cohorts(files))
    };
    let head_spec = parse_cohort_years(&with_files, true);
    if head_spec.has_any {
        return head_spec;
    }
    let pre = preamble(body);
    let pre_spec = parse_cohort_years(pre, false);
    if pre_spec.has_any {
        return pre_spec;
    }
    CohortSpec::default()
}

fn academic_period_starts(h: &str) -> Vec<i32> {
    static FULL_YR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(20\d\d)\s+(20\d\d)\b").unwrap());
    static HK_SHORT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bhk[123]\s*(2[0-9])\s*(2[0-9])\b").unwrap());
    let mut starts = Vec::new();
    for cap in FULL_YR.captures_iter(h) {
        if let (Ok(y1), Ok(y2)) = (cap[1].parse::<i32>(), cap[2].parse::<i32>())
            && y2 == y1 + 1
        {
            starts.push(y1);
        }
    }
    for cap in HK_SHORT.captures_iter(h) {
        if let (Ok(y1), Ok(y2)) = (cap[1].parse::<i32>(), cap[2].parse::<i32>())
            && y2 == y1 + 1
        {
            starts.push(2000 + y1);
        }
    }
    starts
}

fn acad_start_year(year: i32, month: u32) -> i32 {
    if month >= 8 { year } else { year - 1 }
}

/// Computes the student's study year during the announcement's target window
/// when relative-year eligibility references a future period ("trong thoi gian").
fn study_year_for_post(intake: i32, post_date: NaiveDate, aud_win: &str, rel: &str) -> i32 {
    static TERM_MONTH_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bthang\s+(0?[1-9]|1[0-2])\s+(20\d\d)\b").unwrap());
    let mut acad_start = acad_start_year(post_date.year(), post_date.month());
    if has_phrase(rel, "trong thoi gian") {
        let horizon = post_date
            .checked_add_days(chrono::Days::new(400))
            .unwrap_or(NaiveDate::MAX);
        for cap in TERM_MONTH_RE.captures_iter(aud_win) {
            let Ok(month) = cap[1].parse::<u32>() else {
                continue;
            };
            let Ok(year) = cap[2].parse::<i32>() else {
                continue;
            };
            let Some(term_date) = NaiveDate::from_ymd_opt(year, month, 1) else {
                continue;
            };
            if term_date > post_date && term_date <= horizon {
                acad_start = acad_start.max(acad_start_year(year, month));
            }
        }
    }
    acad_start - intake + 1
}

pub(super) fn hidden(post: &Post, studies: &Studies, year: Option<i32>) -> Option<&'static str> {
    let h = &post.words;
    let body = &post.body;
    let lead = char_prefix(body, 300);
    let aud_clauses = audience_clauses(h, body);
    let aud_win = audience_window(h, body);

    if is_staff_only(h, lead) {
        return Some("Viên chức & giảng viên");
    }

    if is_postgrad_only(h, &aud_clauses, &aud_win) {
        return Some("Sau đại học");
    }

    if is_unsupported_mode(h, &aud_clauses, &aud_win) {
        return Some("Hệ đào tạo khác");
    }

    if post.origin == "ctda" {
        if studies.faculty.is_some_and(|f| f.key != "cntt") {
            return Some("Khoa khác");
        }
        if matches!(studies.program, Some(STANDARD | TALENT))
            && !has_phrase(&aud_win, "chuong trinh chuan")
        {
            return Some("Chương trình khác");
        }
    }

    if let Some(faculty) = studies.faculty {
        if excludes_faculty(h, faculty.key) || excludes_faculty(body, faculty.key) {
            return Some("Khoa khác");
        }
        let scope = if matches!(post.origin.as_str(), "hcmus" | "ctsv" | "ktdbcl") {
            aud_clauses.as_str()
        } else {
            h.as_str()
        };
        if !has_phrase(scope, "cac khoa")
            && !has_phrase(scope, "toan truong")
            && !has_phrase(scope, "tat ca sinh vien")
        {
            let named_faculties = extract_faculties(scope);
            if !named_faculties.is_empty() && !named_faculties.contains(faculty.key) {
                return Some("Khoa khác");
            }
        }
    }

    if let Some(program) = studies.program {
        let cq_fit =
            post.origin == "cntt" && h.starts_with("cq ") && matches!(program, STANDARD | TALENT);
        let title_res = if has_phrase(h, "cac chuong trinh") {
            None
        } else {
            for_program(h, program)
                .or_else(|| (post.origin == "cntt" && h.starts_with("cq ")).then_some(cq_fit))
        };
        let named = title_res
            .or_else(|| for_program_files(&post.files, program))
            .or_else(|| {
                (!has_phrase(&aud_clauses, "cac chuong trinh")
                    && !has_phrase(lead, "tat ca sinh vien trinh do dai hoc he chinh quy"))
                .then(|| for_program(&aud_clauses, program))
                .flatten()
            });
        if named == Some(false) {
            return Some("Chương trình khác");
        }
    }

    if let (Some(faculty), Some((my_major, _))) = (studies.faculty, studies.major)
        && !matches!(post.topic, "Sự kiện" | "Thực tập & việc làm")
    {
        if other_major_in_faculty(h, faculty, my_major, false) {
            return Some("Khác ngành");
        }
        if (post.origin == faculty.key || (faculty.key == "cntt" && post.origin == "ctda"))
            && other_major_in_faculty(&aud_clauses, faculty, my_major, true)
        {
            return Some("Khác ngành");
        }
    }

    if let Some(year) = year {
        let cspec = cohort_for_doc(h, &post.files, body);
        if cspec.has_any {
            if !cspec.allowed.contains(&year)
                && !has_phrase(h, "cac khoa")
                && !has_phrase(h, "den khoa")
                && !has_phrase(h, &year.to_string())
            {
                return Some("Khóa khác");
            }
        } else {
            let periods = academic_period_starts(h);
            if let Some(&max_period) = periods.iter().max()
                && year > max_period
                && !has_phrase(h, "tan sinh vien")
                && !has_phrase(h, "tuyen sinh")
            {
                return Some("Khóa khác");
            }
        }

        // Freshman news is for the first year only, which ends the August after the intake.
        if has_phrase(h, "tan sinh vien")
            && NaiveDate::from_ymd_opt(year + 1, 8, 1).is_some_and(|d| post.date >= d)
        {
            return Some("Tân sinh viên");
        }

        if post.topic != TOPICS[5] {
            let rel = aud_clauses.as_str();
            let sy = study_year_for_post(year, post.date, &aud_win, rel);
            if (has_phrase(rel, "tu nam 2 tro len")
                || has_phrase(rel, "tu nam thu 2 tro len")
                || has_phrase(rel, "sinh vien nam 2 tro len")
                || has_phrase(rel, "sinh vien nam thu 2 tro len"))
                && !has_phrase(rel, "nam 1")
                && !has_phrase(rel, "nam thu 1")
                && !has_phrase(rel, "tan sinh vien")
                && sy < 2
            {
                return Some("Khóa khác");
            }
            if (has_phrase(rel, "nam thu 2 hoac nam thu 3")
                || has_phrase(rel, "nam 2 hoac nam 3")
                || has_phrase(rel, "sinh vien nam 2 nam 3")
                || has_phrase(rel, "nam 2 va nam 3"))
                && !has_phrase(rel, "nam 1")
                && !has_phrase(rel, "nam thu 1")
                && !(2..=3).contains(&sy)
            {
                return Some("Khóa khác");
            }
            if (has_phrase(rel, "nam cuoi hoac nam ap cuoi")
                || has_phrase(rel, "nam 3 nam 4")
                || has_phrase(rel, "nam 3 va nam 4")
                || has_phrase(rel, "tu nam 3 tro len")
                || has_phrase(rel, "tu nam thu 3 tro len"))
                && !has_phrase(rel, "nam 1")
                && !has_phrase(rel, "nam thu 1")
                && !has_phrase(rel, "nam 2")
                && !has_phrase(rel, "nam thu 2")
                && sy < 3
            {
                return Some("Khóa khác");
            }
            if (has_phrase(rel, "sinh vien nam cuoi") || has_phrase(rel, "nam thu 4"))
                && !has_phrase(rel, "nam 1")
                && !has_phrase(rel, "nam 2")
                && !has_phrase(rel, "nam 3")
                && !has_phrase(rel, "nam thu 1")
                && !has_phrase(rel, "nam thu 2")
                && !has_phrase(rel, "nam thu 3")
                && !has_phrase(rel, "nam ap cuoi")
                && sy < 4
            {
                return Some("Chưa tới năm cuối");
            }
        }

        if post.topic == TOPICS[2]
            && !has_phrase(h, "quy dinh")
            && !has_phrase(h, "quy che")
            && !has_phrase(h, "chuan trinh do")
            && !has_phrase(h, "chuan dau ra")
            && too_early(Some(year), post.date)
        {
            return Some("Chưa tới năm cuối");
        }
    }

    None
}
