// What a list of school posts and one open post show, shared by both apps: a shorter title, the
// deadline, the sections of a long post and which posts were opened already.
use super::*;
use regex_lite::Regex;

pub(crate) const WEEK: i64 = 7;
/// Posts due within this many days stay on top of the list, this many at most.
pub(crate) const SOON_DAYS: i64 = 14;
#[cfg(not(lumus_mobile))]
pub(crate) const PINNED: usize = 3;
const READ_LIMIT: usize = 300;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Due {
    pub day: NaiveDate,
    pub time: String,
    pub expired: bool,
    pub quote: String,
}

// Words that stay in capitals when a title written all in capitals is lowered.
const NAMES: [&str; 14] = [
    "AI",
    "BHYT",
    "ĐHQG-HCM",
    "ĐHQG",
    "TP.HCM",
    "TPHCM",
    "KHTN",
    "ĐH",
    "APCS",
    "CNTT",
    "HBKK",
    "HCMUS",
    "IELTS",
    "TOEIC",
];

/// The title without what every title says: who it is from, "Thông báo về việc", the decree.
pub(crate) fn headline(title: &str) -> String {
    static STEPS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"^(?:\[[^\]]*\]\s*)+", ""),
            (
                r"(?i)^thông báo:?\s+(?:(?:về việc|v/v|vv|về)\s+)?(?:việc\s+)?",
                "",
            ),
            (r"(?i)^triển khai thực hiện quyết định số \S+ về ", ""),
            (
                r"(?i)\s*[,–-]?\s*theo (?:nghị định|quyết định|công văn)\b.*$",
                "",
            ),
            (r"(?i)\s*đối với (?:học sinh, )?sinh viên.*$", ""),
            (
                r"(?i)\s*,?\s*(?:học kỳ \d )?năm học \d{4}\s*[-–]\s*\d{4}",
                "",
            ),
            (
                r"(?i)^sinh viên trường đại học khoa học tự nhiên, đhqg-hcm",
                "Sinh viên trường",
            ),
            (r"\s+([,)])", "$1"),
            (r"\(\s+", "("),
        ]
        .map(|(re, to)| (Regex::new(re).unwrap(), to))
        .into()
    });
    let whole = title.replace('\u{200b}', "");
    let whole = whole.trim();
    let mut out = whole.to_owned();
    for (i, (re, to)) in STEPS.iter().enumerate() {
        let less = re.replace_all(&out, *to);
        // A cut that leaves almost nothing took the subject away with it.
        if less.split_whitespace().count() > 2 {
            out = less.into_owned();
        }
        // Lowered once the label in front is gone, so the rest reads the same in any case.
        if i == 0 && shouted(&out) {
            out = out
                .split_whitespace()
                .map(|w| {
                    let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
                    let name = NAMES.contains(&bare) || bare.chars().any(|c| c.is_ascii_digit());
                    if name { w.to_owned() } else { w.to_lowercase() }
                })
                .collect::<Vec<_>>()
                .join(" ");
            for place in ["thành phố ", "tỉnh "] {
                if let Some((before, after)) = out.split_once(place) {
                    let name = after.splitn(3, ' ').enumerate();
                    let name = name.map(|(i, w)| if i < 2 { capital(w) } else { w.to_owned() });
                    out = format!("{before}{place}{}", name.collect::<Vec<_>>().join(" "));
                }
            }
        }
    }
    let out = out.trim_matches([' ', ',', '-', '–', ':']);
    capital(out.trim_end_matches([' ', '(']))
}
pub(crate) fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}
fn shouted(title: &str) -> bool {
    let words = title.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|w| w.chars().count() > 1).collect();
    let loud = words
        .iter()
        .filter(|w| w.to_lowercase() != **w && w.to_uppercase() == **w);
    loud.count() * 10 > words.len() * 7
}

