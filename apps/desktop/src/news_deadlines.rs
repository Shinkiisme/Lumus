use super::*;
use regex_lite::Regex;
use std::sync::LazyLock;

#[derive(Clone, Debug)]
pub(in crate::ui) struct Hint {
    pub(in crate::ui) source: Option<(String, String)>,
    pub(in crate::ui) expired: bool,
    pub(in crate::ui) date: String,
    pub(in crate::ui) time: String,
    pub(in crate::ui) quote: String,
    // What is handed in or paid, when the words say: two such on one day stay two.
    pub(in crate::ui) object: Option<usize>,
}

// What a student does in a period, and what a period is when the student does nothing.
// Accents are already removed.
fn action() -> &'static Regex {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:nop|gui|dang ky|dong (?:hoc phi|bhyt|bao hiem|le phi|tien)|hoc phi|thanh toan|khieu nai|phuc khao",
            r"|phan hoi|thac mac|bo sung|cap nhat|xac nhan|khao sat|ung tuyen|nhan (?:ho so|cv|don)|tiep nhan",
            r"|vong don|tuyen sinh|thuc hien)\b"
        ))
        .unwrap()
    });
    &RE
}
fn idle() -> &'static Regex {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:thoi gian (?:hoc|thi|nghi|chuong trinh|thuc hien chuong trinh|to chuc|dien ra|hoat dong|phong van",
            r"|lam viec|thuc tap|va dia diem)|sang loc|kiem tra|phong van|cong bo|(?:thoi gian|ngay) (?:co |thong bao )?ket qua",
            r"|thi (?:giua|cuoi) ky|nghi (?:le|tet|he|thi)|lich truc|hoc (?:ly thuyet|thuc hanh)|chung ket|su dung",
            r"|danh gia chuyen gia|du kien to chuc)\b"
        ))
        .unwrap()
    });
    &RE
}
// The nearer label wins: true for something to do, false for a period to sit through.
fn says(lead: &str) -> Option<bool> {
    let done = action().find_iter(lead).last().map(|m| m.end());
    // "đăng ký phỏng vấn" is a registration, not an interview.
    let idle = idle()
        .find_iter(lead)
        .filter(|m| {
            !action()
                .find_iter(&lead[..m.start()])
                .last()
                .is_some_and(|a| {
                    let between = &lead[a.end()..m.start()];
                    between.len() <= 12 && !between.contains(['.', ':', ';'])
                })
        })
        .last()
        .map(|m| m.end());
    (done.is_some() || idle.is_some()).then(|| done > idle)
}
// A date by which a lecturer, an office or a panel must act is not the student's.
fn for_staff(lead: &str) -> bool {
    static ACTS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:(?:gvhd|giang vien(?: huong dan)?|thay ?/ ?co|hoi dong) (?:se )?(?:xem xet va )?",
            r"|(?:phong [a-z ]{1,30}|khoa|nha truong) se )(?:phan hoi|xac nhan|duyet|cham|xu ly|cong bo)\b",
            r"|\bemail xac nhan[^.;]{0,20}cua (?:gvhd|giang vien)\b"
        ))
        .unwrap()
    });
    static STUDENT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bsinh vien (?:phai |can )?(?:nop|dang ky|dong)\b").unwrap());
    let sentence = lead.rsplit([';', '!', '?']).next().unwrap();
    let sentence = sentence.rsplit(". ").next().unwrap();
    ACTS.find_iter(sentence).last().is_some_and(|m| {
        // "gửi GVHD xác nhận" is the student sending it there.
        let sent = ["gui ", "cho ", "den ", "tai "]
            .iter()
            .any(|w| sentence[..m.start()].ends_with(w));
        !sent && !STUDENT.is_match(&sentence[m.end()..])
    })
}
fn object(lead: &str) -> Option<usize> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:(don|phieu|ho so|cv)|(bao cao|ma nguon|san pham)|(de cuong)|(hoc phi|le phi)|(bhyt|bao hiem)",
            r"|(tai khoan)|(khieu nai|thac mac|phuc khao|phan hoi)|(khao sat))\b"
        ))
        .unwrap()
    });
    let found = RE.captures_iter(lead).last()?;
    (1..found.len()).find(|&i| found.get(i).is_some())
}
// The last `count` words.
fn tail(text: &str, count: usize) -> &str {
    text.trim_end()
        .rmatch_indices(' ')
        .nth(count - 1)
        .map_or(text, |(i, _)| &text[i + 1..])
}

