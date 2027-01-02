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

#[test]
fn student_shorthand_and_followups() {
    let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let now = today.and_hms_opt(12, 0, 0).unwrap();
    let facts: Vec<_> = [
        ("lesson", "Cơ sở dữ liệu", "2026-12-22", "08:00-10:00"),
        ("exam", "Toán", "2026-12-29", "14:00"),
        (
            "open",
            "Lab 3 Cơ sở dữ liệu bài nhóm",
            "2026-12-24",
            "15:00",
        ),
        ("open", "Lab 3 Công nghệ phần mềm", "2026-12-22", "18:00"),
        ("draft", "Bài nhóm Toán", "2026-12-23", "17:00"),
        ("open", "Bài nhóm Anh", "2026-12-21", "08:00"),
        ("submitted", "Lab 4 Cơ sở dữ liệu", "2026-12-24", "17:00"),
        ("open", "Bài nhóm Toán", "2026-12-30", "17:00"),
    ]
    .into_iter()
    .map(|(kind, text, date, time)| Fact {
        kind: kind.into(),
        text: text.into(),
        date: date.into(),
        time: time.into(),
    })
    .collect();
    for (q, expected) in [
        ("mai hc j?", vec![0]),
        ("tuần sau thi môn j z", vec![1]),
        ("cnpm còn bài gì ko", vec![3]),
        ("lab 3 môn db cần nộp j?", vec![2]),
        ("lab 9 môn db cần nộp j?", vec![]),
        ("còn dl nào chưa submit?", vec![2, 3, 4, 5, 7]),
        ("lab 3 CS999 cần nộp j?", vec![]),
        ("ai đã xem bài của mình?", vec![]),
    ] {
        let mut got = ask(q, today, &facts);
        got.sort_unstable();
        assert_eq!(got, expected, "{q} ({})", query_kind(q));
    }
    assert_eq!(query_kind("chiều t5 có trống ko"), "free");
    let select = |rows: &[Fact], indices: Vec<usize>| {
        indices
            .into_iter()
            .map(|i| rows[i].clone())
            .collect::<Vec<_>>()
    };
    let week = select(&facts, ask("Tuần này còn deadline nào?", today, &facts));
    assert_eq!(week.len(), 4);
    let groups = select(&week, follow_up("Chỉ hiện bài nhóm thôi.", now, &week));
    assert_eq!(groups.len(), 3);
    for q in [
        "Chỉ hiện bài nhóm thôi.",
        "Cái nào gần nhất?",
        "Bài đó cần nộp gì?",
    ] {
        assert!(is_follow_up(q));
    }
    for q in [
        "mai hc j?",
        "Tuần sau thi môn gì?",
        "Lab 3 môn DB cần nộp gì?",
        "Còn deadline nào?",
    ] {
        assert!(!is_follow_up(q));
    }
    assert!(asks_requirements("Bài đó cần nộp gì?"));
    assert_eq!(
        select(&groups, follow_up("Chỉ môn CSDL", now, &groups)),
        [facts[2].clone()]
    );
    assert_eq!(query_kind("Cần nộp những gì?"), "requirements");
    let nearest = select(&groups, follow_up("Cái nào gần nhất?", now, &groups));
    assert_eq!(nearest, [facts[4].clone()]);
    assert_eq!(follow_up("Cần nộp những gì?", now, &nearest), [0]);
    assert!(follow_up("Cái nào gần nhất?", now, &[]).is_empty());
}

#[test]
fn hidden_deadlines_keep_evidence_and_never_reuse_an_old_clock() {
    for (text, date, time) in [
        ("Hạn nộp Lab 2:\n17h ngày 25/12/2026", "2026-12-25", "17:00"),
        (
            "Gia hạn nộp Lab 1 từ 22/12 đến 17h 29/12",
            "2026-12-29",
            "17:00",
        ),
        ("Hạn đăng ký:\nThứ Sáu tuần này", "2026-12-25", ""),
        ("Lab 2 được gia hạn đến 18h 27/12", "2026-12-27", "18:00"),
        ("Hạn nộp 17h 23/12 dời sang 25/12", "2026-12-25", ""),
        (
            "Đính chính: hạn nộp mới của Lab 3 là 18h ngày 26/12",
            "2026-12-26",
            "18:00",
        ),
        (
            "Hạn nộp 23/12 lúc 9h, hạn mới 27/12 lúc 16h",
            "2026-12-27",
            "16:00",
        ),
    ] {
        let got = analyze(text, Some(monday()));
        let tasks: Vec<_> = got.iter().filter(|f| f.kind == "task").collect();
        assert_eq!(tasks.len(), 1, "{text}: {got:?}");
        let f = tasks[0];
        assert_eq!((&*f.date, &*f.time, &*f.quote), (date, time, text));
    }
    for text in [
        "Đã huỷ hạn nộp Lab 2 ngày 24/12",
        "Dự kiến gia hạn Lab 2 đến 24/12",
        "Không gia hạn nộp bài đến 28/12",
        "Xin gia hạn nộp bài đến 28/12",
        "Hạn nộp:\n\nNgày 24/12",
        "Deadline:\nNgày mai lớp nghỉ học",
    ] {
        assert!(
            !analyze(text, Some(monday()))
                .iter()
                .any(|f| f.kind == "task" && !f.date.is_empty()),
            "{text}"
        );
    }
    assert!(
        analyze("Hạn nộp:\nNgày mai", None)
            .iter()
            .all(|f| f.date.is_empty())
    );
}

#[test]
fn student_queries_v18_to_v21() {
    set_edge_ai_enabled(true);
    let today = monday();
    let rows = [
        ("lesson", "Toán", "2026-12-22"),
        ("lesson", "CS230", "2026-12-21"),
        ("exam", "Cơ sở dữ liệu", "2026-12-29"),
        ("open", "Lab 3 CS230 · Hàng đợi", "2026-12-22"),
        ("open", "Lab 3 MA230 · Ngăn xếp", "2026-12-22"),
        ("open", "Lab 4 CS230 · Hàng đợi", "2026-12-23"),
        (
            "draft",
            "Lab 7 CS201 · Tìm đường đi ngắn nhất",
            "2026-12-22",
        ),
    ]
    .map(|(kind, text, date)| Fact {
        kind: kind.into(),
        text: text.into(),
        date: date.into(),
        time: "08:00".into(),
    });
    for (q, kind, expected) in [
        ("mai t có phải lên trường k", "lessons", vec![0]),
        ("nay có tiết nào buổi chiều hong", "lessons", vec![]),
        ("môn csdl tuần tới thi chưa", "exams", vec![2]),
        ("còn cái dl nào sắp cháy ko", "open", vec![3, 4, 5, 6]),
        ("Lịch hocc hôm nay", "lessons", vec![1]),
        ("Lab 3 CS230 FIFO cần nộp gì?", "requirements", vec![3]),
        ("Bài nháp shortest path ngày mai", "draft", vec![6]),
        ("Lab 3 CS230 LIFO cần nộp gì?", "requirements", vec![]),
        ("Lab 3 MA230 FIFO cần nộp gì?", "requirements", vec![]),
        ("Lab 4 CS230 FIFO mai cần nộp gì?", "requirements", vec![]),
        ("Ai đã đọc thông báo của mình?", "unsupported", vec![]),
        ("Thầy chấm bài chưa?", "unsupported", vec![]),
    ] {
        let mut got = ask(q, today, &rows);
        got.sort_unstable();
        assert_eq!((query_kind(q), got), (kind.to_owned(), expected), "{q}");
    }
}

