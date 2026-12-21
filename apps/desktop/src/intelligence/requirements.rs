use super::*;

const CODE: &[&str] = &[
    "rs", "kt", "js", "ts", "py", "c", "cpp", "h", "hpp", "java", "go", "cs", "ipynb", "sql",
    "php", "html",
];
const MOVIE: &[&str] = &["mp4", "mov", "avi", "mkv", "webm"];
const TYPES: &[&str] = &[
    "pdf", "zip", "rar", "7z", "docx", "pptx", "xlsx", "csv", "txt", "mp4", "py", "cpp", "ipynb",
    "sql",
];
fn has_doc_file(t: &str) -> bool {
    any(t, &["file doc", "tep doc", "dinh dang doc", "duoi doc"])
}
const INFOS: &[&str] = &[
    "dat ten",
    "ten file",
    "ten tep",
    "mssv_",
    "nhomxx",
    "moi nhom",
    "dai dien",
    "mot thanh vien",
    "1 thanh vien",
    "dinh dang",
    "bao cao gom",
    "file nen",
    "tep nen",
];
const BAN_TRIGGERS: &[&str] = &[
    "khong nop",
    "khong duoc",
    "cam",
    "khong gui",
    "khong chua",
    "loai bo",
    "khong kem",
    "khong dua",
    "khong nen",
    REJECT,
];
const REJECT: &str = "khong chap nhan";

fn ban_start(text: &str) -> Option<usize> {
    BAN_TRIGGERS
        .iter()
        .filter_map(|phrase| {
            let i = find_phrase(text, phrase)?;
            // A missing attachment or late submission does not ban the file format.
            if *phrase == REJECT
                && any(
                    &text[i..],
                    &["thieu", "khong co", "nop muon", "nop tre", "qua han"],
                )
            {
                return None;
            }
            Some(i)
        })
        .min()
}

pub(super) fn is_banned(t: &str) -> bool {
    ban_start(t).is_some()
}

fn dot_exts(text: &str) -> Vec<&str> {
    static DOT_EXT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^|[^a-z0-9])\.([a-z][a-z0-9]{0,7})\b").unwrap());
    let mut out = Vec::new();
    for cap in DOT_EXT.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            let e = m.as_str();
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    out
}