// Only suggest explicit dates near an end-of-period cue. Do not infer a year
// from the publication date or a time from the user's reminder preferences.
pub(in crate::ui) fn deadlines(title: &str, body: &str, now: NaiveDateTime) -> Vec<Hint> {
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(\d{1,2})(?:\s*[/.-]\s*| thang )(\d{1,2})(?:\s*[/.-]\s*| nam )(20\d\d)\b")
            .unwrap()
    });
    static CUE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(?:han (?:chot|cuoi|nop|dang ky|dong|thanh toan|nhan|xac nhan|bo sung|gui|hoan tat|hoan thanh|lam thu tuc|ung tuyen)",
            r"|thoi gian (?:nop|dang ky|tiep nhan|nhan ho so|thanh toan|dong hoc phi|khieu nai|phuc khao|ung tuyen)",
            r"|thoi han|cham nhat|muon nhat|het han|ket thuc|den het|het ngay|den ngay|truoc ngay|nop truoc|han:|den \d|truoc \d|den $|truoc $)"
        )).unwrap()
    });
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\b(\d{1,2}) *(?:h|gio|g|:) *(\d{2})? *(?:phut|p)? *,? *",
            r"(?:(?:thu (?:hai|ba|tu|nam|sau|bay|[2-7])|chu nhat) *,? *)?(?:ngay *)?$"
        ))
        .unwrap()
    });
    static AFTER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[ ,(]*(?:(?:luc|vao luc) )?(\d{1,2}) *(?:h|gio|g|:) *(\d{2})?\b").unwrap()
    });
    // "(sáng từ 8h00-11h30, chiều từ 13h30-17h00)" or "từ 08g00 đến 16g00": the end counts.
    static HOURS: LazyLock<Regex> = LazyLock::new(|| {
        let hour = r"\d{1,2} *(?:h|gio|g|:) *(?:\d{2})?";
        let range = format!(
            r"(?:(?:sang|chieu)\s*:?\s*)?(?:tu\s*)?{hour}\s*(?:-|–|—|den)\s*(\d{{1,2}}) *(?:h|gio|g|:) *(\d{{2}})?"
        );
        Regex::new(&format!(
            r"^ *(?:, *)?\(? *(?:{range} *[,;]? *(?:va )?)+\)?"
        ))
        .unwrap()
    });
    // The end of a period, after where it starts: "17/9 – 01/10", "từ ngày 17 đến ngày 21/12".
    static RANGE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?:\b\d{1,2}\s*[/.]\s*\d{1,2}(?:\s*[/.]\s*20\d\d)?|\btu (?:ngay )?\d{1,2}|\bnay|\bra thong bao)",
            r"\s*(-|–|—|den|toi)\s*(?:het\s*)?(?:ngay\s*)?(?:\d{1,2} *(?:h|gio|g|:) *(?:\d{2})? *,? *(?:ngay\s*)?)?$"
        ))
        .unwrap()
    });
    // The date opens a period: its end follows.
    static OPENS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"^\s*(?:-|–|—|den|toi)\s*(?:het\s*)?(?:ngay\s*)?(?:\d{1,2} *(?:h|gio|g|:) *(?:\d{2})? *,? *(?:ngay\s*)?)?",
            r"\d{1,2}\s*[/.]\s*\d{1,2}\s*[/.]\s*20\d\d"
        ))
        .unwrap()
    });
    // An end written without its year takes the year of the start.
    static SHORT_END: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(?:-|–|—|den)\s*(?:het\s*)?(?:ngay\s*)?(\d{1,2})/(\d{1,2})(?:[^\d/.-]|[.](?:\s|$)|$)")
            .unwrap()
    });
    let mut hints = Vec::new();
    for source in [title, body] {
        let tokens: Vec<_> = source.split_whitespace().collect();
        let text = normalize(&tokens.join(" "));
        // "từ" (from) starts a range; "Tư" and "tư vấn" only look like it without accents.
        let from = |i: usize| {
            use unicode_normalization::UnicodeNormalization;
            let bare = |s: &str| {
                s.trim_matches(|c: char| !c.is_alphanumeric())
                    .nfc()
                    .collect::<String>()
                    .to_lowercase()
            };
            let word = bare(tokens[i]);
            word == "từ"
                || (word == "tu" && tokens.get(i + 1).is_none_or(|next| bare(next) != "van"))
        };
        let mut last = 0;
        for cap in DATE.captures_iter(&text) {
            let m = cap.get(0).unwrap();
            let prefix = &text[last..m.start()];
            last = m.end();
            let before = prefix
                .rsplit([';', '!', '?'])
                .next()
                .unwrap()
                .rsplit(". ")
                .next()
                .unwrap();
            if OPENS.is_match(&text[m.end()..]) {
                continue;
            }
            let range = RANGE.captures(&text[..m.start()]);
            let dash = range
                .as_ref()
                .is_some_and(|r| matches!(&r[1], "-" | "–" | "—"));
            // A label right after a period names it: "28/09 – 02/11: Nhận CV".
            let after = text[m.end()..].trim_start_matches([' ', ':', ')', '-', '–', '.']);
            let label = range.as_ref().and_then(|_| {
                [(action(), true), (idle(), false)]
                    .into_iter()
                    .find_map(|(re, todo)| {
                        let found = re.find(after)?;
                        matches!(&after[..found.start()], "" | "vong ").then_some(todo)
                    })
            });
            let cue = CUE.find_iter(before).last();
            let start = range
                .as_ref()
                .map_or(m.start(), |r| r.get(0).unwrap().start());
            let lead = tail(&text[..start], 25);
            // Both ends written as dates or hours, and no word that closes the period.
            let plain = range.as_ref().is_some_and(|r| {
                let whole = r.get(0).unwrap().as_str();
                dash || !(whole.starts_with("nay")
                    || whole.starts_with("ra thong bao")
                    || whole.contains("het")
                    || whole[r.get(1).unwrap().end() - r.get(0).unwrap().start()..]
                        .contains(|c: char| c.is_ascii_digit()))
            });
            // "Hạn đăng ký phỏng vấn: ..." names the student's own step, whatever else it mentions.
            let named = cue.is_some_and(|c| {
                let words = &before[c.start()..];
                [
                    "han chot",
                    "han cuoi",
                    "han nop",
                    "han dang ky",
                    "han thanh toan",
                    "han ung tuyen",
                    "nop truoc",
                    "thoi gian nop",
                    "thoi gian dang ky",
                ]
                .iter()
                .any(|name| words.starts_with(name))
            });
            let verdict = label.or_else(|| says(lead)).filter(|todo| *todo || !named);
            // "Thời gian: từ A đến B" says when something runs; "hạn" or an action makes it due.
            static DUE: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"\bhan\b|\bcham nhat\b").unwrap());
            if verdict == Some(false)
                || plain && verdict != Some(true) && (dash || !DUE.is_match(lead))
                || for_staff(&text[..start])
            {
                continue;
            }
            let context = match cue {
                _ if dash => &text[start..m.start()],
                Some(cue) => &before[cue.start()..],
                None => continue,
            };
            let words = |end: usize| text[..end].split_whitespace().count();
            let short = SHORT_END.captures(&text[m.end()..]);
            if context.len() > 100
                || context.contains("quyet dinh so ")
                || range.is_none()
                    && short.is_none()
                    && (words(m.start() - context.len())..words(m.start())).any(from)
            {
                continue;
            }
            let Some(mut day) = NaiveDate::from_ymd_opt(
                cap[3].parse().unwrap(),
                cap[2].parse().unwrap(),
                cap[1].parse().unwrap(),
            ) else {
                continue;
            };
            let mut end = m.end();
            // The hour belongs to the date it stands beside: for a short end, never the start's.
            let mut till = before;
            if let Some(short) = short {
                till = &text[..m.end() + short.get(1).unwrap().start()];
                match NaiveDate::from_ymd_opt(
                    day.year(),
                    short[2].parse().unwrap(),
                    short[1].parse().unwrap(),
                ) {
                    Some(last) if last >= day => {
                        (day, end) = (last, end + short.get(2).unwrap().end())
                    }
                    // It runs into another year, which the words do not give.
                    _ => continue,
                }
            }
            let beside = end;
            let mut expired = day < now.date();
            let hours = HOURS.captures(&text[end..]);
            if let Some(h) = &hours {
                end += h.get(0).unwrap().end();
            }
            let time = hours.or_else(|| {
                BEFORE
                    .captures(till)
                    .or_else(|| AFTER.captures(&text[beside..]))
            });
            let time = if let Some(t) = time {
                let hour = t[1].parse().unwrap();
                let minute = t.get(2).map_or(0, |v| v.as_str().parse().unwrap());
                if let Some(tail) = AFTER.find(&text[end..]) {
                    end += tail.end();
                }
                // "24:00" means the end of that day.
                let clock = match (hour, minute) {
                    (24, 0) => day.and_hms_opt(23, 59, 0),
                    _ => day.and_hms_opt(hour, minute, 0),
                };
                clock.map_or_else(String::new, |clock| {
                    expired = clock <= now;
                    clock.format("%H:%M").to_string()
                })
            } else if ["den het", "het ngay"]
                .iter()
                .any(|end| till.trim_end_matches([' ', ':']).ends_with(end))
            {
                expired = day.and_hms_opt(23, 59, 0).unwrap() <= now;
                "23:59".into()
            } else {
                String::new()
            };
            let date = day.format("%d/%m/%Y").to_string();
            // Map normalized word positions back to the original accented text.
            let start = text[..m.start() - context.len()].split_whitespace().count();
            let stop = text[..end].split_whitespace().count();
            // Keep the subject and cohort of a date range, not just its last date.
            let nearby = &tokens[start.saturating_sub(22)..start];
            let context_start = nearby
                .iter()
                .rposition(|s| s.ends_with(['.', '!', '?']))
                .map_or(0, |i| i + 1);
            let context = &nearby[context_start..];
            let start = if dash || (start - context.len()..start).any(from) {
                start - context.len()
            } else {
                start
            };
            let stop = stop + label.map_or(0, |_| 4.min(tokens.len() - stop));
            let quote = tokens[start..stop].join(" ");
            merge(
                &mut hints,
                Hint {
                    expired,
                    date,
                    time,
                    quote,
                    source: None,
                    object: object(lead),
                },
            );
        }
    }
    hints
}