#[test]
fn clarify_lab_by_short_course_name_then_keep_only_the_selected_row() {
    set_edge_ai_enabled(true);
    let courses: [String; 2] = ["Lập trình web".into(), "Cơ sở dữ liệu".into()];
    assert!(chat::ambiguous("Lab 3 hạn khi nào?", 2));
    assert!(!chat::ambiguous("Lab 3", 1));
    assert!(chat::explicit_course("mai học CSDL không?", &courses[1]));
    assert!(!chat::explicit_course("mai học gì?", &courses[1]));
    let picked = chat::plan("CSDL á", "open", &courses, "", "");
    assert_eq!(picked.pick, Some(1));
    assert_eq!(picked.course, courses[1]);
    let one = &courses[1..];
    let again = chat::plan(
        "cái bài lúc nãy hạn bao giờ ấy nhỉ?",
        "open",
        one,
        "",
        &picked.course,
    );
    assert_eq!(again.pick, Some(0), "{}", again.query);
    let req = chat::plan("cần nộp gì?", "open", one, "", &picked.course);
    assert_eq!(req.kind, "requirements");
    assert!(req.follow || req.pick == Some(0));
    let both = ["Cơ sở dữ liệu".into(), "Cơ sở dữ liệu".into()];
    let ambiguous = chat::plan("CSDL", "requirements", &both, "", "");
    assert!(ambiguous.pick.is_none() && !ambiguous.prompt.is_empty());
    assert!(chat::plan("CS999", "open", &courses, "", "").pick.is_none());
}

#[test]
fn study_actions_do_not_become_lookups() {
    set_edge_ai_enabled(true);
    for text in [
        "Đăng ký lớp học",
        "Nhắc nhở giờ học",
        "Xin đổi lịch học ngày mai",
        "Xoá tin trường",
        "Chuyển bản nháp sang PDF",
    ] {
        assert_eq!(query_kind(text), "unsupported", "{text}");
    }
    assert_eq!(query_kind("Có tin đăng ký học phần nào?"), "news");
}

#[test]
fn multi_constraint_requests_and_topic_disambiguation() {
    set_edge_ai_enabled(true);
    let rows = [
        ("exam", "Quản trị doanh nghiệp · B2", "2026-12-28"),
        ("exam", "Quản trị doanh nghiệp · B2", "2026-12-30"),
        ("lesson", "Quản trị doanh nghiệp · B2", "2026-12-22"),
        (
            "open",
            "Lab 09 · Cấu trúc dữ liệu\nSắp xếp trộn",
            "2026-12-23",
        ),
        (
            "open",
            "Lab 09 · Cấu trúc dữ liệu\nSắp xếp nhanh",
            "2026-12-23",
        ),
        (
            "submitted",
            "Lab 09 · Cấu trúc dữ liệu\nSắp xếp trộn",
            "2026-12-23",
        ),
    ]
    .map(|(kind, text, date)| Fact {
        kind: kind.into(),
        text: text.into(),
        date: date.into(),
        time: "13:00".into(),
    });
    for (q, expected) in [
        ("tuần sau trừ thứ 2 ra thì thi hôm nào", vec![1]),
        ("Lịch thi QTDN tuần sau ngoại trừ thứ tư", vec![0]),
        ("mai t có phải lên trường ko hay được nghỉ", vec![2]),
        ("còn bài nào chưa nộp mà sắp hết hạn", vec![3, 4]),
        ("deadline Lab 9 merge sort", vec![3]),
        ("Lab 9 quicksort đã nộp", vec![]),
        ("deadline Lab 9 merge sort IT789", vec![]),
        ("deadline Lab 8 quicksort", vec![]),
    ] {
        assert_eq!(
            ask(q, monday(), &rows),
            expected,
            "{q} => {} / {}",
            query::query_text(q),
            query_kind(q)
        );
    }
}

#[test]
fn course_switch_and_repair_in_conversation() {
    set_edge_ai_enabled(true);
    let names = ["CSDL".into(), "Java".into()];
    let p = chat::plan("Ý mình là ngày mai", "lessons", &names, "", "Java");
    assert_eq!((p.kind.as_str(), p.course.as_str()), ("lessons", "Java"));
    let p = chat::plan("Thế còn môn Java?", "requirements", &names, "", "CSDL");
    assert_eq!(p.kind, "open");
    assert!(p.query.contains("java") && p.course.is_empty() && !p.follow);
    let p = chat::plan("cần nộp gì", "open", &names, "", "");
    assert!(!p.prompt.is_empty());
    let p = chat::plan("2", "open", &names, "cần nộp gì", "");
    assert_eq!((p.pick, p.kind.as_str()), (Some(1), "requirements"));
    assert!(
        chat::personalized("Gọi môn này là code", "open", &names, "", "", true)
            .prompt
            .contains("dữ liệu")
    );
}

#[test]
fn cross_faculty_topics_must_remain_separate() {
    set_edge_ai_enabled(true);
    let samples = [
        ("quicksort", "Sắp xếp nhanh"),
        ("eigenvalue", "Trị riêng"),
        ("refraction", "Khúc xạ"),
        ("bandwidth", "Băng thông"),
        ("tensile strength", "Độ bền kéo"),
        ("covalent bond", "Liên kết cộng hóa trị"),
        ("photosynthesis", "Quang hợp"),
        ("groundwater", "Nước dưới đất"),
        ("carbon footprint", "Dấu chân carbon"),
        ("flipped classroom", "Lớp học đảo ngược"),
    ];
    let facts = samples.map(|(_, title)| Fact {
        kind: "open".into(),
        text: format!("Bài 1 · {title}"),
        date: monday().to_string(),
        time: "15:30".into(),
    });
    for (index, (query, _)) in samples.iter().enumerate() {
        assert_eq!(
            ask(&format!("deadline {query}"), monday(), &facts),
            [index],
            "{query}"
        );
    }
}

#[test]
fn initials_do_not_cross_course_and_description() {
    let rows = [
        "Địa chất thủy văn · P305",
        "Đồ họa · DCTV1\nĐịa chất thủy văn",
    ]
    .map(|s| Fact {
        kind: "lesson".into(),
        text: s.into(),
        date: monday().to_string(),
        time: "08:00".into(),
    });
    assert_eq!(ask("Lịch học ĐCTV", monday(), &rows), [0]);
}

