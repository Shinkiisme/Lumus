use super::*;
fn monday() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
}
#[test]
fn notices() {
    let text = "Thứ Năm tuần này lớp chuyển sang học online. Các nhóm đăng ký đề tài trước 17h thứ Sáu tuần này. Chủ nhật tuần này nộp báo cáo. Tệp NhomXX.zip phải có mã nguồn và báo cáo PDF. Không nộp node_modules.";
    let a = analyze(text, Some(monday()));
    assert_eq!(
        a.iter()
            .map(|i| (i.kind.as_str(), i.date.as_str(), i.time.as_str()))
            .collect::<Vec<_>>(),
        [
            ("online", "2026-12-24", ""),
            ("task", "2026-12-25", "17:00"),
            ("task", "2026-12-27", ""),
            ("requirement", "", ""),
            ("requirement", "", "")
        ]
    );
    assert!(a.iter().all(|i| text.contains(&i.quote)));
    assert!(analyze(text, None).iter().all(|i| i.date.is_empty()));
}
#[test]
fn query_exams() {
    let f = Fact {
        kind: "exam".into(),
        date: "2026-12-22".into(),
        time: "07:30".into(),
        text: "Lập trình".into(),
    };
    assert_eq!(ask("Mai thi mon gi?", monday(), &[f]), [0]);
}
#[test]
fn files() {
    let rows = checklist(
        "Nộp PDF hoặc DOCX. Không nộp mã nguồn.",
        &["x.docx".into(), "main.py".into()],
    );
    assert_eq!(rows.len(), 2);
    assert!(rows[0].contains("Đã thấy"));
    assert!(rows[1].contains("Kiểm tra lại"));
}

#[test]
fn negatives_and_ambiguous_notices() {
    for text in [
        "Lớp không nghỉ học ngày 24/12/2026.",
        "Mai thầy bận.",
        "Không cần nộp bài trước ngày mai.",
        "Nếu được duyệt, lớp sẽ học bù ngày mai.",
        "Mai không học online, vẫn học như cũ.",
    ] {
        assert!(analyze(text, Some(monday())).is_empty(), "{text}")
    }
    for text in [
        "Nộp báo cáo trước 29/02/2027",
        "Nộp ngày 26/12/2026 hoặc 27/12/2026",
        "Nộp trước thứ ba ngày 24/12/2026",
    ] {
        assert!(analyze(text, Some(monday()))[0].date.is_empty(), "{text}")
    }
}
#[test]
fn separate_tasks_and_moved_due() {
    let a = analyze(
        "Đăng ký nhóm 17g30 thứ 5 tuần sau và nộp bài lúc 00:00 ngày 29/12/2026",
        Some(monday()),
    );
    assert_eq!(a.len(), 2);
    assert_eq!(a[0].date, "2026-12-31");
    assert_eq!(a[0].time, "17:30");
    assert_eq!(a[1].time, "00:00");
    let a = analyze("Hạn nộp cũ 24/12, nay dời sang 27/12", Some(monday()));
    assert_eq!(a[0].date, "2026-12-27");
    let a = analyze("Mai học bù", NaiveDate::from_ymd_opt(2026, 12, 31));
    assert_eq!(a[0].date, "2027-01-01");
}
#[test]
fn checklist_keeps_caveats() {
    let names = vec!["proj/node_modules_old/a.js".to_owned(), "x.zip".to_owned()];
    let lines = checklist(
        "Không nộp node_modules. Nộp PDF và mã nguồn. Video nếu có. Đặt tên MSSV_HoTen.zip",
        &names,
    );
    assert_eq!(lines.len(), 4);
    assert!(!lines[0].contains("Kiểm tra lại"));
    assert!(lines[1].contains("Chưa kiểm tra"));
    assert!(lines[2].contains("Tùy chọn"));
    assert!(lines[3].contains("Đối chiếu"));
}
#[test]
fn queries_use_structured_fields() {
    let facts = [
        ("lesson", "Cơ sở dữ liệu", "2026-12-22", "07:30"),
        ("exam", "CSDL", "2026-12-30", "14:30"),
        ("open", "Bài nhóm Lab 04 CSDL", "2026-12-24", "17:00"),
        ("draft", "Lab 40", "2026-12-25", "17:00"),
        ("news", "Học bổng", "2026-12-20", ""),
        ("submitted", "Lab 2", "2026-12-23", ""),
        ("unknown", "Lab 1", "2026-12-22", ""),
        ("lesson", "Toán", "2026-12-25", "14:30"),
    ]
    .map(|(k, t, d, h)| Fact {
        kind: k.into(),
        text: t.into(),
        date: d.into(),
        time: h.into(),
    });
    for (q, want) in [
        ("Mai học phòng nào?", vec![0]),
        ("Tuần sau thi môn gì?", vec![1]),
        ("Bài nào đang nháp?", vec![3]),
        ("Còn bài nào chưa nộp?", vec![2, 3]),
        ("Nhóm mình cần làm gì?", vec![2]),
        ("Lab 4 cần nộp gì?", vec![2]),
        ("Có tin học bổng mới không?", vec![4]),
        ("Chiều thứ Sáu có rảnh không?", vec![7]),
        ("Mai học CSDL không?", vec![0]),
        ("Ngày 31/02/2026 thi môn gì?", vec![]),
        ("Nhiệt độ?", vec![]),
    ] {
        assert_eq!(ask(q, monday(), &facts), want, "{q}")
    }
}