// A date without an hour is the same deadline as that date with one: OCR often
// misreads the hour ("l1 giờ 30"), so keep the hour from one copy and the page from the other.
pub(in crate::ui) fn merge(hints: &mut Vec<Hint>, h: Hint) {
    let same = |old: &&mut Hint| {
        old.date == h.date
            && (old.time == h.time || old.time.is_empty() || h.time.is_empty())
            && (old.object.is_none() || h.object.is_none() || old.object == h.object)
    };
    let Some(old) = hints.iter_mut().find(same) else {
        return hints.push(h);
    };
    if old.time.is_empty() && !h.time.is_empty() {
        old.time = h.time;
        old.expired = h.expired;
    }
    if old.source.is_none() {
        old.source = h.source;
    }
}

#[test]
fn detects_end_dates_and_preserves_missing_hours() {
    let now = exams::typed("14:00 15/12/2026").unwrap();
    let hits = deadlines(
        "Ngày đăng 15/12/2026",
        "Đăng ký từ ngày 16/12/2026 đến 17h30 ngày 21/12/2026. Hạn nộp ngày 22 tháng 12 năm 2026. Chậm nhất ngày 24-12-2026 lúc 9:15.",
        now,
    );
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].time, "17:30");
    assert!(hits[0].quote.contains("đến 17h30"));
    assert_eq!(hits[1].date, "22/12/2026");
    assert!(hits[1].time.is_empty());
    assert_eq!(hits[2].time, "09:15");
    assert!(hits.iter().all(|h| !h.expired));
    let hits = deadlines(
        "Hạn nộp 31/02/2027",
        "Hạn nộp 14/12/2026. Hạn nộp 14h ngày 15/12/2026. Lễ trao giải 20/12/2026. Hạn cuối 15/12/2026.",
        now,
    );
    assert_eq!(hits.len(), 2);
    assert!(hits[0].expired && hits[1].expired);
    assert_eq!(hits[1].time, "14:00");
}