/// The heading a post stands under in the list.
pub(crate) fn period(day: NaiveDate, today: NaiveDate) -> &'static str {
    let monday = today - chrono::Days::new(today.weekday().num_days_from_monday().into());
    match (today - day).num_days() {
        ..=0 => "Hôm nay",
        1 => "Hôm qua",
        _ if day >= monday => "Tuần này",
        _ if day >= monday - chrono::Days::new(7) => "Tuần trước",
        _ => "Trước đó",
    }
}

fn read_path() -> std::path::PathBuf {
    platform::data_dir().join("news-read.json")
}
/// The posts opened so far, newest last.
pub(crate) fn opened() -> Vec<String> {
    fs::read(read_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
/// Notes that a post was opened. True when that is new.
pub(crate) fn open(read: &mut Vec<String>, link: &str) -> bool {
    if read.iter().any(|l| l == link) {
        return false;
    }
    read.push(link.to_owned());
    let old = read.len().saturating_sub(READ_LIMIT);
    read.drain(..old);
    true
}
// Losing this only shows a post as new once more, so a failure is not worth a message.
pub(crate) fn save_opened(read: &[String]) {
    let _ = fs::create_dir_all(platform::data_dir());
    let _ = reminders::save(&read_path(), &serde_json::to_vec(read).unwrap_or_default());
}

fn dates() -> &'static Regex {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?:ngày )?\b(\d{1,2})(?:\s*[/.-]\s*| tháng )(\d{1,2})(?:\s*[/.-]\s*| năm )(20\d\d)\b",
        )
        .unwrap()
    });
    &RE
}

/// "1. Đối tượng: …" or "II. Hồ sơ": its name and what follows the colon.
fn section(line: &str) -> Option<(&str, &str)> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\d{1,2}|[IVX]{1,4})\s?[.)]\s*[^\s\d:.,][^:]{2,68}?\s*(?::\s*|$)").unwrap()
    });
    let m = RE.find(line)?;
    let name = m.as_str().trim_end_matches([':', ' ']);
    (!name.ends_with(['.', ';', ','])).then(|| (name, line[m.end()..].trim()))
}

impl Post {
    /// The next deadline the post names, or the last one when all have passed.
    pub(crate) fn due(&self, now: NaiveDateTime) -> Option<Due> {
        let mut found: Vec<_> = personal::deadlines(&self.title, &self.text(), now)
            .into_iter()
            .filter_map(|h| {
                Some(Due {
                    day: NaiveDate::parse_from_str(&h.date, "%d/%m/%Y").ok()?,
                    time: h.time,
                    expired: h.expired,
                    quote: h.quote,
                })
            })
            .collect();
        found.sort_by_key(|d| d.day);
        let next = found.iter().position(|d| !d.expired);
        next.map(|i| found.swap_remove(i)).or_else(|| found.pop())
    }

    /// Whether to show it as new: recent, and never opened.
    pub(crate) fn unread(&self, read: &[String], today: NaiveDate) -> bool {
        (today - self.date).num_days() <= WEEK && !read.contains(&self.link)
    }

    /// Whether most students it is for must act on it. Events, jobs, scholarships and loans are a
    /// choice: they stand on top only for a student who saved them or asked for that topic.
    pub(crate) fn duty(&self) -> bool {
        match TOPICS.iter().position(|t| *t == self.topic) {
            Some(0 | 2 | 3) => true,
            Some(1) => words(&self.title).contains("hoc phi"),
            _ => false,
        }
    }