#[test]
fn absent_or_uncertain_time_is_not_a_guess() {
    let capture = |s: &str| analyze(s, Some(monday())).remove(0);
    assert_eq!(capture("Nộp bài lúc 8h thứ 5 tuần tới").time, "08:00");
    assert_eq!(capture("Nộp bài tới 10g sáng mai").time, "10:00");
    assert_eq!(capture("Nộp bài 8h tối mai").time, "20:00");
    assert_eq!(capture("Nộp bài mai hoặc ngày kia").date, "");
    assert_eq!(capture("Nộp bài trước 2/1").date, "2027-01-02");
    assert_eq!(
        capture("Nộp bài vào thứ 5 tuần sau lúc 7h ngày 22/12/2026").date,
        ""
    );
}

// This reports local timings, never an Android release gate.
#[test]
#[ignore = "synthetic latency measurement, run explicitly with --nocapture"]
fn synthetic_latency() {
    fn report(name: &str, mut run: impl FnMut()) {
        for _ in 0..5 {
            run()
        }
        let mut samples = Vec::new();
        for _ in 0..100 {
            let start = std::time::Instant::now();
            run();
            samples.push(start.elapsed());
        }
        samples.sort_unstable();
        eprintln!("{name} n=100 p50={:?} p95={:?}", samples[49], samples[94]);
    }
    let text: String =
        "Nộp báo cáo PDF trước 17h thứ Sáu tuần này. Lớp chuyển sang online ngày mai. "
            .chars()
            .cycle()
            .take(500)
            .collect();
    let facts: Vec<_> = (0..500)
        .map(|i| Fact {
            kind: "open".into(),
            date: "2026-12-24".into(),
            time: "17:00".into(),
            text: format!("Bài nhóm Lab {i} Cơ sở dữ liệu"),
        })
        .collect();
    report("notice500", || {
        std::hint::black_box(analyze(&text, Some(monday())));
    });
    report("query500", || {
        std::hint::black_box(ask(
            "Tuần này bài nhóm CSDL nào chưa nộp?",
            monday(),
            &facts,
        ));
    });
}

#[test]
fn free_time_merges_occupied_intervals_and_is_conservative() {
    let q = "Chiều thứ Sáu có rảnh không?";
    let facts = ["11:00-13:00", "12:30-14:00", "15:00-17:30"].map(|s| Fact {
        kind: "lesson".into(),
        text: String::new(),
        date: "2026-12-25".into(),
        time: s.into(),
    });
    let actual = availability(q, monday(), &facts);
    assert!(
        actual.contains("14:00–15:00") && actual.contains("17:30–18:00"),
        "{actual}"
    );
    assert!(!actual.contains("12:00–"));
    assert!(availability(q, monday(), &[]).contains("Chưa đủ"));
}

#[test]
fn hybrid_query_ids() {
    for line in include_str!("../../../../scripts/intelligence/fixtures/hybrid.jsonl").lines() {
        let row: serde_json::Value = serde_json::from_str(line).unwrap();
        let text = row["text"].as_str().unwrap();
        let day = row["today"].as_str().unwrap().parse().unwrap();
        let rows = row["facts"].as_array().unwrap();
        let facts: Vec<_> = rows
            .iter()
            .map(|r| Fact {
                kind: r[1].as_str().unwrap().into(),
                text: r[2].as_str().unwrap().into(),
                date: r[3].as_str().unwrap().into(),
                time: r[4].as_str().unwrap().into(),
            })
            .collect();
        let hits: Vec<_> = ask(text, day, &facts)
            .into_iter()
            .map(|i| rows[i][0].clone())
            .collect();
        assert_eq!(row["kind"], query_kind(text), "{}", row["id"]);
        assert_eq!(&hits, row["ids"].as_array().unwrap(), "{}", row["id"]);
    }
}