#[test]
fn an_unread_hour_merges_into_the_same_date() {
    let now = exams::typed("14:00 15/12/2026").unwrap();
    let mut hints = deadlines(
        "",
        "Thời hạn thực hiện: trước 11 giờ 30, ngày 17/11/2026.",
        now,
    );
    for mut h in deadlines(
        "",
        "Thời hạn thực hiện: trước l1 giờ 30, ngày 17/11/2026.",
        now,
    ) {
        assert!(h.time.is_empty());
        h.source = Some(("CCCD · Trang 1".into(), "https://example.com".into()));
        merge(&mut hints, h);
    }
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].time, "11:30");
    assert!(hints[0].source.is_some());
}

#[test]
fn tuition_deadline_excludes_the_cited_decision_date() {
    let hits = deadlines(
        "",
        "Hạn đóng học phí theo Quyết định số 2165/QĐ-KHTN ngày 26/10/2023 đến ngày 10/12/2026.",
        exams::typed("14:00 15/12/2026").unwrap(),
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].date, "10/12/2026");
}

#[test]
fn midnight_weekdays_and_tu_van_keep_the_deadline() {
    let now = exams::typed("14:00 15/12/2026").unwrap();
    let read = |body: &str| {
        deadlines("", body, now)
            .into_iter()
            .map(|h| format!("{} {}", h.time, h.date))
            .collect::<Vec<_>>()
    };
    for (body, want) in [
        ("Nộp đến hết 23/12/2026", "23:59 23/12/2026"),
        ("Nộp hết ngày 23/12/2026", "23:59 23/12/2026"),
        ("Nộp đến hết ngày 23/12/2026", "23:59 23/12/2026"),
        ("Hạn chót: 24h00 ngày 23/12/2026", "23:59 23/12/2026"),
        ("Hạn nộp đến 24 giờ ngày 23/12/2026", "23:59 23/12/2026"),
        ("Hạn nộp: 23/12/2026 (24:00)", "23:59 23/12/2026"),
        ("Hạn nộp đến 25h00 ngày 23/12/2026", " 23/12/2026"),
        ("Hạn nộp đến 17g00 ngày 23/12/2026", "17:00 23/12/2026"),
        (
            "Hạn chót đến 17h00 thứ Tư ngày 23/12/2026",
            "17:00 23/12/2026",
        ),
        ("Hạn nộp phiếu đăng ký tư vấn: 23/12/2026", " 23/12/2026"),
        ("Han nop phieu dang ky tu van: 23/12/2026", " 23/12/2026"),
        (
            "Thời hạn từ ngày 16/12/2026 đến ngày 23/12/2026",
            " 23/12/2026",
        ),
        (
            "Thoi han tu ngay 16/12/2026 den ngay 23/12/2026",
            " 23/12/2026",
        ),
        (
            "Han thu tu ngay 16/12/2026 den ngay 23/12/2026",
            " 23/12/2026",
        ),
    ] {
        assert_eq!(read(body), [want], "{body}");
    }
    let midnight = exams::typed("23:59 23/12/2026").unwrap();
    assert!(deadlines("", "Hạn chót: 24h00 ngày 23/12/2026", midnight)[0].expired);
}