// This driver receives only questions and the synthetic calendar. The
// independent answer key is kept in the external scorer.
#[test]
#[ignore = "Offline chat evaluation using synthetic sessions only"]
fn eval_chat() {
    use serde_json::{Value, json};
    use std::io::Write;
    let Ok(input) = std::env::var("LUMUS_CHAT_IN") else {
        return;
    };
    let output = std::env::var("LUMUS_CHAT_OUT").unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create_new(output).unwrap());
    set_edge_ai_enabled(true);
    assert!(edge_ai_ready());
    for line in std::fs::read_to_string(input).unwrap().lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let today: NaiveDate = row["today"].as_str().unwrap().parse().unwrap();
        let raw = row["facts"].as_array().unwrap();
        let facts: Vec<_> = raw
            .iter()
            .map(|r| Fact {
                kind: r[0].as_str().unwrap().into(),
                text: r[1].as_str().unwrap().into(),
                date: r[2].as_str().unwrap().into(),
                time: r[3].as_str().unwrap().into(),
            })
            .collect();
        let course = |i: usize| raw[i][4].as_str().unwrap().to_string();
        let mut catalog = chat::Catalog::default();
        for (i, item) in raw.iter().enumerate() {
            catalog.add(&course(i), item[5].as_str().unwrap_or(""));
        }
        let mut history: Vec<(String, String, Vec<usize>, String, bool)> = vec![];
        let mut pending = "";
        let mut result = vec![];
        for q in row["turns"].as_array().unwrap() {
            let text = q.as_str().unwrap();
            let prior = if chat::reselect(text) {
                history
                    .iter()
                    .rev()
                    .find(|h| !h.4 || h.2.len() != 1)
                    .filter(|h| h.2.len() > 1)
                    .or(history.last())
            } else {
                history.last()
            };
            let (previous, focus, prior_ids) = prior
                .map(|(k, c, v, ..)| (k.as_str(), c.as_str(), v.as_slice()))
                .unwrap_or(("", "", &[]));
            let courses: Vec<_> = prior_ids.iter().copied().map(course).collect();
            let prior_query = prior.map_or("", |h| h.3.as_str());
            let mut p = chat::plan_turn(
                text,
                previous,
                prior_query,
                &courses,
                pending,
                focus,
                true,
                &catalog,
            );
            let names = catalog.course_names(&mut p, text);
            if !p.prompt.is_empty() {
                if pending.is_empty() {
                    pending = text;
                }
                result.push(json!(["clarify", []]));
                continue;
            }
            pending = "";
            let ids: Vec<usize> = if let Some(n) = p.pick {
                prior_ids.get(n as usize).copied().into_iter().collect()
            } else {
                let source: Vec<_> = (0..facts.len())
                    .filter(|i| {
                        let lesson_code = if facts[*i].kind == "lesson" {
                            raw[*i][5].as_str()
                        } else {
                            None
                        };
                        (!p.follow || prior_ids.contains(i))
                            && p.matches_course(&names, &course(*i), lesson_code)
                    })
                    .collect();
                let subset: Vec<_> = source.iter().map(|&i| facts[i].clone()).collect();
                let hits = if p.follow {
                    follow_up(&p.query, today.and_hms_opt(6, 0, 0).unwrap(), &subset)
                } else {
                    ask(&p.query, today, &subset)
                };
                hits.iter().map(|&i| source[i]).collect()
            };
            let mut focus = p.course;
            if focus.is_empty()
                && let Some(&i) = ids.first()
                && ids.iter().all(|&j| course(j) == course(i))
                && chat::explicit_course(text, &course(i))
            {
                focus = course(i);
            }
            result.push(json!([p.kind, ids]));
            let query = if p.pick.is_some() {
                prior_query.to_owned()
            } else {
                p.query
            };
            history.push((p.kind, focus, ids, query, p.pick.is_some() || p.follow));
        }
        writeln!(out, "{}", json!({"id":row["id"], "steps":result})).unwrap();
    }
}

#[test]
fn explicit_course_binds_before_removing_fillers() {
    set_edge_ai_enabled(true);
    let facts = [
        "Cơ học",
        "Mô hình hóa sinh thái",
        "Biến đổi khí hậu",
        "Hóa vô cơ",
        "Kinh tế vi mô",
        "Kinh tế vĩ mô",
    ]
    .map(|course| Fact {
        kind: "open".into(),
        text: format!("Bài 1 · {course}\nGiáo trình Cơ học"),
        date: monday().to_string(),
        time: "08:00".into(),
    });
    for (i, q) in [
        "Cơ học",
        "Mô hình hóa sinh thái",
        "Biến đổi khí hậu",
        "Hóa vô cơ",
        "Kinh tế vi mô",
        "Kinh tế vĩ mô",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            ask(&format!("Deadline môn {q}"), monday(), &facts),
            [i],
            "{q}"
        );
    }
    assert!(chat::reselect("Ý mình là bài thứ hai"));
    assert!(!chat::reselect("Còn môn Java?"));
}

#[test]
fn local_catalog_disambiguates_before_retrieval() {
    set_edge_ai_enabled(true);
    let mut cat = chat::Catalog::default();
    cat.add("Xử lý tín hiệu số", "ET209");
    cat.add("Sinh học phân tử", "");
    cat.add("Sinh học phát triển", "");
    cat.link(&[
        ("Sinh học phân tử".into(), "BIO12345".into()),
        ("Môn không đăng ký".into(), "XY777".into()),
    ]);
    let plan = |q: &str, pending: &str| chat::catalogued(q, "", &[], pending, "", true, &cat);
    for q in [
        "Sáng mai XLTHS học mấy giờ?",
        "mai học môn xử lý tín hiẹu số?",
        "Mai lịch học digital signal processing",
        "Lịch học ET209 mai",
    ] {
        let p = plan(q, "");
        assert_eq!(p.kind, "lessons", "{q} => {}", p.query);
        assert_eq!(p.course, "Xử lý tín hiệu số", "{q}");
        assert!(normalize(&p.query).contains("mai"));
    }
    let q = "Lịch thi SHPT tuần tới?";
    let first = plan(q, "");
    assert!(
        first.prompt.contains("Sinh học phân tử") && first.prompt.contains("Sinh học phát triển")
    );
    let chosen = plan("Sinh học phân tử", q);
    assert_eq!(
        (chosen.course.as_str(), chosen.kind.as_str()),
        ("Sinh học phân tử", "exams")
    );
    assert!(normalize(&chosen.query).contains("tuan toi"));
    assert_eq!(plan("Deadline BIO12345", "").course, "Sinh học phân tử");
    assert!(plan("Deadline XY777", "").course.is_empty());
    assert!(plan("Deadline ET2090", "").course.is_empty());
    assert_eq!(plan("Nộp bài hộ mình môn XLTHS", "").kind, "unsupported");
}