#[test]
fn predicted_query_keeps_constraints() {
    let facts = [Fact {
        kind: "open".into(),
        text: "Cơ sở dữ liệu".into(),
        date: "2026-12-22".into(),
        time: "17:00".into(),
    }];
    hybrid::with_prediction(Some("open"), None, || {
        assert_eq!(query_kind("Bài nào đang nháp?"), "draft");
        assert_eq!(ask("mai có gì dí mình CSDL?", monday(), &facts), [0]);
        assert!(ask("mai có gì dí mình XYZ999?", monday(), &facts).is_empty());
        assert!(ask("mai ngày 25/12/2026 có gì dí mình?", monday(), &facts).is_empty());
        assert_eq!(
            query_kind("có gì dí mình và bao giờ lên trường?"),
            "unsupported"
        );
    });
}

#[test]
fn inferred_notices_require_evidence() {
    hybrid::with_prediction(None, Some("off"), || {
        for t in [
            "Mai không nghỉ học",
            "Nếu mai nghỉ học",
            "Đính chính mai nghỉ học",
            "Đã hủy lịch học bù",
            "Ngày mai 17h",
            "Mai lớp ghé thư viện",
        ] {
            assert!(analyze(t, Some(monday())).is_empty(), "{t}");
        }
        assert_eq!(analyze("Mai lớp ở nhà", Some(monday()))[0].kind, "off");
        assert!(analyze("Mai lớp ở nhà", None).is_empty());
        assert!(schedule_hint("mai lop o nha", monday(), false).is_none());
        assert_eq!(
            schedule_hint("mai lop o nha", monday(), true).unwrap().0,
            "off"
        );
        assert_eq!(analyze("Mai học online", Some(monday()))[0].kind, "online");
    });
    hybrid::with_prediction(None, Some("task"), || {
        assert_eq!(
            analyze("Form sẽ khóa lúc 17h ngày mai", Some(monday()))[0].kind,
            "task"
        );
        assert!(analyze("Form chưa khóa lúc 17h ngày mai", Some(monday())).is_empty());
        assert!(analyze("Đã nộp lúc 17h ngày mai", Some(monday())).is_empty());
    });
    hybrid::with_prediction(None, Some("requirement"), || {
        assert!(checklist("Ảnh chụp màn hình kèm theo", &[])[0].contains("Cần đối chiếu"));
        assert!(checklist("Thời tiết ngày mai", &[]).is_empty());
        assert!(checklist("Không nộp ZIP", &["a.zip".into()])[0].contains("mục cấm"));
    });
}

#[test]
#[ignore = "Offline dataset preparation only. Requires explicit input and new output paths."]
fn normalize_corpus() {
    use std::fs::File;
    use std::io::{BufRead, BufReader, BufWriter, Write};
    let (Some(input), Some(output)) = (
        std::env::var_os("LUMUS_INPUT"),
        std::env::var_os("LUMUS_OUTPUT"),
    ) else {
        return;
    };
    let source = BufReader::new(File::open(input).unwrap());
    let mut out = BufWriter::new(File::create_new(output).unwrap());
    for line in source.lines() {
        let mut row: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        row["normalized"] = normalize(row["text"].as_str().unwrap()).into();
        writeln!(out, "{row}").unwrap();
    }
    out.flush().unwrap();
}

#[test]
fn questions_and_conflicting_intents_are_not_actions() {
    hybrid::with_prediction(None, Some("off"), || {
        let rows = analyze(
            "Mai lớp ở nhà? Mai nghỉ học? Thứ sáu nộp PDF.",
            Some(monday()),
        );
        assert_eq!(
            rows.iter().map(|r| r.kind.as_str()).collect::<Vec<_>>(),
            ["task", "requirement"]
        );
        assert!(schedule_hint("mai nghi hoc?", monday(), true).is_none());
        assert!(checklist("Có phải nộp PDF?", &[]).is_empty());
    });
    assert_eq!(query_kind("Mai thi gì và còn bài nào?"), "unsupported");
    assert_eq!(query_kind("Những bài nào đang nháp?"), "draft");
}

#[test]
fn outside_domain_is_not_a_study_lookup() {
    for text in [
        "Nộp bài giúp tôi",
        "Viết hộ bài luận",
        "Mở nhạc học bài",
        "Mua vé xem thi đấu",
        "Xóa lịch học hôm nay",
        "Đặt báo thức trước giờ thi",
        "Chuyển PDF sang Word",
    ] {
        assert_eq!(query_kind(text), "unsupported", "{text}");
    }
    for (text, label) in [
        ("Lịch học hôm nay", "lessons"),
        ("Có thông báo học phí mới không?", "news"),
        ("Bài nào đang nháp?", "draft"),
        ("Mai thi môn gì?", "exams"),
    ] {
        assert_eq!(query_kind(text), label, "{text}");
    }
}