    /// Who the post says it is for.
    pub(crate) fn audience(&self) -> Option<String> {
        static RE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?:[Đđ]ối [Tt]ượng|ĐỐI TƯỢNG)[^:\n]{0,40}:[ \t]*([^\n]{8,})").unwrap()
        });
        let found = RE.captures(&self.source)?.get(1)?.as_str();
        let end = found
            .match_indices([';', '.'])
            .find(|(i, c)| *c == ";" || found[i + 1..].starts_with(' ') && *i > 20)
            .map_or(found.len(), |(i, _)| i);
        let text = found[..end].trim_end_matches(['.', ' ', ',']);
        // A list follows, which the post itself shows better.
        if text.ends_with(':') || text.contains(sources::CELL) || text.chars().count() > 180 {
            return None;
        }
        Some(capital(text))
    }

    /// Where in the drawn article the deadline stands: the block and the words in it.
    pub(crate) fn cited<'a>(blocks: &[Block<'a>], due: &Due) -> Option<(usize, &'a str)> {
        blocks.iter().enumerate().find_map(|(i, block)| {
            let Block::Line { text, .. } = block else {
                return None;
            };
            let text: &'a str = text;
            dates().captures_iter(text).find_map(|c| {
                let m = c.get(0)?;
                let day = NaiveDate::from_ymd_opt(
                    c[3].parse().ok()?,
                    c[2].parse().ok()?,
                    c[1].parse().ok()?,
                )?;
                // The same date may stand elsewhere too, so the word before it must match.
                let before = text[..m.start()].split_whitespace().next_back();
                let here = before.map_or(m.as_str().into(), |w| format!("{w} {}", m.as_str()));
                (day == due.day && (due.quote.contains(&here) || due.quote.starts_with(m.as_str())))
                    .then_some((i, m.as_str()))
            })
        })
    }
}

/// Turns the numbered lines that name a part of the article into headings. A run of short numbered
/// lines is a list, and one alone divides nothing.
pub(super) fn headings<'a>(blocks: Vec<Block<'a>>) -> Vec<Block<'a>> {
    let named = |b: &Block<'a>| match b {
        Block::Line {
            text, item: false, ..
        } => section(text),
        _ => None,
    };
    let heads: Vec<_> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            named(b).filter(|(_, rest)| {
                !rest.is_empty() || blocks.get(i + 1).is_some_and(|next| named(next).is_none())
            })
        })
        .collect();
    // Under Roman numerals the plain numbers are only steps.
    let roman = |name: &str| name.starts_with(['I', 'V', 'X']);
    let big = heads.iter().flatten().filter(|h| roman(h.0)).count() > 1;
    let keep = |h: &(&str, &str)| !big || roman(h.0);
    if heads.iter().flatten().filter(|h| keep(h)).count() < 2 {
        return blocks;
    }
    let mut out = Vec::with_capacity(blocks.len() + heads.len());
    for (block, head) in blocks.into_iter().zip(heads) {
        match head.filter(keep) {
            Some((text, rest)) => {
                let line = |text, head| Block::Line {
                    text,
                    item: false,
                    head,
                };
                out.push(line(text, true));
                if !rest.is_empty() {
                    out.push(line(rest, false));
                }
            }
            None => out.push(block),
        }
    }
    out
}

/// A line the article itself starts with a dash or a dot, without that mark.
pub(super) fn bullet(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix(['-', '–', '•', '+', '*', '·'])?
        .trim_start();
    rest.starts_with(|c: char| c.is_alphabetic() || c == '“' || c == '(')
        .then_some(rest)
}