#[test]
fn subject_embedding_and_evidence_are_grounded() {
    set_edge_ai_enabled(true);
    let rows = [
        "Công suất · Báo cáo về đường truyền",
        "Mạch LC · Bài tập về đường truyền",
    ]
    .map(|title| Fact {
        kind: "open".into(),
        text: title.into(),
        date: monday().to_string(),
        time: "18:30".into(),
    });
    assert_eq!(
        faculty::equivalent("report on transmission line"),
        Some("bao cao ve duong truyen")
    );
    assert_eq!(
        ask("deadline report on transmission line", monday(), &rows),
        [0]
    );
    assert!(
        ask(
            "deadline report on transmission line ngày mai",
            monday(),
            &rows
        )
        .is_empty()
    );
    assert!(
        ask(
            "deadline report on transmission line ET989",
            monday(),
            &rows
        )
        .is_empty()
    );
    assert!(
        chat::evidence_note("lessons", false, &[])
            .unwrap()
            .contains("đồng bộ")
    );
    assert!(chat::evidence_note("open", true, &rows).is_none());
    let records = ["Quang học · P209", "Quang học · A302"].map(|name| Fact {
        kind: "lesson".into(),
        text: name.into(),
        date: monday().to_string(),
        time: "08:30".into(),
    });
    assert!(
        chat::evidence_note("lessons", true, &records)
            .unwrap()
            .contains("khác nhau")
    );
    set_edge_ai_enabled(false);
    assert!(faculty::equivalent("report on transmission line").is_none());
}

#[test]
fn catalogue_accepts_full_course_name_with_an_isolated_typo() {
    let mut cat = chat::Catalog::default();
    cat.add("Vật lý nguyên tử", "");
    let p = chat::catalogued("lịch thi vật lý ngyuên tử", "", &[], "", "", true, &cat);
    assert_eq!(p.course, "Vật lý nguyên tử");
}

#[test]
fn student_spellings_preserve_the_selected_subject_and_constraints() {
    set_edge_ai_enabled(true);
    let mut cat = chat::Catalog::default();
    for (title, code) in [
        ("Giải tích 1", "MAT1001"),
        ("Giải tích 12", "MAT1012"),
        ("Hóa lý", "CHM2001"),
        ("Cơ học lượng tử", "PHY3100"),
        ("Đại số tuyến tính", "MAT1122"),
        ("Địa sinh trạng thái", "GEO1234"),
    ] {
        cat.add(title, code);
    }
    for (q, kind, name) in [
        ("mai hc gt1 o dau", "lessons", "Giải tích 1"),
        ("Lịch thi GT12", "exams", "Giải tích 12"),
        ("co dl nao sap toi k mon hoaly", "open", "Hóa lý"),
        ("Khi nào thi cơ lượng tử?", "exams", "Cơ học lượng tử"),
        (
            "Lịch học linearalgebra ngày mai",
            "lessons",
            "Đại số tuyến tính",
        ),
        ("T3 nay co thi ko MAT1122", "exams", "Đại số tuyến tính"),
    ] {
        let p = chat::catalogued(q, "", &[], "", "", true, &cat);
        assert_eq!(
            (p.kind.as_str(), p.course.as_str()),
            (kind, name),
            "{q} => {}",
            p.query
        );
    }
    assert!(
        chat::catalogued("Thi GT11", "", &[], "", "", true, &cat)
            .course
            .is_empty()
    );
    let q = "lịch học dstt";
    assert!(
        chat::catalogued(q, "", &[], "", "", true, &cat)
            .prompt
            .contains("Địa sinh")
    );
    assert_eq!(
        chat::catalogued("2", "", &[], q, "", true, &cat).course,
        "Địa sinh trạng thái"
    );
}

#[test]
fn language_pack_and_selection_are_grounded_in_local_facts() {
    set_edge_ai_enabled(true);
    assert_eq!(faculty::intent("khi nao thi"), Some("exams"));
    assert_eq!(faculty::intent("bai can lam"), Some("open"));
    assert_eq!(
        faculty::equivalent("density of salt solutions"),
        Some("khoi luong rieng cua dung dich muoi")
    );
    let row = Fact {
        kind: "open".into(),
        text: "Độ mặn của nước ao · Seminar".into(),
        date: "2027-01-05".into(),
        time: "15:30".into(),
    };
    let mut changed = row.clone();
    changed.text.push_str("\nTệp đính kèm");
    assert!(chat::same_record(&row, &changed));
    changed.kind = "submitted".into();
    assert!(!chat::same_record(&row, &changed));
    let facts = [row, changed];
    assert_eq!(
        ask("deadline salinity of pond water", monday(), &facts),
        [0]
    );
    assert!(ask("deadline salinity of pond water Lab 72", monday(), &facts).is_empty());
    set_edge_ai_enabled(false);
    assert!(faculty::intent("khi nao thi").is_none());
}

#[test]
fn abbreviated_field_requires_a_unique_course_and_group_status() {
    set_edge_ai_enabled(true);
    let mut cat = chat::Catalog::default();
    cat.add("Khoa học vật liệu", "");
    cat.add("Kỹ thuật vật liệu", "");
    let q = "Bài nhóm môn vật liệu nộp chưa?";
    let p = chat::catalogued(q, "", &[], "", "", true, &cat);
    assert!(p.prompt.contains("Khoa học vật liệu") && p.prompt.contains("Kỹ thuật vật liệu"));
    let p = chat::catalogued("1", "", &[], q, "", true, &cat);
    assert_eq!(p.kind, "submitted");
    let rows = [
        ("open", "Bài nhóm · Đề án"),
        ("submitted", "Bài nhóm · Bài cuối"),
        ("submitted", "Bài cá nhân"),
    ]
    .map(|(k, s)| Fact {
        kind: k.into(),
        text: format!("{s} · {}", p.course),
        date: monday().to_string(),
        time: "18:00".into(),
    });
    assert_eq!(ask(&p.query, monday(), &rows), [1]);
}

#[test]
fn exam_course_lookup() {
    let mut catalog = chat::Catalog::default();
    let slot = "2627-1-CSC14003-false";
    let name = "Cơ sở trí tuệ nhân tạo - CNTN2024";
    catalog.add("Cơ sở trí tuệ nhân tạo", "CSC14003");
    catalog.add_exam(slot, name);
    catalog.add_exam("forum-MTH10001-202612220730", "Giải tích 1 (24TN)");
    catalog.add_exam("MTH10002", "Giải tích 2 - CLC");
    for q in [
        "lịch thi cơ sở trí tuệ nhân tạo",
        "ngày thi cơ sở trí tuệ nhân tạo",
        "lịch thi CSC14003",
    ] {
        let mut plan = chat::catalogued(q, "", &[], "", "", true, &catalog);
        assert_eq!(plan.kind, "exams", "{q} {}", plan.prompt);
        assert_eq!(
            catalog.exam_keys(&mut plan, q),
            [slot],
            "{q} {}",
            plan.course
        );
        let fact = Fact {
            kind: "exam".into(),
            text: format!("{name} · A1"),
            date: "2027-01-12".into(),
            time: "09:55".into(),
        };
        assert_eq!(
            ask(&plan.query, monday(), &[fact]),
            [0],
            "{q} {}",
            plan.query
        );
    }
    for (q, expected) in [
        ("lịch thi giải tích 1", "forum-MTH10001-202612220730"),
        ("ngày thi giải tích 2", "MTH10002"),
        ("lịch thi MTH10001", "forum-MTH10001-202612220730"),
    ] {
        let mut plan = chat::catalogued(q, "", &[], "", "", true, &catalog);
        assert_eq!(
            catalog.exam_keys(&mut plan, q),
            [expected],
            "{q} {}",
            plan.prompt
        );
    }
}