#[test]
fn historical_examples_do_not_create_actions() {
    for text in [
        "Thông báo nghỉ học ngày mai đã bị thu hồi.",
        "Video học online tuần trước chỉ để tham khảo.",
        "Ví dụ minh họa: nộp bài trước 17h ngày mai.",
        "Phòng đào tạo nghỉ học kỳ hè.",
    ] {
        assert!(analyze(text, Some(monday())).is_empty(), "{text}");
    }
    assert!(checklist("Không nộp ZIP", &["test.zip".into()])[0].contains("mục cấm"));
}

#[test]
fn part_of_day_today_maps_to_posted_date() {
    for text in [
        "Sáng nay lớp nghỉ học.",
        "Trưa nay lớp nghỉ học.",
        "Chiều nay lớp nghỉ học.",
        "Tối nay lớp nghỉ học.",
        "Đêm nay lớp nghỉ học.",
    ] {
        let got = analyze(text, Some(monday()));
        assert_eq!(got.len(), 1, "{text}");
        assert_eq!(got[0].date, "2026-12-21", "{text}");
        assert!(analyze(text, None)[0].date.is_empty(), "{text}");
    }
    assert!(
        analyze("Sáng nay ngày mai lớp nghỉ học.", Some(monday()))[0]
            .date
            .is_empty()
    );
    let lesson = [Fact {
        kind: "lesson".into(),
        text: "Toán".into(),
        date: "2026-12-21".into(),
        time: "13:00-15:00".into(),
    }];
    assert!(availability("Chiều nay có rảnh không?", monday(), &lesson).contains("12:00–13:00"));
}

#[test]
fn moved_phrase_keeps_leading_date_without_date_after_target() {
    hybrid::with_prediction(None, Some("room"), || {
        let got = analyze(
            "Thứ bảy tới buổi học sẽ dời qua phòng B2.1.",
            Some(monday()),
        );
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].kind, "room");
        assert_eq!(got[0].date, "2026-12-26");
    });
    let moved = analyze("Hạn nộp cũ 24/12, nay dời sang 27/12", Some(monday()));
    assert_eq!(moved[0].date, "2026-12-27");
    let invalid = analyze("Hạn nộp cũ 24/12, nay dời sang 29/02/2027", Some(monday()));
    assert!(invalid[0].date.is_empty());
}

#[test]
fn dung_and_huy_distinguish_safe_actions_from_blocks() {
    hybrid::with_prediction(None, Some("online"), || {
        let on_time = analyze(
            "Thứ hai tuần sau vào phòng học online đúng giờ nhé.",
            Some(monday()),
        );
        assert_eq!(on_time[0].kind, "online");
        assert_eq!(on_time[0].date, "2026-12-28");
        let meet = analyze("Lớp học tại nhà dùng Meet chiều nay.", Some(monday()));
        assert_eq!(meet[0].kind, "online");
        assert_eq!(meet[0].date, "2026-12-21");
    });
    let paused = analyze(
        "Tạm dừng giảng dạy lớp Xác suất trong ngày 26/11.",
        Some(monday()),
    );
    assert_eq!(paused[0].kind, "off");
    assert_eq!(paused[0].date, "2026-11-26");
    hybrid::with_prediction(None, Some("room"), || {
        assert!(
            analyze(
                "Đừng vội đến phòng E207 khi chưa có xác nhận.",
                Some(monday()),
            )
            .is_empty()
        );
        assert!(analyze("Hủy đổi phòng ngày mai.", Some(monday())).is_empty());
    });
    hybrid::with_prediction(None, Some("off"), || {
        assert!(analyze("Đừng nghỉ học mai.", Some(monday())).is_empty());
        assert_eq!(
            analyze("Tiết thực hành ngày mai bị hủy.", Some(monday()))[0].kind,
            "off"
        );
        assert!(analyze("Đã hủy lịch học bù.", Some(monday())).is_empty());
        assert!(analyze("Hủy đổi phòng ngày mai.", Some(monday())).is_empty());
        assert!(analyze("Cô đang xác minh ai đã báo hủy buổi sáng.", Some(monday())).is_empty());
    });
}

#[test]
fn academic_adjacent_oos_and_keyword_collisions() {
    for text in [
        "Giới hạn dung lượng tài khoản còn bao nhiêu?",
        "Còn nợ thư viện mấy quyển sách?",
        "Tin tuyển sinh năm ngoái đúng sự thật ko, kiểm chứng hộ",
        "Tìm tin tuyển dụng lập trình.",
    ] {
        assert_eq!(query_kind(text), "unsupported", "{text}");
    }
    assert_ne!(query_kind("Tìm bài giới thiệu phòng thí nghiệm."), "exams");
    hybrid::with_prediction(Some("news"), None, || {
        assert_eq!(query_kind("Thông báo hướng dẫn nhập học đâu?"), "news");
    });
    assert_eq!(query_kind("Tính số ngày từ lúc nhập học."), "unsupported");
    assert_eq!(query_kind("Có thông báo học phí mới không?"), "news");
}