#[test]
fn closing_periods_and_hand_in_times_are_deadlines() {
    let now = exams::typed("14:00 15/08/2026").unwrap();
    let read = |body: &str| {
        deadlines("", body, now)
            .into_iter()
            .map(|h| format!("{} {}", h.time, h.date).trim().to_owned())
            .collect::<Vec<_>>()
    };
    for (body, want) in [
        (
            "Thời gian nộp:\nngày 28/12/2026 (từ 7g30 đến 17g00).",
            "17:00 28/12/2026",
        ),
        (
            "Thời gian nộp đơn: 21/01/2027 (Sáng từ 8h00-11h30, Chiều từ 13h30-17h00)",
            "17:00 21/01/2027",
        ),
        (
            "Thời gian nộp: 29/9/2026, từ 08g00 đến 16g00",
            "16:00 29/09/2026",
        ),
        (
            "Thời gian tiếp nhận khiếu nại: từ 17/9/2026 – 01/10/2026",
            "01/10/2026",
        ),
        ("Thời gian đăng ký: 22/09/2026 – 13/10/2026", "13/10/2026"),
        ("Từ ngày 28/09 – 02/11/2026: Nhận CV", "02/11/2026"),
        ("Vòng đơn (17/9/2026 – 10/10/2026)", "10/10/2026"),
        (
            "Thời gian đăng ký: từ ngày 17/9/2026 đến 01/10",
            "01/10/2026",
        ),
        ("Hạn ứng tuyển:\nNgày 14/11/2026.", "14/11/2026"),
        (
            "Thời gian đăng ký bắt đầu từ 10g00 ngày 26/9/2026 đến hết ngày 30/9",
            "23:59 30/09/2026",
        ),
    ] {
        assert_eq!(read(body), [want], "{body}");
    }
    for body in [
        "Nộp hồ sơ trực tuyến. 05/10 – 02/11/2026: Sàng lọc hồ sơ",
        "Nộp hồ sơ trực tuyến. 09/12 – 14/12/2026: Vòng kiểm tra năng lực",
        "Chương trình diễn ra 17/9/2026 – 01/10/2026",
        "Đăng ký: 17/12/2026 – 05/01",
        "Đăng ký: 22/04 – 13/05",
    ] {
        assert!(read(body).is_empty(), "{body}: {:?}", read(body));
    }
    assert_eq!(
        read("Hạn nộp đơn: 25/11/2026. Hạn nộp báo cáo: 25/11/2026.").len(),
        2
    );
    assert_eq!(
        read("Hạn nộp đơn: 25/11/2026. Nhắc lại: hạn nộp đơn 25/11/2026.").len(),
        1
    );
}