fn find_phrase(text: &str, phrase: &str) -> Option<usize> {
    text.match_indices(phrase).find_map(|(i, _)| {
        let left_ok = !text[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        let right_ok = !text[i + phrase.len()..]
            .chars()
            .next()
            .is_some_and(char::is_alphanumeric);
        (left_ok && right_ok).then_some(i)
    })
}

fn has_checkable_target(s: &str) -> bool {
    !dot_exts(s).is_empty()
        || any(s, TYPES)
        || has_doc_file(s)
        || has(s, "node_modules")
        || any(s, &["ma nguon", "source code", "video"])
}

fn ban_scope(tail: &str) -> &str {
    const DELIMS: &[&str] = &[
        "chi nhan",
        "chi nop",
        "thay bang",
        "kem theo",
        "cung voi",
        "khi nop",
        "khi gui",
        "truoc khi",
        "vao",
        "trong",
        "len",
        "cho",
    ];
    let cut = DELIMS
        .iter()
        .filter_map(|d| find_phrase(tail, d))
        .filter(|&pos| pos > 0 && has_checkable_target(&tail[..pos]))
        .min();
    cut.map_or(tail, |pos| &tail[..pos])
}

pub(super) fn is_requirement(t: &str) -> bool {
    if any(
        t,
        &[
            "khong co yeu cau",
            "khong yeu cau",
            "khong phai",
            "khong mo duoc",
            "sai dinh dang",
            "loi dinh dang",
            "loi thoi",
            "vi du sai",
            "bai giang ve",
            "da giai thich",
            "loi dich",
            "chi dung de",
            "thuong dung",
            "vua duoc sua",
            "de khong bi",
        ],
    ) {
        return false;
    }
    any(t, TYPES)
        || !dot_exts(t).is_empty()
        || has_doc_file(t)
        || any(t, INFOS)
        || t.contains("mssv_")
        || any(
            t,
            &[
                "ma nguon",
                "source code",
                "video",
                "node_modules",
                "file bao cao",
                "tep bao cao",
                "bao cao va",
                "kem bao cao",
                "goi nen",
                "goi nop",
                "tep dau ra",
                "tep nhat ky",
            ],
        )
}

fn status(text: &str, files: &[String]) -> &'static str {
    let ban = ban_start(text);
    if ban.is_none()
        && any(
            text,
            &[
                "khong can",
                "neu co",
                "tuy chon",
                "khong bat buoc",
                "neu can thiet",
                "co the dinh kem",
                "co the kem",
                "co the nop kem",
                "co the gui kem",
                "co the bo sung",
            ],
        )
    {
        return "Tùy chọn";
    }
    if files.is_empty() {
        return "Chưa kiểm tra";
    }
    let ext = |ext: &str| {
        files
            .iter()
            .any(|path| path.rsplit_once('.').is_some_and(|(_, e)| e == ext))
    };
    let scope = ban.map_or(text, |i| ban_scope(&text[i..]));
    let mut checked_exts: Vec<&str> = TYPES.iter().copied().filter(|ty| has(scope, ty)).collect();
    for ty in dot_exts(scope) {
        if !checked_exts.contains(&ty) {
            checked_exts.push(ty);
        }
    }
    let mut checks = Vec::new();
    for ty in checked_exts {
        checks.push(ext(ty))
    }
    if has_doc_file(scope) {
        checks.push(ext("doc"))
    }
    if has(scope, "node_modules") {
        checks.push(
            files
                .iter()
                .any(|path| path.split(['/', '\\']).any(|p| p == "node_modules")),
        )
    }
    if any(scope, &["ma nguon", "source code"]) {
        checks.push(CODE.iter().any(|ty| ext(ty)))
    }
    if has(scope, "video") {
        checks.push(MOVIE.iter().any(|ty| ext(ty)))
    }
    if ban.is_some() {
        return if checks.contains(&true) {
            "Kiểm tra lại mục cấm"
        } else {
            "Mục cấm, cần đối chiếu"
        };
    }
    if text.contains("mssv_")
        || text.contains("nhomxx")
        || any(text, &["dat ten", "ten file", "ten tep", "vi du"])
    {
        return "Đối chiếu tên tệp";
    }
    if checks.is_empty() || any(text, &["khong", "chi can", "dai dien", "moi nhom"]) {
        return "Cần đối chiếu";
    }
    if checks.iter().all(|&v| v)
        || (has(text, "hoac") && checks.len() == 2 && checks.contains(&true))
    {
        "Đã thấy định dạng liên quan"
    } else if files
        .iter()
        .any(|s| s.ends_with(".zip") || s.ends_with(".rar") || s.ends_with(".7z"))
    {
        "Chưa kiểm tra đủ"
    } else {
        "Chưa thấy đủ định dạng"
    }
}

pub(crate) fn checklist(text: &str, names: &[String]) -> Vec<String> {
    let files: Vec<_> = names.iter().map(|name| normalize(name)).collect();
    let mut rows = Vec::new();
    for sentence in sentences(text).take(256) {
        let t = normalize(sentence);
        let explicit = is_requirement(&t);
        if !fuse(&t, None, None).1 {
            continue;
        }
        let quote: String = sentence.chars().take(240).collect();
        let state = if quote != sentence {
            "Chưa kiểm tra"
        } else if explicit || is_banned(&t) {
            status(&t, &files)
        } else {
            "Cần đối chiếu"
        };
        let row = format!("{state}: {quote}");
        if !rows.contains(&row) {
            rows.push(row)
        }
        if rows.len() >= 16 {
            break;
        }
    }
    if limited(text) != text || rows.len() >= 16 || sentences(text).nth(256).is_some() {
        rows.push("Chỉ đọc một phần. Hãy đối chiếu yêu cầu gốc.".to_owned());
    }
    rows
}

#[cfg(test)]
#[test]
fn rejected_formats_do_not_include_allowed_alternatives() {
    let text = "Không chấp nhận file .docx, chỉ nhận PDF.";
    for (name, expected) in [
        ("bai.DOCX", "Kiểm tra lại mục cấm:"),
        ("bai.pdf", "Mục cấm, cần đối chiếu:"),
    ] {
        let rows = checklist(text, &[name.into()]);
        assert!(rows.iter().any(|r| r.starts_with(expected)), "{rows:?}");
    }
    assert!(!is_banned("khong chap nhan bai thieu pdf"));
    assert!(!is_banned("khong chap nhan bai nop muon"));
}