#[test]
fn doc_reading_and_non_instruction_requirements_do_not_leak() {
    let reading = analyze("Hủy buổi đọc chuyên khảo chiều thứ tư nhé.", Some(monday()));
    assert_eq!(
        reading.iter().map(|r| r.kind.as_str()).collect::<Vec<_>>(),
        ["off"]
    );
    assert!(analyze("Phần phụ lục trong bài đọc không đánh số.", Some(monday())).is_empty());
    assert!(checklist("Nộp file DOC hoặc PDF.", &[]).len() == 1);
    hybrid::with_prediction(None, Some("requirement"), || {
        for text in [
            "Hôm qua thầy đã gửi slide PDF bài giảng.",
            "Dự kiến lớp sẽ nộp file PDF sau lễ.",
            "Nếu được duyệt thì lớp phải đính kèm video.",
            "Không có yêu cầu về định dạng.",
            "Hệ thống báo lỗi sai định dạng.",
            "Tệp ZIP đó không phải đề bài.",
            "Tệp trình chiếu có chèn đường dẫn sách điện tử.",
            "Báo cáo tuần đã đăng.",
        ] {
            assert!(analyze(text, Some(monday())).is_empty(), "{text}");
            assert!(checklist(text, &[]).is_empty(), "{text}");
        }
        assert_eq!(checklist("Báo cáo tối đa 10 trang.", &[]).len(), 1);
    });
    assert!(checklist("Không nộp ZIP.", &["a.zip".into()])[0].contains("mục cấm"));
    assert!(analyze("Nộp PDF trước 17h mai.", Some(monday())).len() == 2);
    assert!(checklist("Video nếu có.", &[])[0].contains("Tùy chọn"));
    assert!(checklist("Đặt tên MSSV_HoTen.zip", &["x.zip".into()])[0].contains("Đối chiếu"));
    hybrid::with_prediction(None, Some("other"), || {
        assert!(analyze(
            "Bộ slide giới thiệu đồ án tốt nghiệp có trích dẫn một số lỗi đặt tên biến phổ biến của các khóa trước.",
            Some(monday()),
        )
        .is_empty());
    });
}

#[test]
fn query_free_lessons_open_oos_are_rejected() {
    for text in [
        "Cuối tuần rảnh đi đâu chơi?",
        "Khi nào thầy cô rảnh?",
        "Làm sao đồng bộ thời khóa biểu lên Google Calendar?",
        "Quá hạn nộp bài có bị trừ điểm không?",
        "Lịch học kỳ sau khi nào mở?",
        "Điều kiện xét học bổng cần GPA bao nhiêu?",
        "widget countdown đếm ngược ngày nộp đồ án trên desktop",
        "nghỉ tết theo lịch học toàn trường năm nay từ ngày nào ạ",
    ] {
        assert_eq!(query_kind(text), "unsupported", "{text}");
    }
    hybrid::with_prediction(Some("unsupported"), None, || {
        assert_eq!(
            query_kind("tool check đạo văn free trước khi nộp bài tập lớn"),
            "unsupported"
        );
    });
    assert_eq!(query_kind("Chiều thứ Sáu có rảnh không?"), "free");
    assert_eq!(query_kind("Lịch học hôm nay"), "lessons");
    assert_eq!(query_kind("Còn bài nào chưa nộp?"), "open");
    assert_eq!(query_kind("Có thông báo xét học bổng mới không?"), "news");
}

#[test]
fn free_third_party_venue_oos_and_notice_quality_constraints() {
    for text in [
        "Thầy hướng dẫn rảnh lúc nào?",
        "Phòng họp nhóm có giờ trống chiều nay không?",
        "Sân bóng đá mini tối nay còn giờ trống không?",
        "Cô trợ giảng có rảnh sau ăn trưa không?",
    ] {
        assert_eq!(query_kind(text), "unsupported", "{text}");
    }
    assert_eq!(query_kind("Chiều thứ Sáu có rảnh không?"), "free");
    hybrid::with_prediction(Some("free"), None, || {
        assert_eq!(query_kind("Hôm nay lúc nào tiện gặp thầy?"), "free");
        assert_eq!(query_kind("Hôm nay chèn được hai giờ tự học?"), "free");
        assert_eq!(query_kind("Mai rảnh trước giờ vào phòng máy?"), "free");
    });
    hybrid::with_prediction(None, Some("requirement"), || {
        assert_eq!(
            checklist(
                "Gói nộp phần mềm bắt buộc có thư mục tests chứa bộ kiểm thử.",
                &[]
            )
            .len(),
            1
        );
        assert_eq!(
            checklist("Notebook phải chạy từ đầu không lỗi.", &[]).len(),
            1
        );
        assert_eq!(
            checklist("Chạy lại ít nhất ba lần để tính trung bình.", &[]).len(),
            1
        );
        assert!(checklist("Chưa cần ZIP.", &[]).is_empty());
        assert!(analyze("Không cần nộp bài trước ngày mai.", Some(monday())).is_empty());
    });
}