/// One small drawn thing per topic, 48 by 48 with room around it, and where its eyes go: awake it
/// leans and looks. A light sits on its corner while the post is `new`.
#[cfg(not(lumus_mobile))]
pub(super) fn object(topic: &str, awake: bool, new: bool) -> String {
    let (body, [left, right, y]) = match TOPICS.iter().position(|t| *t == topic) {
        Some(0) => (
            r##"<path d="M24 13C18 8 10 8 5 10v28c5-2 13-2 19 3 6-5 14-5 19-3V10c-5-2-13-2-19 3Z" fill="#3fa77b"/><path d="M24 15c-5-4-11-4.600-16-3.300v22.500c5-1.200 11-.7 16 3.300 5-4 11-4.500 16-3.300V11.700C35 10.400 29 11 24 15Z" fill="#d6f3e5"/><path d="M24 15v22.500" stroke="#3fa77b" stroke-width="2"/>"##,
            [15.5, 32.5, 24.0],
        ),
        Some(1) => (
            r##"<path d="M13 36v6h6v-4M30 38v4h6v-7" fill="#d9698c"/><path d="M10 15l2-8 8 4Z" fill="#d9698c"/><ellipse cx="24" cy="25" rx="18" ry="14" fill="#f5a3bb"/><path d="M41 21q6-1 4-6" fill="none" stroke="#d9698c" stroke-width="2.400" stroke-linecap="round"/><path d="M21 13.500h9" stroke="#a83f62" stroke-width="2.800" stroke-linecap="round"/><ellipse cx="14" cy="28" rx="6" ry="4.800" fill="#d9698c"/><circle cx="12" cy="28" r="1.100" fill="#7c2442"/><circle cx="16" cy="28" r="1.100" fill="#7c2442"/>"##,
            [11.5, 22.5, 20.0],
        ),
        Some(2) => (
            r##"<path d="M11 22v12c0 4 6 7 13 7s13-3 13-7V22Z" fill="#8a74e0"/><path d="M24 7 2 18l22 11 22-11Z" fill="#5c45bd"/><path d="M42 20v12" stroke="#f0b93a" stroke-width="2.400" stroke-linecap="round"/><circle cx="42" cy="34" r="3" fill="#f0b93a"/>"##,
            [19.0, 29.0, 33.0],
        ),
        Some(3) => (
            r##"<rect x="8" y="8" width="32" height="36" rx="7" fill="#2f9aa8"/><rect x="12.500" y="13" width="23" height="26.500" rx="3.500" fill="#dcf4f6"/><rect x="16" y="4" width="16" height="9" rx="4" fill="#1b6f7b"/><path d="M19 33h10" stroke="#2f9aa8" stroke-width="2.600" stroke-linecap="round"/>"##,
            [19.0, 29.0, 23.0],
        ),
        Some(4) => (
            r##"<g transform="rotate(-9 24 24)"><path d="M4 15a4 4 0 0 1 4-4h32a4 4 0 0 1 4 4v5a4.500 4.500 0 0 0 0 9v5a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4v-5a4.500 4.500 0 0 0 0-9Z" fill="#f08a5d"/><path d="M32 14v21" stroke="#fde3d5" stroke-width="2.200" stroke-linecap="round" stroke-dasharray="1 5"/></g>"##,
            [14.0, 24.0, 25.0],
        ),
        Some(5) => (
            r##"<path d="M17 14v-4a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v4" fill="none" stroke="#8a5527" stroke-width="3.200"/><rect x="4" y="13" width="40" height="28" rx="7" fill="#c98a4b"/><path d="M4 20a7 7 0 0 1 7-7h26a7 7 0 0 1 7 7v4q-20 7-40 0Z" fill="#a96d33"/><rect x="20.500" y="23.500" width="7" height="6" rx="2" fill="#f6d9a6"/>"##,
            [14.0, 34.0, 32.0],
        ),
        _ => (
            r##"<path d="M14 31v7a3.5 3.5 0 0 0 7 0v-5" fill="#3b64c9"/><path d="M6 18a4 4 0 0 1 4-4h12L38 6v34l-16-7H10a4 4 0 0 1-4-4Z" fill="#6f93ee"/><path d="M34 8l4-2v34l-4-1.800Z" fill="#3b64c9"/><path d="M42 18q3.500 5 0 10" fill="none" stroke="#3b64c9" stroke-width="2.600" stroke-linecap="round"/>"##,
            [14.0, 25.0, 22.0],
        ),
    };
    let eyes = if awake {
        let mid = (left + right) / 2.;
        format!(
            r##"<g fill="#1b2238"><circle cx="{left}" cy="{y}" r="2"/><circle cx="{right}" cy="{y}" r="2"/><path d="M{} {}h3.6" stroke="#1b2238" stroke-width="1.5" stroke-linecap="round"/></g>"##,
            mid - 1.8,
            y + 4.
        )
    } else {
        String::new()
    };
    let turn = if awake { "rotate(-7 24 24)" } else { "" };
    let light = if new {
        r##"<radialGradient id="g"><stop offset=".35" stop-color="#ffbe2e" stop-opacity=".6"/><stop offset="1" stop-color="#ffbe2e" stop-opacity="0"/></radialGradient><circle cx="44" cy="3" r="10.500" fill="url(#g)"/><circle cx="44" cy="3" r="5.600" fill="#ffbe2e"/>"##
    } else {
        ""
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-6 -8 60 60"><g transform="{turn}">{body}{eyes}</g>{light}</svg>"#
    )
}