#[test]
fn teaching_events_results_cover_and_staff_dates_are_not_deadlines() {
    let now = exams::typed("14:00 15/08/2026").unwrap();
    let read = |body: &str| {
        deadlines("", body, now)
            .into_iter()
            .map(|h| h.date)
            .collect::<Vec<_>>()
    };
    for body in [
        "Thời gian học: Bắt đầu từ ngày 14/09/2026, kết thúc 03/01/2027.",
        "Thời gian thi giữa kỳ: từ 13/10/2026 đến 18/10/2026",
        "Thời gian: từ 30/09/2026 đến 03/10/2026",
        "Lịch trực cố vấn học tập kể từ ngày 18/09/2026 đến 05/10/2026.",
        "Dự kiến tổ chức từ ngày 17/12/2026 đến ngày 20/12/2026",
        "Chương trình phỏng vấn trực tiếp từ ngày 17/12/2026 đến ngày 21/12/2026",
        "Thời hạn sử dụng BHYT từ 01/01/2027 đến 31/12/2027.",
        "Kính nhờ Thầy/Cô xem xét và phản hồi trong thời gian từ ngày 28/12/2026 đến hết ngày 29/12/2026.",
        "GVHD phản hồi email xác nhận báo cáo của sinh viên gửi: 28/12 - 29/12/2026",
        "Cần có email xác nhận đồng ý của GVHD trước 17g00 ngày 26/9/2026.",
        "Khoa sẽ công bố danh sách chậm nhất ngày 26/9/2026.",
    ] {
        assert!(read(body).is_empty(), "{body}: {:?}", read(body));
    }
    // The student's own step stays, beside any of those.
    for body in [
        "Thời gian học: 13 tuần. Hạn đăng ký: 26/09/2026.",
        "Hạn đăng ký phỏng vấn: 26/09/2026",
        "Đăng ký dự thi: từ ngày 15/09/2026 đến hết ngày 26/09/2026",
        "Sinh viên gửi GVHD xác nhận trước ngày 26/9/2026",
        "Thời hạn sử dụng BHYT: sinh viên đóng BHYT từ ngày 11/09/2026 đến ngày 26/09/2026.",
        "Kính nhờ GVHD phản hồi. Sinh viên nộp trước ngày 26/9/2026.",
    ] {
        assert_eq!(read(body), ["26/09/2026"], "{body}");
    }
}