#[test]
fn query_retrieval_strips_conversational_fillers_and_keeps_identifiers() {
    let make = |kind: &str, text: &str, date: &str, time: &str| Fact {
        kind: kind.into(),
        text: text.into(),
        date: date.into(),
        time: time.into(),
    };
    let lessons = [
        make(
            "lesson",
            "Cấu trúc dữ liệu C203",
            "2026-12-22",
            "15:00-16:30",
        ),
        make(
            "lesson",
            "Kỹ thuật lập trình A305",
            "2026-12-22",
            "12:30-14:00",
        ),
        make(
            "lesson",
            "Thiết kế giao diện UX202 E301",
            "2026-12-25",
            "18:00-19:30",
        ),
        make(
            "lesson",
            "Kinh tế vi mô ECO210 A104",
            "2026-12-25",
            "17:30-19:00",
        ),
        make(
            "lesson",
            "Bản vẽ kỹ thuật DRW101 B101",
            "2026-12-23",
            "07:30-09:00",
        ),
        make(
            "lesson",
            "Nhà nước và pháp luật LAW101 A101",
            "2026-12-23",
            "09:30-11:00",
        ),
    ];
    assert_eq!(
        ask("Chiều mai có tiết gì không?", monday(), &lessons),
        [1, 0]
    );
    assert_eq!(
        ask("Tối thứ Sáu tuần này còn ca học nào?", monday(), &lessons),
        [2]
    );
    assert_eq!(ask("Lịch học Kinh tế vi mô", monday(), &lessons), [3]);
    assert_eq!(ask("Lịch học Bản vẽ", monday(), &lessons), [4]);
    assert_eq!(ask("Lịch học Nhà nước", monday(), &lessons), [5]);
    assert!(ask("Lịch học XYZ999", monday(), &lessons).is_empty());
    assert_eq!(query_kind("Chiều mai có thời tiết gì?"), "unsupported");

    let work = [
        make("open", "Bài tập ngắn CS204", "2026-12-22", "23:59"),
        make("draft", "Báo cáo lab ENG102", "2026-12-22", "18:00"),
        make("open", "Thiết kế ERD DB215", "2026-12-24", "20:00"),
        make(
            "draft",
            "Truy vấn SQL nâng cao DB215",
            "2026-12-27",
            "22:00",
        ),
        make("draft", "Đặc tả yêu cầu SE301", "2026-12-23", "18:00"),
        make("draft", "Sơ đồ UML SE301", "2026-12-26", "23:59"),
        make("draft", "Lab 02 An toàn thông tin", "2026-12-25", "23:59"),
        make("draft", "Lab 20 An toàn thông tin", "2026-12-25", "23:59"),
        make(
            "submitted",
            "Thuật toán tìm kiếm AI402",
            "2026-12-18",
            "23:59",
        ),
        make("submitted", "Học tăng cường AI402", "2026-12-21", "08:15"),
        make(
            "open",
            "Bài nhóm: Thiết kế VLAN NET220",
            "2026-12-24",
            "21:00",
        ),
        make(
            "draft",
            "Bài nhóm: Cấu hình router NET220",
            "2026-12-29",
            "22:00",
        ),
        make("news", "Đổi giờ trực thư viện", "2026-12-22", "09:00"),
        make("news", "Mở đăng ký thực tập", "2026-12-24", "08:00"),
        make("news", "Dời buổi phụ đạo PHY105", "2026-12-23", "16:00"),
        make("open", "Nộp notebook .ipynb DS310", "2026-12-24", "23:59"),
        make("unknown", "Quy định đặt tên DS310", "2026-12-22", "12:00"),
        make("unknown", "Hướng dẫn Lab 04", "2026-12-22", "09:00"),
        make("open", "Yêu cầu Lab 14", "2026-12-25", "23:59"),
        make("draft", "Báo cáo Lab 40", "2026-12-26", "23:59"),
    ];
    assert_eq!(
        ask("Tối mai có hạn bài nào phải nộp?", monday(), &work),
        [1, 0]
    );
    assert_eq!(
        ask("Còn bài tập môn DB215 nào chưa xong?", monday(), &work),
        [2, 3]
    );
    assert_eq!(
        ask("Bài nào đang soạn nháp môn SE301?", monday(), &work),
        [4, 5]
    );
    assert_eq!(
        ask("Mình có bản nháp Lab 2 nào chưa gửi?", monday(), &work),
        [6]
    );
    assert_eq!(
        ask("Bài môn AI402 nào đã nộp xong?", monday(), &work),
        [8, 9]
    );
    assert_eq!(
        ask("bai nhom mon NET220 con dang mo", monday(), &work),
        [10, 11]
    );
    assert_eq!(
        ask("Có thông báo mới nào từ trường không?", monday(), &work),
        [13, 14, 12]
    );
    assert_eq!(ask("Tin mới về môn PHY105", monday(), &work), [14]);
    assert_eq!(
        ask("Yêu cầu nộp bài môn DS310 gồm những gì?", monday(), &work),
        [16, 15]
    );
    assert_eq!(ask("Xem lại yêu cầu của Lab 4", monday(), &work), [17]);
}