#[test]
fn exam_course_code_conflicts() {
    let mut catalog = chat::Catalog::default();
    catalog.add("Hóa hữu cơ", "CHE10001");
    catalog.add_exam("CHE10001", "Organic Chemistry");
    catalog.add_exam("CHE10002", "Hóa hữu cơ - CLC");
    let q = "lịch thi hóa hữu cơ";
    let mut plan = chat::catalogued(q, "", &[], "", "", true, &catalog);
    assert_eq!(catalog.exam_keys(&mut plan, q), ["CHE10001"]);
    catalog.add("Hóa hữu cơ", "CHE10002");
    let mut plan = chat::catalogued(q, "", &[], "", "", true, &catalog);
    assert!(catalog.exam_keys(&mut plan, q).is_empty());
    assert!(plan.prompt.contains("CHE10002"));
    let q = "lịch thi CHE10002";
    let mut plan = chat::catalogued(q, "", &[], "", "", true, &catalog);
    assert_eq!(catalog.exam_keys(&mut plan, q), ["CHE10002"]);
}

#[test]
fn exam_course_title_fallback_preserves_qualifiers() {
    let mut catalog = chat::Catalog::default();
    catalog.add("Kinh tế học", "");
    catalog.add_exam("local", "KINH TẾ HỌC – 24TN");
    catalog.add_exam("advanced", "Kinh tế học - Nâng cao");
    let q = "ngày thi kinh te hoc";
    let mut plan = chat::catalogued(q, "", &[], "", "", true, &catalog);
    assert_eq!(catalog.exam_keys(&mut plan, q), ["local"]);
    let note = chat::evidence_note("exams", false, []).unwrap();
    assert!(note.contains("Lịch thi"));
}

#[test]
fn course_scope_links_sources_and_keeps_context() {
    let mut c = chat::Catalog::default();
    c.add("Kỹ thuật đo lường", "EE300");
    c.add("Kỹ thuật đo lường - 24TN", "");
    c.add("Kỹ thuật đo lường 2", "EE301");
    c.add("Kỹ thuật đo lường - Nâng cao", "EE302");
    let mut p = chat::catalogued("Bài chưa nộp môn EE300", "", &[], "", "", true, &c);
    assert_eq!(p.kind, "open");
    assert_eq!(p.course, "Kỹ thuật đo lường");
    let mut next = chat::catalogued(
        "Môn đó còn bài nào chưa nộp?",
        "lessons",
        std::slice::from_ref(&p.course),
        "",
        &p.course,
        true,
        &c,
    );
    for plan in [&mut p, &mut next] {
        let names = c.course_names(plan, "");
        assert_eq!(names, ["Kỹ thuật đo lường", "Kỹ thuật đo lường - 24TN"]);
    }
}

#[test]
fn course_scope_separates_conflicting_codes_and_sections() {
    let mut catalog = chat::Catalog::default();
    catalog.add("Hải dương học", "OCE10001");
    catalog.add("Oceanography", "OCE10001");
    catalog.add("Hải dương học - CLC", "OCE10002");
    let q = "Mai học OCE10001 ở đâu?";
    let mut p = chat::catalogued(q, "", &[], "", "", true, &catalog);
    let names = catalog.course_names(&mut p, q);
    assert!(p.prompt.is_empty());
    assert_eq!(names, ["Hải dương học", "Oceanography"]);
    assert!(p.matches_course(&names, "Oceanography", Some("oce10001")));
    assert!(!p.matches_course(&names, "Hải dương học", Some("OCE10002")));
    catalog.add("Hải dương học", "OCE10002");
    let q = "Mai học hải dương học ở đâu?";
    let mut p = chat::catalogued(q, "", &[], "", "", true, &catalog);
    assert!(catalog.course_names(&mut p, q).is_empty());
    assert!(p.prompt.contains("OCE10002"));
    let mut catalog = chat::Catalog::default();
    catalog.add("Quang phổ", "PHY10001");
    catalog.add("Quang phổ - 24TN", "");
    catalog.add("Quang phổ - 24CT", "");
    let q = "Deadline môn quang phổ tuần này";
    let mut p = chat::catalogued(q, "", &[], "", "", true, &catalog);
    assert!(catalog.course_names(&mut p, q).is_empty());
    assert!(p.prompt.contains("24TN"));
}

#[test]
fn intent_bilingual_deadline_matches_chat_and_retrieval() {
    set_edge_ai_enabled(true);
    let mut catalog = chat::Catalog::default();
    catalog.add("Chuyên đề", "CHE10003");
    catalog.add("Chemical", "CHE20002");
    let original = "Deadline chemical bond?";
    let vi = faculty::equivalent("chemical bond").unwrap();
    for (question, title) in [
        (original.to_owned(), vi),
        (format!("Deadline {vi}"), "chemical bond"),
    ] {
        let plan = chat::catalogued(&question, "lessons", &[], "", "", true, &catalog);
        assert_eq!(plan.kind, "open", "{question}");
        assert!(plan.course.is_empty());
        assert_eq!(plan.query, question);
        assert_eq!(query_kind(&question), "open");
        let facts = ["submitted", "open", "draft"].map(|kind| Fact {
            kind: kind.into(),
            text: format!("{title} · Chuyên đề"),
            date: monday().to_string(),
            time: "11:00".into(),
        });
        assert_eq!(ask(&plan.query, monday(), &facts), [1, 2]);
        assert!(ask(&format!("Deadline {title} Lab 83"), monday(), &facts).is_empty());
    }
}

#[test]
fn intent_followup_distinguishes_due_time_from_file_requirements() {
    let courses = ["Vi sinh".into(), "Hóa học".into()];
    for (pending, kind) in [
        ("Hạn nộp lúc nào?", "open"),
        ("Mấy giờ nộp?", "open"),
        ("Cần nộp file gì?", "requirements"),
        ("Nó yêu cầu gì?", "requirements"),
    ] {
        let prompt = chat::plan(pending, "open", &courses, "", "");
        assert!(!prompt.prompt.is_empty(), "{pending}");
        for answer in ["Hóa học", "Bài thứ hai"] {
            let p = chat::plan(answer, "open", &courses, pending, "");
            assert_eq!(p.pick, Some(1), "{pending} / {answer}");
            assert_eq!(p.kind, kind, "{pending} / {answer}");
        }
    }
    for (question, kind) in [
        ("Bài thứ hai khi nào đến hạn?", "open"),
        ("Bài thứ hai cần nộp file gì?", "requirements"),
        ("Bài thứ hai nộp những gì?", "requirements"),
    ] {
        let p = chat::plan(question, "open", &courses, "", "");
        assert_eq!(p.pick, Some(1), "{question}");
        assert_eq!(p.kind, kind, "{question}");
    }
}