#[cfg(all(test, not(lumus_mobile)))]
mod tests {
    use super::*;

    fn post(title: &str, source: &str) -> Post {
        Post {
            title: title.into(),
            words: words(title),
            source: source.into(),
            ..State::samples(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()).posts[0].clone()
        }
    }
    fn at(text: &str) -> NaiveDateTime {
        exams::typed(text).unwrap()
    }

    #[test]
    fn a_headline_drops_what_every_title_says() {
        for (title, want) in [
            (
                "[CQ] Thông báo về việc gia hạn thời gian đóng bảo hiểm y tế năm 2027",
                "Gia hạn thời gian đóng bảo hiểm y tế năm 2027",
            ),
            (
                "THÔNG BÁO KẾT QUẢ XÉT HOÀN TẤT CHƯƠNG TRÌNH ĐỢT THÁNG 12/2026",
                "Kết quả xét hoàn tất chương trình đợt tháng 12/2026",
            ),
            (
                "Thông báo nộp báo cáo tiến độ học kỳ 1 năm học 2026 - 2027",
                "Nộp báo cáo tiến độ",
            ),
            ("Thông báo nghỉ Tết", "Thông báo nghỉ Tết"),
            (
                "Thông báo về việc triển khai thực hiện Quyết định số 50/2026/QĐ-TTg về tín dụng đối với học sinh, sinh viên",
                "Tín dụng đối với học sinh, sinh viên",
            ),
            (
                "THÔNG BÁO VV ĐỀ XUẤT NHIỆM VỤ TẠI THÀNH PHỐ ĐỒNG NAI NĂM 2027",
                "Đề xuất nhiệm vụ tại thành phố Đồng Nai năm 2027",
            ),
            ("Tuyển dụng AI Engineer", "Tuyển dụng AI Engineer"),
            (
                "Thông báo về việc đăng ký nơi khám chữa bệnh năm 2027 (đối với sinh viên khóa 2026)",
                "Đăng ký nơi khám chữa bệnh năm 2027",
            ),
        ] {
            assert_eq!(headline(title), want);
        }
    }

    #[test]
    fn periods_follow_the_week() {
        // A Friday.
        let today = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let named = |day: &str| period(day.parse().unwrap(), today);
        assert_eq!(named("2027-01-01"), "Hôm nay");
        assert_eq!(named("2026-12-31"), "Hôm qua");
        assert_eq!(named("2026-12-28"), "Tuần này");
        assert_eq!(named("2026-12-27"), "Tuần trước");
        assert_eq!(named("2026-12-21"), "Tuần trước");
        assert_eq!(named("2026-12-20"), "Trước đó");
    }

    #[test]
    fn the_next_deadline_is_found_and_marked_where_it_stands() {
        let p = post(
            "Gia hạn đóng bảo hiểm",
            "Theo thông báo ngày 10/01/2027 của trường.\n1. Đối tượng: tất cả sinh viên từ khóa 2025 trở về trước.\n2. Thời gian: đóng BHYT từ ngày 11/12/2026 đến ngày 10/01/2027.\nHạn nộp hồ sơ ngày 25/12/2026.",
        );
        let due = p.due(at("08:00 01/01/2027")).unwrap();
        assert_eq!(
            (due.day.to_string(), due.expired),
            ("2027-01-10".into(), false)
        );
        let blocks = p.blocks();
        let (i, words) = Post::cited(&blocks, &due).unwrap();
        assert_eq!(words, "ngày 10/01/2027");
        assert!(matches!(&blocks[i], Block::Line { text, .. } if text.contains("BHYT")));
        assert!(p.due(at("08:00 01/02/2027")).unwrap().expired);
        assert_eq!(
            p.audience().as_deref(),
            Some("Tất cả sinh viên từ khóa 2025 trở về trước")
        );
    }