#[test]
fn checklist_ban_scoping_dot_extensions_and_optional_attachments() {
    let exe_hit = checklist(
        "Không nộp file .exe trong gói bài tập nộp lên hệ thống.",
        &["report.pdf".into(), "solver.exe".into(), "main.py".into()],
    );
    assert_eq!(exe_hit.len(), 1);
    assert!(
        exe_hit[0].starts_with("Kiểm tra lại mục cấm:"),
        "{exe_hit:?}"
    );

    let log_safe = checklist(
        "Không nộp file .log kèm theo mã nguồn bài thực hành.",
        &["app.py".into(), "readme.txt".into(), "report.pdf".into()],
    );
    assert_eq!(log_safe.len(), 1);
    assert!(
        log_safe[0].starts_with("Mục cấm, cần đối chiếu:"),
        "{log_safe:?}"
    );

    let log_hit = checklist(
        "Không nộp file .log kèm theo mã nguồn bài thực hành.",
        &["app.py".into(), "debug.log".into()],
    );
    assert!(
        log_hit[0].starts_with("Kiểm tra lại mục cấm:"),
        "{log_hit:?}"
    );

    let tmp_safe = checklist(
        "Không nén file .tmp vào tệp .zip nộp bài.",
        &["submit.zip".into()],
    );
    assert!(
        tmp_safe[0].starts_with("Mục cấm, cần đối chiếu:"),
        "{tmp_safe:?}"
    );

    let tmp_hit = checklist(
        "Không nén file .tmp vào tệp .zip nộp bài.",
        &["submit.zip".into(), "cache.tmp".into()],
    );
    assert!(
        tmp_hit[0].starts_with("Kiểm tra lại mục cấm:"),
        "{tmp_hit:?}"
    );

    let rar_hit = checklist("Không nén vào file .rar.", &["final.rar".into()]);
    assert!(
        rar_hit[0].starts_with("Kiểm tra lại mục cấm:"),
        "{rar_hit:?}"
    );

    let opt_text = "Có thể đính kèm thêm file ảnh .png minh họa kết quả nếu cần thiết.";
    let opt_rows = checklist(opt_text, &["report.pdf".into(), "chart.png".into()]);
    assert_eq!(opt_rows.len(), 1);
    assert!(opt_rows[0].starts_with("Tùy chọn:"), "{opt_rows:?}");
    let opt_findings = analyze(opt_text, Some(monday()));
    assert_eq!(opt_findings.len(), 1);
    assert_eq!(opt_findings[0].kind, "requirement");
    assert!(opt_findings[0].date.is_empty());

    hybrid::with_prediction(None, Some("requirement"), || {
        let rows = checklist(
            "Cấm đưa tệp bí mật nội bộ lên cổng bài nộp.",
            &["report.pdf".into()],
        );
        assert_eq!(rows.len(), 1);
        assert!(rows[0].starts_with("Mục cấm, cần đối chiếu:"), "{rows:?}");
    });
}