#[test]
fn intent_schedule_references_keep_the_course_and_reject_assignment_time() {
    let courses = ["Hệ thống số".into()];
    for kind in ["lessons", "exams"] {
        for question in [
            "Còn ngày mốt?",
            "Còn môn đó ngày kia?",
            "Chuyển sang ngày kia",
        ] {
            let p = chat::plan(question, kind, &courses, "", &courses[0]);
            assert_eq!(p.kind, kind, "{question}");
            assert!(p.query.ends_with("ngay kia"));
            assert_eq!(p.course, courses[0]);
        }
        for question in ["Phòng nào?", "Môn đó lúc mấy giờ?"] {
            let p = chat::plan(question, kind, &courses, "", "");
            assert_eq!(p.kind, kind, "{question}");
            assert_eq!(p.pick, Some(0));
        }
        let repeated = [courses[0].clone(), courses[0].clone()];
        let pending = "Môn đó lúc mấy giờ?";
        assert!(
            !chat::plan(pending, kind, &repeated, "", "")
                .prompt
                .is_empty()
        );
        assert_eq!(chat::plan("2", kind, &repeated, pending, "").pick, Some(1));
        let p = chat::plan("Hạn nộp lúc nào?", kind, &courses, "", "");
        assert!(p.pick.is_none() && !p.prompt.is_empty());
    }
}

fn study_row(kind: &str, text: &str, date: &str, time: &str) -> Fact {
    Fact {
        kind: kind.into(),
        text: text.into(),
        date: date.into(),
        time: time.into(),
    }
}

#[test]
fn scholarship_search_is_scoped_to_actual_text_and_survives_date_changes() {
    let facts = [
        study_row("news", "Lịch nghỉ Tết", "2026-12-22", ""),
        study_row("news", "Đợt 1\nXét học bổng tài năng", "2026-12-23", ""),
        study_row("news", "Danh sách HBKKHT", "2026-12-28", ""),
        study_row("news", "Thông báo thu học phí", "2026-12-23", ""),
        study_row(
            "inbox",
            "Diễn đàn\nHọc bổng trao đổi",
            "2026-12-22",
            "11:10",
        ),
    ];
    let q = "Có tin học bổng nào?";
    let mut hits = ask(q, monday(), &facts);
    hits.sort();
    assert_eq!(hits, [1, 2]);
    let this = chat::contextual_query("Còn tuần này?", "news", q);
    let next = chat::contextual_query("Còn tuần sau?", "news", &this);
    assert_eq!(ask(&this, monday(), &facts), [1]);
    assert_eq!(ask(&next, monday(), &facts), [2]);
    assert_eq!(ask("Hộp thư có tin học bổng nào?", monday(), &facts), [4]);
    assert!(ask("Có tin học bổng ASEAN nào?", monday(), &facts).is_empty());
    assert!(
        !chat::evidence_note("news", false, [])
            .unwrap()
            .contains("đồng bộ")
    );
    assert_ne!(
        chat::reply("news", 0, "", "", "", false),
        chat::evidence_note("news", false, []).unwrap()
    );
}

#[test]
fn deadline_filters_compare_local_minutes_and_preserve_ties() {
    let now = monday().and_hms_opt(12, 0, 55).unwrap();
    let facts = [
        study_row("open", "Lab 1", "2026-12-21", "11:59"),
        study_row("open", "Bài nhóm · Lab 2", "2026-12-21", "12:00"),
        study_row("draft", "Lab 3", "2026-12-21", "12:00"),
        study_row("done", "Lab 4", "2026-12-21", "09:00"),
        study_row("submitted", "Lab 5", "2026-12-21", "08:00"),
        study_row("personal", "Mua sách", "2026-12-22", "08:00"),
        study_row("unknown", "Lab 6", "2026-12-20", "08:00"),
    ];
    for (q, expected) in [
        ("Có bài nào quá hạn?", vec![0]),
        ("Có bài nào trễ hạn không?", vec![0]),
        ("Bài nào còn hạn?", vec![1, 2, 5]),
        ("Bài nào chưa quá hạn?", vec![1, 2, 5]),
        ("Bài nào không bị trễ hạn?", vec![1, 2, 5]),
        ("Deadline gần nhất?", vec![1, 2]),
        ("Bài nào đã đánh dấu xong?", vec![3]),
        ("Đã hoàn thành bài nào?", vec![3]),
        ("Đã nộp bài nào?", vec![4]),
        ("Việc cá nhân ngày mai?", vec![5]),
        ("Không tính bài nháp còn bài nào chưa nộp?", vec![0, 1, 5]),
        ("Bài nào không phải bài nhóm?", vec![0, 2, 5]),
    ] {
        let p = chat::catalogued(q, "", &[], "", "", true, &chat::Catalog::default());
        assert_eq!(
            ask_at(&p.query, now, &facts),
            expected,
            "{q} -> {}",
            p.query
        );
    }
    assert_eq!(query_kind("Đánh dấu xong bài này"), "unsupported");
}

#[test]
fn requested_window_and_combined_schedule_use_same_dates() {
    let today = monday();
    assert_eq!(
        lesson_window("Hôm qua học gì?", today),
        (today.pred_opt().unwrap(), 1)
    );
    assert_eq!(
        lesson_window("Tuần trước học gì?", today),
        (today - chrono::Days::new(7), 7)
    );
    assert_eq!(
        lesson_window("60 ngày nữa học gì?", today),
        (today + chrono::Days::new(60), 1)
    );
    let facts = [
        study_row("lesson", "Toán", "2026-12-22", "07:00-09:00"),
        study_row("exam", "Lý", "2026-12-22", "10:00"),
        study_row("exam", "Hóa", "2026-12-23", "08:00"),
    ];
    let q = "Mai học gì và thi gì?";
    assert_eq!(query_kind(q), "schedule");
    assert_eq!(ask(q, today, &facts), [0, 1]);
}

#[test]
fn free_time_never_counts_elapsed_hours_or_invents_personal_durations() {
    let now = monday().and_hms_opt(14, 10, 0).unwrap();
    let facts = [
        study_row("exam", "Lý", "2026-12-21", "15:00"),
        study_row("personal", "Nộp hồ sơ", "2026-12-21", "17:30"),
    ];
    let note = availability_at("Chiều nay rảnh không?", now, &facts);
    for detail in [
        "14:10–15:00",
        "16:30–18:00",
        "17:30",
        "ước tính",
        "Chưa thấy buổi học",
    ] {
        assert!(note.contains(detail), "{note}");
    }
    assert!(availability_at("Sáng nay rảnh không?", now, &facts).contains("đã qua"));
}

#[test]
fn task_questions_distinguish_outputs_status_description_and_time() {
    let rows = [
        study_row(
            "open",
            "Lab 8 · Khoáng vật\nNộp tệp PDF.",
            "2026-12-21",
            "18:30",
        ),
        study_row(
            "submitted",
            "Lab 7 · Khoáng vật\nNộp ZIP.",
            "2026-12-20",
            "18:30",
        ),
        study_row("draft", "Lab 9 · Khoáng vật", "2026-12-22", "18:30"),
    ];
    for (q, kind, want) in [
        ("Lab 8 phải gửi những tệp nào?", "requirements", 0),
        ("Lab 8 cần nộp những gì vậy?", "requirements", 0),
        ("Lab 8 nộp mấy giờ?", "open", 0),
        ("Lab 7 nộp chưa?", "status", 1),
        ("Cho mình xem nội dung Lab 9", "content", 2),
        ("Lab 9 cần up file gì?", "requirements", 2),
    ] {
        let p = chat::catalogued(q, "", &[], "", "", true, &chat::Catalog::default());
        assert_eq!(p.kind, kind, "{q}");
        assert_eq!(ask(&p.query, monday(), &rows), [want], "{q}");
    }
}

