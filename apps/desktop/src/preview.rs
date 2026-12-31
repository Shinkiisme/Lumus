use crate::agenda::{Item, Status::*};
use chrono::NaiveDate;
pub fn notices() -> Vec<crate::reminders::Notice> {
    let at = |day, hour| {
        NaiveDate::from_ymd_opt(2026, 12, day)
            .unwrap()
            .and_hms_opt(hour, 0, 0)
            .unwrap()
            .and_local_timezone(chrono::Local)
            .unwrap()
            .timestamp()
    };
    vec![
        (
            at(13, 17),
            "Sắp đến hạn".into(),
            "Truy vấn SQL nâng cao\nCơ sở dữ liệu · 23:59 ngày 13/12".into(),
            "".into(),
            "Viết các truy vấn theo đề và nộp một tệp .sql.".into(),
        ),
        (
            at(12, 9),
            "Bài tập mới".into(),
            "Quản lý bộ nhớ ảo\nHệ điều hành · 23:59 ngày 24/12".into(),
            "".into(),
            "Mô phỏng thay trang bằng FIFO và LRU.\n\n• Nộp mã nguồn\n• Kèm báo cáo ngắn".into(),
        ),
    ]
}
// Two pinned notices: one still in the recent list and one that has already left it.
pub fn pinned() -> Vec<crate::reminders::Notice> {
    let mut list = notices();
    list.truncate(1);
    list.push((
        NaiveDate::from_ymd_opt(2026, 12, 8)
            .unwrap()
            .and_hms_opt(20, 0, 0)
            .unwrap()
            .and_local_timezone(chrono::Local)
            .unwrap()
            .timestamp(),
        "Bài tập mới".into(),
        "Báo cáo thực hành số 3\nMạng máy tính · 23:59 ngày 20/12".into(),
        "".into(),
        "Nộp báo cáo PDF kèm ảnh chụp kết quả.".into(),
    ));
    list
}
pub const COURSES: [&str; 8] = [
    "Lập trình nâng cao",
    "Cơ sở dữ liệu",
    "Mạng máy tính",
    "Trí tuệ nhân tạo",
    "Hệ điều hành",
    "Kỹ năng mềm",
    "Cấu trúc dữ liệu",
    "Toán rời rạc",
];
pub fn items() -> Vec<Item> {
    let mut items = vec![];
    for (day, hour, min, c, title, status) in [
        (13, 21, 0, 0, "Lab 05: Cây tìm kiếm nhị phân", Open),
        (13, 23, 59, 1, "Truy vấn SQL nâng cao", Draft),
        (
            14,
            17,
            0,
            2,
            "Thực hành phân tích gói tin với Wireshark",
            Open,
        ),
        (14, 23, 59, 3, "Cài đặt thuật toán A*", Open),
        (16, 22, 0, 4, "Báo cáo lập lịch CPU", Open),
        (17, 23, 59, 0, "Đồ án nhóm: Kiểm thử chương trình", Unknown),
        (18, 18, 0, 1, "Thiết kế lược đồ quan hệ", Open),
        (21, 20, 30, 2, "Lab 04: Định tuyến tĩnh", Submitted),
        (24, 23, 59, 4, "Quản lý bộ nhớ ảo", Open),
        (
            6,
            23,
            59,
            3,
            "Thuật toán tìm kiếm theo chiều rộng",
            Submitted,
        ),
        (9, 17, 0, 1, "Mô hình thực thể liên kết", Submitted),
        (12, 23, 59, 0, "Lab 04: Danh sách liên kết", Submitted),
    ] {
        let (description, links) = match c {
            1 => (
                "Viết các truy vấn theo đề và nộp một tệp .sql.",
                vec![(
                    "Tài liệu SQL".into(),
                    "https://www.postgresql.org/docs/current/sql.html".into(),
                )],
            ),
            4 => ("Nộp mã nguồn và báo cáo ngắn kèm ví dụ minh họa.", vec![]),
            _ => ("", vec![]),
        };
        items.push(Item {
            team: false,
            description: description.into(),
            links,
            page: String::new(),
            site: crate::SITES[0],
            id: items.len() as u64 + 1,
            course: COURSES[c].into(),
            title: title.into(),
            status,
            real: None,
            due: NaiveDate::from_ymd_opt(2026, 12, day)
                .unwrap()
                .and_hms_opt(hour, min, 0)
                .unwrap(),
        });
    }
    items.sort_by_key(Item::cursor);
    items
}