#[test]
fn notice_undated_duoc_nghi_conditional_truong_hop_and_reference_files() {
    let off = analyze("Thứ Sáu tuần này cả lớp được nghỉ nhé.", None);
    assert_eq!(off.len(), 1);
    assert_eq!(off[0].kind, "off");
    assert!(off[0].date.is_empty());

    assert!(
        analyze(
            "Hôm kia lớp chỉ được nghỉ giải lao thêm ít phút.",
            Some(monday())
        )
        .is_empty()
    );
    assert!(analyze("Lớp được nghỉ giải lao 15 phút.", Some(monday())).is_empty());

    hybrid::with_prediction(None, Some("room"), || {
        assert!(
            analyze(
                "Trường hợp máy chiếu phòng A201 hỏng hẳn mới tạm dời sang phòng khác.",
                Some(monday()),
            )
            .is_empty()
        );
    });
    hybrid::with_prediction(None, Some("requirement"), || {
        assert_eq!(
            checklist("Phải kiểm thử cả trường hợp trùng bản ghi.", &[]).len(),
            1
        );
        assert!(
            analyze(
                "File đính kèm slide_chuong5.pdf và bo_du_lieu.zip chỉ dùng để đọc tham khảo thêm.",
                Some(monday()),
            )
            .is_empty()
        );
    });
}

#[test]
fn notice_cancellation_makeup_and_room_evidence() {
    let cancelled = "Ca thực hành Java tối mai tạm hủy, các bạn không cần đến lớp";
    let a = analyze(cancelled, Some(monday()));
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].kind, "off");
    assert_eq!(a[0].quote, cancelled);
    assert_eq!(a[0].date, "2026-12-22");
    for text in [
        "Ngày mai lớp học bù cho buổi bị mất tuần trước lúc 15h.",
        "Do nghỉ hôm qua, lớp sẽ học bù vào ngày mai lúc 15h.",
    ] {
        let a = analyze(text, Some(monday()));
        assert_eq!(a.len(), 1, "{text}");
        assert_eq!(a[0].kind, "makeup");
        assert_eq!(a[0].date, "2026-12-22");
        assert_eq!(a[0].time, "15:00");
    }
    hybrid::with_prediction(None, Some("other"), || {
        let a = analyze(
            "Ngày mai lớp chuyển từ phòng 101 sang phòng 204 lúc 16h.",
            None,
        );
        assert_eq!(a[0].kind, "room");
        assert!(a[0].date.is_empty());
        assert_eq!(a[0].time, "16:00");
    });
    for text in [
        "Ca học ngày mai không tạm hủy.",
        "Ca thực hành tạm hủy đăng ký.",
        "Nếu ca thực hành tạm hủy, các bạn không cần đến lớp.",
        "Hôm qua lớp đã học bù cho buổi nghỉ tuần trước.",
        "Tuần trước lớp học bù xong rồi.",
        "Chưa chuyển từ phòng 101 sang phòng 204.",
    ] {
        assert!(analyze(text, Some(monday())).is_empty(), "{text}");
    }
}

#[test]
fn roster_and_attachment_checks_are_not_fact_lookups() {
    for text in [
        "Bài nhóm CS410 có những ai tham gia?",
        "Cho mình danh sách thành viên nhóm Lab 4",
        "File Lab 3 mình gửi đã đúng định dạng chưa?",
        "Xem giúp tệp của em có thiếu trang nào không?",
        "Kiểm tra nội dung file bài tập giúp mình",
    ] {
        assert_eq!(query_kind(text), "unsupported", "{text}");
    }
    assert_eq!(query_kind("Bài nhóm CS410 còn hạn đến khi nào?"), "group");
    assert_eq!(query_kind("Lab 3 yêu cầu nộp file gì?"), "requirements");
}

#[test]
fn retry_is_bound_to_the_requested_course_lab_and_date() {
    let facts = [
        ("CS410 Lab 2", "2026-12-22"),
        ("CS410 Lab 20", "2026-12-22"),
        ("CS4101 Lab 2", "2026-12-22"),
        ("CS410 Lab 2", "2026-12-21"),
    ]
    .map(|(text, date)| Fact {
        kind: "open".into(),
        text: text.into(),
        date: date.into(),
        time: "09:00".into(),
    });
    let q = "Nếu tiện xem giúp mình deadline Lab 2 CS410 ngày mai với";
    assert_eq!(ask(q, monday(), &facts), [0]);
    assert!(ask(q, monday(), &facts[1..]).is_empty());
    assert!(
        ask(
            "Nếu tiện xem giúp mình deadline Lab 2 CS410 nâng cao ngày mai",
            monday(),
            &facts
        )
        .is_empty()
    );
}

#[test]
fn news_retry_distinguishes_student_cards_from_students() {
    let facts = ["Lịch nhận thẻ sinh viên", "Lịch tiếp sinh viên"].map(|text| Fact {
        kind: "news".into(),
        text: text.into(),
        date: monday().to_string(),
        time: "".into(),
    });
    assert_eq!(
        ask("Làm ơn xem thông báo về thẻ sinh viên", monday(), &facts),
        [0]
    );
    assert!(
        ask(
            "Làm ơn xem thông báo về thẻ sinh viên",
            monday(),
            &facts[1..]
        )
        .is_empty()
    );
}