#[test]
fn deadline_conversation_reuses_current_selection_and_numbered_list() {
    let list = vec!["Vật lý".into(), "Toán".into()];
    let p = chat::plan("Cái đó cần nộp gì?", "open", &list, "", "");
    assert!(!p.prompt.is_empty());
    let chosen = chat::plan("Bài đầu", "open", &list, "Cái đó cần nộp gì?", "");
    assert_eq!(
        (chosen.pick, chosen.kind.as_str()),
        (Some(0), "requirements")
    );
    let p = chat::plan("Còn hạn bao lâu?", "requirements", &list[..1], "", "Vật lý");
    assert_eq!((p.pick, p.kind.as_str()), (Some(0), "countdown"));
    assert!(chat::reselect("Thế bài thứ hai?"));
    let p = chat::plan("Thế bài thứ hai?", "open", &list, "", "");
    assert_eq!(p.pick, Some(1));
    assert!(!chat::reselect("Thứ hai học gì?"));
}

#[test]
fn local_answers_distinguish_source_state_clock_and_missing_context() {
    let now = monday().and_hms_opt(10, 0, 0).unwrap();
    let mut row = study_row("draft", "Lab 8\nĐo độ mặn.", "2026-12-23", "14:10");
    let reply = |kind, r: &Fact| dialogue::specific_reply(kind, "", 1, r, now).unwrap();
    assert!(reply("countdown", &row).contains("2 ngày 4 giờ 10 phút"));
    assert!(reply("status", &row).contains("nháp"));
    assert!(reply("content", &row).contains("Đo độ mặn."));
    row.kind = "done".into();
    assert!(reply("status", &row).contains("đánh dấu"));
    row.kind = "unknown".into();
    assert!(reply("status", &row).contains("Chưa xác minh"));
    assert!(dialogue::freshness("status", Some(1440)).is_some());
    assert!(dialogue::freshness("status", Some(1439)).is_none());
    assert!(dialogue::freshness("status", Some(-6)).is_some());
    assert!(dialogue::freshness("news", Some(1440)).is_none());
    assert_eq!(query_kind("Lab 8 còn bao lâu thì đến hạn?"), "countdown");
    for q in ["Cái đó cần nộp gì?", "Nộp chưa?", "Còn bao lâu?"] {
        assert!(!chat::plan(q, "", &[], "", "").prompt.is_empty(), "{q}");
    }
}
#[test]
fn explicit_search_matches_multiple_sources_without_relaxing_topic() {
    set_edge_ai_enabled(true);
    let facts = [
        study_row("news", "Học bổng khoa học", "2026-12-21", ""),
        study_row("inbox", "Hồ sơ\nĐăng ký học bổng", "2026-12-21", "08:00"),
        study_row("open", "Đơn học bổng", "2026-12-22", "10:00"),
        study_row("lesson", "Hóa học", "2026-12-22", "08:00"),
    ];
    let q = "Tìm mọi nơi học bổng";
    assert_eq!(query_kind(q), "search");
    let mut actual = ask(q, monday(), &facts);
    actual.sort();
    assert_eq!(actual, [0, 1, 2]);
    assert_eq!(ask("Có tin học bổng nào?", monday(), &facts), [0]);
    assert_eq!(dialogue::source_label("inbox"), "Hộp thư");
}
#[test]
fn changing_days_keeps_the_original_topic_and_discards_the_old_date() {
    let p = chat::plan_turn(
        "Còn ngày mai?",
        "news",
        "Tin học bổng hôm nay",
        &[],
        "",
        "",
        true,
        &chat::Catalog::default(),
    );
    assert_eq!(p.kind, "news");
    let normalized = query::query_text(&p.query);
    assert!(
        has(&normalized, "hoc bong") && has(&normalized, "mai") && !has(&normalized, "hom nay"),
        "{}",
        p.query
    );
}

#[test]
fn submission_question_keeps_item_while_lists_filter_by_state() {
    let rows = [
        study_row("open", "Lab 4 · Thực vật", "2026-12-22", "15:30"),
        study_row("draft", "Lab 6 · Sinh thái", "2026-12-23", "13:00"),
        study_row("submitted", "Lab 3 · Thực vật", "2026-12-20", "10:00"),
        study_row("done", "Lab 7 · Thực vật", "2026-12-24", "09:00"),
    ];
    for (q, kind, ids) in [
        ("Em gửi Lab 6 rồi chưa nhỉ?", "status", vec![1]),
        ("Đã submit lab 04 chưa ạ?", "status", vec![0]),
        ("Tôi đã nộp Lab 7 hay chưa?", "status", vec![3]),
        ("Hình như mình nộp Lab 3 rồi đúng không?", "status", vec![2]),
        ("Lab 4 chưa nộp phải không?", "status", vec![0]),
        ("Tôi đã nộp những bài nào?", "submitted", vec![2]),
        ("Bài nào chưa nộp?", "open", vec![0, 1]),
    ] {
        let p = chat::plan_turn(q, "", "", &[], "", "", true, &chat::Catalog::default());
        assert_eq!(p.kind, kind, "{q} -> {}", p.query);
        assert_eq!(ask(&p.query, monday(), &rows), ids, "{q} -> {}", p.query);
    }
    let p = chat::plan(
        "Hình như tôi nộp rồi đúng không?",
        "open",
        &["Thực vật".into()],
        "",
        "",
    );
    assert_eq!((p.kind.as_str(), p.pick), ("status", Some(0)));
}
#[test]
fn change_date_requeries_topic_even_after_empty_result() {
    let rows = [
        study_row("news", "Lịch đăng ký", "2026-12-20", ""),
        study_row("news", "Học phí kỳ 2", "2026-12-20", ""),
        study_row("news", "Thông báo học phí", "2026-12-19", ""),
        study_row("news", "Thông báo học phí", "2026-12-21", ""),
    ];
    let mut prior = "Tin học phí ngày mai".to_owned();
    for (q, want) in [
        ("Còn hôm kia thì sao nhỉ?", vec![2]),
        ("Vậy hôm qua?", vec![1]),
        ("Tuần trước thì sao?", vec![1, 2]),
        ("Hôm nay", vec![3]),
    ] {
        let p = chat::plan_turn(
            q,
            "news",
            &prior,
            &[],
            "",
            "",
            true,
            &chat::Catalog::default(),
        );
        assert_eq!(p.kind, "news", "{q} -> {}", p.query);
        assert_eq!(ask(&p.query, monday(), &rows), want, "{q} -> {}", p.query);
        prior = p.query;
    }
    assert_eq!(
        chat::contextual_query("Mai thi gì?", "news", &prior),
        "Mai thi gì?"
    );
}
#[test]
fn conflicting_conditions_and_cross_references_do_not_answer_for_another_task() {
    let rows = [
        study_row(
            "open",
            "Lab 2 · Dược liệu\nĐọc lại Lab 9 trước buổi học.",
            "2026-12-22",
            "16:00",
        ),
        study_row("submitted", "Lab 9 · Dược liệu", "2026-12-21", "16:00"),
    ];
    assert_eq!(ask("Lab 9 nộp chưa?", monday(), &rows), [1]);
    for q in [
        "Bài nào vừa quá hạn vừa còn hạn?",
        "Lab 2 và Lab 9 nộp chưa?",
    ] {
        let p = chat::plan_turn(q, "", "", &[], "", "", true, &chat::Catalog::default());
        assert!(!p.prompt.is_empty(), "{q}");
    }
}