    #[test]
    fn numbered_names_become_headings_but_lists_do_not() {
        let drawn = |source: &str| {
            let p = post("Tin", source);
            let blocks = p.blocks();
            let kind = |b: &Block| match b {
                Block::Line {
                    text, head: true, ..
                } => format!("# {text}"),
                Block::Line {
                    text, item: true, ..
                } => format!("* {text}"),
                Block::Line { text, .. } => (*text).to_owned(),
                Block::Table { .. } => "table".into(),
            };
            blocks.iter().map(kind).collect::<Vec<_>>()
        };
        assert_eq!(
            drawn("Mở đầu\n1. Đối tượng: sinh viên\n2. Hồ sơ\n- Đơn xin\n-5 độ\nHết"),
            [
                "Mở đầu",
                "# 1. Đối tượng",
                "sinh viên",
                "# 2. Hồ sơ",
                "* Đơn xin",
                "-5 độ",
                "Hết"
            ]
        );
        assert_eq!(
            drawn("I. Chung\nNội dung\n1. Bước một: nộp\nII. Riêng\nNội dung"),
            [
                "# I. Chung",
                "Nội dung",
                "1. Bước một: nộp",
                "# II. Riêng",
                "Nội dung"
            ]
        );
        let names = "Danh sách\n1. Lê Văn An\n2. Trần Bình\n3. Phạm Chi";
        assert_eq!(drawn(names), names.lines().collect::<Vec<_>>());
    }

    #[test]
    fn a_post_is_new_for_a_week_until_it_is_opened() {
        let p = post("Tin", "");
        let day = p.date;
        let mut read = vec![];
        assert!(p.unread(&read, day) && !p.unread(&read, day + chrono::Days::new(8)));
        assert!(open(&mut read, &p.link) && !open(&mut read, &p.link));
        assert!(!p.unread(&read, day));
        for i in 0..READ_LIMIT {
            open(&mut read, &i.to_string());
        }
        assert_eq!(read.len(), READ_LIMIT);
    }

    #[test]
    fn every_object_is_a_drawing_with_eyes_only_when_awake() {
        for topic in TOPICS.into_iter().chain(["Tin chung"]) {
            let (still, awake) = (object(topic, false, true), object(topic, true, false));
            assert!(
                !still.contains("#1b2238") && still.contains("#ffbe2e"),
                "{topic}"
            );
            assert!(
                awake.contains("#1b2238") && awake.contains("rotate(-7"),
                "{topic}"
            );
        }
    }

    // Prints how the posts kept on this computer are shown: LUMUS_NEWS=<news.json>.
    #[test]
    #[ignore]
    fn show_kept_posts() {
        let bytes = fs::read(std::env::var("LUMUS_NEWS").unwrap()).unwrap();
        let started = Instant::now();
        let posts = unpack(&bytes);
        let now = at("08:00 01/01/2027");
        let dues: Vec<_> = posts.iter().map(|p| p.due(now)).collect();
        println!("{} posts, {:?}", posts.len(), started.elapsed());
        for (p, due) in posts.iter().zip(dues) {
            let blocks = p.blocks();
            let heads = blocks.iter().filter_map(|b| match b {
                Block::Line {
                    text, head: true, ..
                } => Some(*text),
                _ => None,
            });
            println!(
                "{} [{}] duty {} {}\n    {}\n    due {:?} cited {:?}\n    for {:?}\n    {:?}",
                p.date,
                topic(&p.words),
                p.duty(),
                p.title,
                headline(&p.title),
                due.as_ref().map(|d| (d.day, &d.time, d.expired, &d.quote)),
                due.as_ref().and_then(|d| Post::cited(&blocks, d)),
                p.audience(),
                heads.collect::<Vec<_>>()
            );
        }
    }
}