#[test]
fn verify_submission_even_when_the_other_record_was_filtered_out() {
    let facts = [
        study_row(
            "open",
            "Khảo sát · Đất học\nPhần hai",
            "2026-12-23",
            "11:00",
        ),
        study_row("submitted", "Khảo sát · Đất học", "2026-12-23", "11:00"),
        study_row("draft", "Khảo sát · Đất học", "2026-12-24", "10:30"),
    ];
    assert!(
        chat::review_answer(
            "open",
            &facts,
            &[0],
            true,
            monday().and_time(NaiveTime::MIN)
        )
        .unwrap()
        .contains("đối chiếu")
    );
    assert!(
        chat::review_answer(
            "draft",
            &facts,
            &[2],
            true,
            monday().and_time(NaiveTime::MIN)
        )
        .is_none()
    );
    assert!(
        chat::review_answer(
            "status",
            &facts,
            &[7],
            true,
            monday().and_time(NaiveTime::MIN)
        )
        .is_some()
    );
    assert!(
        chat::review_answer(
            "submitted",
            &facts,
            &[],
            true,
            monday().and_time(NaiveTime::MIN)
        )
        .is_none()
    );
    let p = chat::plan_turn(
        "Nộp rồi chưa?",
        "",
        "",
        &[],
        "",
        "",
        true,
        &chat::Catalog::default(),
    );
    assert!(!p.prompt.is_empty());
}

#[test]
fn short_clarifications_recover_the_pending_task_question() {
    let facts = [
        study_row("draft", "Lab 14 · Địa lý", "2026-12-19", "12:00"),
        study_row("open", "Lab 16 · Địa lý", "2026-12-23", "12:00"),
    ];
    for (pending, response, want, kind) in [
        ("Tôi nộp rồi phải không?", "Lab 14", 0, "status"),
        ("Lab 14 hay Lab 16 nộp chưa?", "Lab 16", 1, "status"),
        ("Bài nào vừa quá hạn vừa còn hạn?", "Còn hạn", 1, "open"),
    ] {
        let p = chat::plan_turn(
            response,
            "",
            "",
            &[],
            pending,
            "",
            true,
            &chat::Catalog::default(),
        );
        assert!(p.prompt.is_empty(), "{}", p.prompt);
        assert_eq!(p.kind, kind, "{}", p.query);
        assert_eq!(ask(&p.query, monday(), &facts), [want], "{}", p.query);
    }
}

#[test]
fn tuition_notices_use_the_requested_source_and_publication_window() {
    let facts = [
        study_row("news", "Học bổng khoa học", "2026-12-21", ""),
        study_row(
            "news",
            "Thông báo tài chính\nThu học phí kỳ 2",
            "2026-12-21",
            "",
        ),
        study_row("inbox", "Khoa gửi\nHọc phí kỳ 2", "2026-12-21", "10:30"),
        study_row("news", "Gia hạn học phí", "2026-12-17", ""),
        study_row("inbox", "Học bổng kỳ mới", "2026-12-21", "10:45"),
    ];
    let catalog = chat::Catalog::default();
    for enabled in [true, false] {
        set_edge_ai_enabled(enabled);
        for (q, kind, ids) in [
            ("Tin về học phí tuần này?", "news", vec![1]),
            ("Hom nay tin hoc phi", "news", vec![1]),
            ("Tin học phí hôm qua", "news", vec![]),
            ("Có tin về học phí trong hộp thư hôm nay?", "inbox", vec![2]),
            ("Tin học phí trao đổi quốc tế", "news", vec![]),
            ("Có tin học phí mới không?", "news", vec![1, 3]),
            ("Hôm nay có thông báo học phí nào?", "news", vec![1]),
            ("Tìm học phí trong hộp thư", "inbox", vec![2]),
            ("Inbox có thông báo về học phí không?", "inbox", vec![2]),
            ("Tìm mọi nơi học phí tuần này", "search", vec![1, 2]),
            ("Tin học phí tuần tới", "news", vec![]),
        ] {
            let p = chat::plan_turn(q, "exams", "Lịch thi", &[], "", "", true, &catalog);
            let mut hits = ask(&p.query, monday(), &facts);
            hits.sort();
            assert_eq!(
                (p.kind.as_str(), hits),
                (kind, ids),
                "{q}, enabled={enabled}"
            );
        }
        let p = chat::plan_turn(
            "Còn tuần trước?",
            "news",
            "Tin học phí tuần này",
            &[],
            "",
            "",
            true,
            &catalog,
        );
        assert_eq!(p.kind, "news");
        assert_eq!(ask(&p.query, monday(), &facts), [3]);
        for q in [
            "Tôi còn nợ bao nhiêu học phí?",
            "Đã đóng học phí chưa?",
            "Ai đã đọc tin học phí?",
            "Hộp thư cho biết mình đã đóng học phí chưa?",
            "Xóa thông báo học phí",
        ] {
            assert_eq!(query_kind(q), "unsupported", "{q}");
            assert!(ask(q, monday(), &facts).is_empty(), "{q}");
        }
    }
}

#[test]
fn a_request_taken_for_a_question_says_nothing_changed() {
    let note = |text: &str| chat::source_note(text, "unsupported", 0, "khác".into());
    assert!(note("cách dời buổi học").contains("vẫn giữ nguyên"));
    assert_eq!(note("thời tiết mai thế nào"), "khác");
}

#[test]
fn nothing_left_is_not_the_same_as_nothing_fetched() {
    let now = monday().and_hms_opt(10, 0, 0).unwrap();
    let says = |kind: &str, facts: &[Fact], ready: bool| {
        chat::review_answer(kind, facts, &[], ready, now).unwrap_or_default()
    };
    assert!(says("open", &[], true).contains("hết deadline"));
    assert!(says("open", &[], false).contains("kết nối Courses"));
    assert!(says("lessons", &[], false).contains("thời khoá biểu"));
    assert!(says("lessons", &[], true).contains("không có buổi học"));
    let handed = study_row("submitted", "Lab 1 · Quang học", "2099-01-01", "16:00");
    assert!(says("open", &[handed], true).contains("hết deadline"));
    let ahead = study_row("open", "Lab 2 · Quang học", "2099-01-01", "16:00");
    let late = study_row("open", "Lab 0 · Quang học", "2020-01-01", "16:00");
    assert!(says("open", &[ahead, late.clone()], true).contains("còn 1 bài khác"));
    assert!(says("open", &[late], true).contains("1 bài quá hạn"));
}
