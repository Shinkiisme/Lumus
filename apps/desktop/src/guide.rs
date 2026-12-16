use super::*;
use iced::widget::column;

#[derive(Clone, Copy, Debug)]
pub(super) enum Action {
    Help,
    Privacy,
    Replay,
    Close,
    Next,
    Prev,
    Topic(usize),
    Go(usize),
    Demo,
    Dismiss,
}
use Action::*;
#[derive(Default)]
pub(super) struct Guide {
    help: bool,
    privacy: bool,
    slide: Option<usize>,
    expanded: Option<usize>,
    tip: Option<Section>,
    error: Option<&'static str>,
}
impl Guide {
    pub(super) fn new(preview: bool) -> Self {
        let dir = platform::config_dir();
        let first = !preview && !dir.join("faculty").exists() && !dir.join("welcome-seen").exists();
        Self {
            slide: first.then_some(0),
            ..Self::default()
        }
    }
    pub(super) fn visible(&self) -> bool {
        self.help || self.privacy || self.slide.is_some()
    }
    pub(super) fn close(&mut self) {
        self.help = false;
        self.privacy = false;
        self.expanded = None;
        self.slide = None;
        self.error = None;
    }
}

const SLIDES: [(&str, &str); 4] = [
    (
        "Chào bạn đến với CourseFlow",
        "CourseFlow gom deadline trên Courses, thời khoá biểu, lịch thi và tin trường vào một cửa sổ, rồi nhắc bạn trước hạn. Muốn xem trước mà chưa đăng nhập, bấm Thử dữ liệu mẫu.",
    ),
    (
        "Bước 1: Kết nối Courses",
        "Mở Cài đặt (bánh răng góc trên bên phải) và chọn khoa. Bấm Kết nối ở trang Courses bạn học. Đăng nhập trên trình duyệt, khi được hỏi có mở CourseFlow không thì chọn Mở.",
    ),
    (
        "Bước 2: Lấy thời khoá biểu",
        "Mỗi học kỳ, bấm Lấy từ Portal trong Cài đặt một lần rồi đăng nhập Portal HCMUS. Cửa sổ Portal tự ẩn khi xong. Buổi học và ca thi của bạn hiện ở Hôm nay và Lịch thi.",
    ),
    (
        "Mỗi ngày dùng thế nào",
        "Hôm nay cho biết việc cần làm trong ngày. Bấm một bài để xem hạn và nộp bài. CourseFlow vẫn nhắc hạn khi cửa sổ đã đóng. Chọn lúc nhắc ở biểu tượng chuông, mục Tuỳ chỉnh.",
    ),
];
const PRIVACY: [(&str, &str, &str); 4] = [
    (
        "Máy lưu những gì?",
        "Để bạn xem lại khi mất mạng, CourseFlow lưu tên môn, nội dung bài tập, hạn nộp, trạng thái nộp, lịch thi và tin trường. Máy cũng lưu lựa chọn của bạn, tối đa 200 thông báo gần nhất, việc cá nhân, tin đã lưu và các thông báo bạn ghim (tối đa 50, đến khi bạn bỏ ghim). Nếu bạn lấy dữ liệu từ Portal, máy lưu thời khoá biểu và lịch thi của bạn, cùng những thay đổi lịch đọc được từ tin diễn đàn và tin trường. Khóa học của bạn được suy ra từ mã số sinh viên trong tài khoản Courses và chỉ lưu năm khóa, không lưu mã số.\n\nNếu bật Kết nối AI, trợ lý có thể gửi dữ liệu được cấp quyền cho nhà cung cấp. Người dùng chung tài khoản máy tính có thể đọc các tệp đã lưu. Hãy khoá màn hình khi rời máy.",
        "",
    ),
    (
        "Thông tin nào được gửi tới trường?",
        "Khi đồng bộ, CourseFlow gửi mã đăng nhập cho trang Courses bạn đã kết nối để lấy bài tập và tin diễn đàn. Trên biểu mẫu FIT mở trong trình duyệt, tệp có thể được tải lên ngay khi bạn chọn. Ứng dụng tải lịch thi và tin công khai từ trang của trường (đọc lại bài sau 6 giờ và trích chữ từ PDF công khai đủ điều kiện khi có pdftotext), và chỉ tìm kế hoạch năm học hoặc chương trình đào tạo khi bạn bấm vào đó. Khi bạn bấm Lấy từ Portal, bạn đăng nhập trang Portal chính thức trong cửa sổ riêng; trang đó đọc thời khoá biểu và lịch thi rồi chuyển về máy, CourseFlow không thấy mật khẩu. Khi bạn bấm chuông ở Tin trường, ứng dụng có thể tải PDF công khai từ HCMUS và Google Drive. CourseFlow nhận dạng chữ trên máy, lưu chữ và nguồn tối đa 10 MB, không lưu PDF hay ảnh trang. Việc lọc tin theo từ khoá, theo khóa học và việc tìm nghỉ học, học bù, đổi phòng hay lịch vấn đáp trong tin đều diễn ra trên máy. Khi bạn xác nhận lưu nháp hoặc nộp bài, ứng dụng gửi nội dung và tệp đã duyệt tới Courses.\n\nTác vụ nhắc việc có thể tiếp tục kiểm tra khi bạn đóng cửa sổ.\n\nMỗi ngày một lần, CourseFlow hỏi GitHub xem có bản mới không. Yêu cầu này không gửi thông tin cá nhân và có thể tắt trong Cài đặt → Tự kiểm tra bản mới. Bạn cũng có thể bấm Kiểm tra ngay bất cứ lúc nào.\n\nChỉ khi bạn bấm Gửi trong Góp ý và báo lỗi, nội dung bạn nhập, cách liên hệ (nếu có), phiên bản ứng dụng và hệ điều hành mới được gửi tới nhà phát triển qua Google Forms.",
        "",
    ),
    (
        "CourseFlow có giữ mật khẩu của tôi không?",
        "Bạn đăng nhập trên trang của trường, trong trình duyệt. CourseFlow lưu mã truy cập do Courses cấp trong kho bảo mật của hệ điều hành để bạn không phải đăng nhập mỗi lần.\n\nChỉ cho phép mở CourseFlow khi bạn vừa bấm Kết nối hoặc Đăng nhập lại. Đừng chia sẻ đường dẫn trả về sau khi đăng nhập.",
        "",
    ),
    (
        "Làm sao xoá dữ liệu trên máy?",
        "Tắt đồng bộ vẫn giữ mã đăng nhập. Vào Cài đặt → Tài khoản và dữ liệu để đăng xuất từng trang, đăng xuất tất cả hoặc xoá cả dữ liệu học tập trên máy. Muốn gỡ ứng dụng và dừng nhắc việc, chọn Gỡ CourseFlow… rồi xác nhận.\n\nBài đã nộp và tài khoản trên Courses vẫn còn. Nếu dùng máy chung, hãy đăng xuất khỏi trang trường trong trình duyệt.",
        "",
    ),
];
const HELP: [(&str, &str, &str); 8] = [
    (
        "Chọn khoa và chương trình học",
        "Chọn khoa trong Cài đặt. Nếu học Công nghệ Thông tin, chọn thêm chương trình. Bạn có thể bỏ qua ngành. Dòng Chương trình đào tạo trong Cài đặt mở tệp chương trình đào tạo của ngành và khóa bạn trên trang của trường. Muốn xem thử trước khi đăng nhập, hãy mở cửa sổ dữ liệu mẫu.",
        "Thử dữ liệu mẫu",
    ),
    (
        "Kết nối và đồng bộ Courses",
        "Trong Cài đặt, chọn Kết nối bên cạnh từng trang. Đăng nhập bằng trình duyệt và cho phép mở CourseFlow. Khi phiên hết hạn, chọn Đăng nhập lại. Tắt một trang sẽ ẩn bài và ngừng nhắc hạn từ trang đó. Cũng ở đây, mục Tự làm mới chọn sau bao nhiêu phút danh sách tự cập nhật khi cửa sổ đang mở (5 đến 60 phút). Tác vụ nhắc hạn nền theo cùng chu kỳ.\n\nMỗi học kỳ, bấm Lấy từ Portal một lần rồi đăng nhập Portal HCMUS trong cửa sổ mới (tự giải CAPTCHA). Thời khoá biểu và lịch thi của bạn sẽ hiện ở Hôm nay, lịch bên cạnh và Lịch thi. Chọn Tuần ở đầu lịch để xem thời khoá biểu theo giờ cùng deadline và ca thi, hoặc bấm nút phóng to ở góc lịch để mở lịch lớn giữa màn hình. Khi tin diễn đàn hoặc tin trường báo nghỉ học, học bù hay đổi phòng, Hôm nay sẽ hiện mục Thay đổi lịch: tin rõ ràng được áp dụng ngay và có nút Hoàn tác, tin chưa chắc chờ bạn bấm Áp dụng hoặc Bỏ qua. Lịch vấn đáp, seminar, thuyết trình hay thi riêng giảng viên đăng trên diễn đàn môn học cũng được thêm vào Lịch thi theo cách đó; bài chia nhiều ca theo nhóm thì bạn chọn Áp dụng cho ca của mình. Việc bạn tạo bằng Nhắc tôi về tin này cũng được dời hạn theo cách đó khi trường đăng tin gia hạn hoặc điều chỉnh. Bật tắt từng phần, kể cả việc tự cập nhật và thông báo khi lịch thay đổi, trong Thông báo → Tuỳ chỉnh → Thay đổi lịch.",
        "Mở Cài đặt",
    ),
    (
        "Quản lý deadline",
        "Hôm nay gom việc cần làm trong ngày (tính tới 5 giờ sáng hôm sau), bài đã quá hạn, buổi học còn lại, ca thi hôm nay và ngày mai, thông báo chưa đọc và việc của ngày mai. Buổi học đã xong tự ẩn. Khi hôm nay đã xong, trang cho xem buổi học ngày mai kèm giờ và phòng, cùng mục Làm trước cho tuần này. Bấm một dòng để mở bài.\n\nBấm số lượng theo trạng thái để lọc, bấm lại để bỏ lọc. Thêm việc lưu trên máy, dùng chung mốc nhắc Deadline. Quiz có giờ đóng sẽ hiện khi Courses cho phép. Mở Quiz trên trình duyệt. Chuyển giữa Theo ngày và Theo môn. Chọn một ngày để lọc, bấm lại để bỏ lọc. Bài đã nộp vẫn hiện đến khi hết hạn. Hạn 00:00 là cuối ngày hôm trước. Chọn Nộp bài để soạn và xem lại trước khi gửi. Nếu FIT yêu cầu chọn cá nhân hoặc nhóm, Nộp bài sẽ mở biểu mẫu trong trình duyệt.",
        "Mở Deadline",
    ),
    (
        "Thiết lập lịch thi",
        "Chọn môn rồi chọn lớp. Với Thi riêng, nhập giờ rồi ngày theo mẫu 09:00 20/12/2026, ứng dụng tự thêm dấu : và /. Môn không có thi thì chọn Không thi. Lịch vấn đáp, seminar hay thi riêng giảng viên đăng trên diễn đàn môn học được thêm vào đây với tên riêng, ví dụ Vấn đáp. Muốn xem lại, mở Đã ẩn và chọn Hiện lại. Cuối danh sách có Kế hoạch năm học, mở bài kế hoạch giảng dạy và học tập mới nhất của trường.",
        "Mở Lịch thi",
    ),
    (
        "Theo dõi tin trường",
        "Chọn chủ đề, tìm không dấu theo tiêu đề, nội dung bài hoặc tên tệp đính kèm, hoặc bấm Xem tin cũ hơn. Dành cho bạn ẩn tin của khoa, chương trình hay khóa khác; khóa lấy từ mã số sinh viên trên Courses. Bấm tiêu đề để mở bài gốc. Dùng biểu tượng đánh dấu để lưu, chuông để tạo việc cá nhân hoặc dấu trừ để ẩn tin. Vào Tất cả để hiện lại.\n\nKhi bấm chuông, ứng dụng tìm hạn trong tin và tối đa 8 trang đầu của mỗi PDF đủ điều kiện. Chọn hạn nếu có nhiều mốc. Các mốc đã qua nằm trong nhóm “Đã hết hạn” để đối chiếu, không thể chọn làm hạn nhắc. Bấm số trang để mở tài liệu và kiểm tra vì bản quét có thể bị đọc sai. Nếu chỉ có ngày, bạn cần nhập thêm giờ. Kiểm tra với bài gốc rồi bấm Thêm việc để lưu.",
        "Mở Tin trường",
    ),
    (
        "Tuỳ chỉnh thông báo",
        "Chọn một chế độ, sau đó mở từng nhóm để chọn mốc nhắc hoặc chủ đề. Ngăn cách từ khoá bằng dấu phẩy. Mở Gần đây để lọc theo nguồn và đọc lại thông báo trong giờ yên lặng. Chấm xanh chỉ tin chưa đọc. Bấm biểu tượng thùng rác để xoá riêng một thông báo khỏi Gần đây (bản đã ghim vẫn còn). Bấm biểu tượng ghim để giữ thông báo quan trọng trong Đã ghim cho đến khi bạn bỏ ghim.",
        "Mở Tuỳ chỉnh",
    ),
    ("Phím tắt", "", ""),
    (
        "Câu hỏi thường gặp",
        "Thiếu bài tập? Kiểm tra trang Courses đang bật, bỏ bộ lọc ngày và bấm Làm mới.\n\nKhông thấy lời nhắc? Kiểm tra quyền thông báo của hệ điều hành, công tắc Nhận thông báo và giờ yên lặng.\n\nChưa thấy ca thi? Chọn đúng lớp, xem mục Đã ẩn và đối chiếu lịch gốc.",
        "Mở Cài đặt",
    ),
];
const CMD: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Ctrl"
};
const KEYS: [(&str, &[&str]); 8] = [
    ("Hôm nay", &[CMD, "1"]),
    ("Deadline", &[CMD, "2"]),
    ("Lịch thi", &[CMD, "3"]),
    ("Tin trường", &[CMD, "4"]),
    ("Cài đặt", &[CMD, ","]),
    ("Tìm kiếm", &["/"]),
    ("Quay lại hoặc đóng lịch lớn", &["Esc"]),
    ("Đổi trang trong phần giới thiệu", &["←", "→"]),
];
fn keys(p: Colors) -> El<'static> {
    let mut list = Column::new();
    for (i, (name, caps)) in KEYS.into_iter().enumerate() {
        let mut row = Row::new().spacing(4).align_y(Center);
        for cap in caps {
            row = row.push(
                container(label(*cap, 12, p.ink).font(BOLD))
                    .padding([3, 8])
                    .center_x(if cap.chars().count() == 1 {
                        iced::Length::Fixed(26.)
                    } else {
                        iced::Length::Shrink
                    })
                    .style(move |_| panel(p.line, 6)),
            );
        }
        if i > 0 {
            list = list.push(line(p.line));
        }
        list = list.push(
            row![label(name, 14, p.ink).width(Fill), row]
                .align_y(Center)
                .padding([10, 0]),
        );
    }
    list.into()
}
impl App {
    pub(super) fn guide_action(&mut self, action: Action) -> Task<Msg> {
        match action {
            Help => self.guide.help = true,
            Privacy => {
                self.guide.privacy = true;
            }
            Replay => self.guide.slide = Some(0),
            Next | Prev | Close => {
                if let Some(i) = self.guide.slide {
                    match action {
                        Prev if i == 0 => return Task::none(),
                        Prev => self.guide.slide = Some(i - 1),
                        Next if i + 1 < SLIDES.len() => self.guide.slide = Some(i + 1),
                        _ => {
                            self.guide.slide = None;
                            self.save_setting(platform::config_dir().join("welcome-seen"), "1");
                        }
                    }
                } else if matches!(action, Close) {
                    self.guide.close()
                } else {
                    return Task::none();
                }
            }
            Topic(i) => {
                self.guide.expanded = (self.guide.expanded != Some(i)).then_some(i);
                return Task::none();
            }
            Go(i) => {
                self.guide.close();
                if i == 5 {
                    return self.update(Msg::Alerts(notification_settings::Action::Tab(true)));
                }
                if (2..=4).contains(&i) && (self.ready() || self.preview) {
                    return self.update(Msg::Section([ASSIGNMENTS, EXAMS, NEWS][i - 2]));
                }
            }
            Dismiss => {
                self.guide.tip = None;
                return Task::none();
            }
            Demo => {
                if self.preview {
                    self.guide.close();
                    return self.update(Msg::Section(ASSIGNMENTS));
                }
                self.guide.error = std::env::current_exe()
                    .and_then(|exe| std::process::Command::new(exe).arg("--preview").spawn())
                    .err()
                    .map(|_| "Không mở được cửa sổ dữ liệu mẫu.");
                return Task::none();
            }
        }
        self.enter_page();
        widget::operation::snap_to("guide", widget::operation::RelativeOffset::START)
    }
    pub(super) fn section_tip(&mut self, section: Section) {
        self.guide.tip = None;
        if self.preview || !matches!(section, EXAMS | NEWS) {
            return;
        }
        let path = platform::config_dir().join(format!("tip-{}", section.0));
        if !path.exists() {
            self.guide.tip = Some(section);
            self.save_setting(path, "1");
        }
    }
    pub(super) fn current_tip(&self, p: Colors) -> Option<El<'static>> {
        if self.page != Page::Agenda || self.guide.tip != Some(self.section) || !self.ready() {
            return None;
        }
        let hint = if self.section == EXAMS {
            "Bấm vào môn để chọn lớp, nhập giờ thi riêng hoặc ẩn kỳ thi."
        } else {
            "Chọn chủ đề để lọc tin. Chuyển sang Tất cả để xem cả tin ngoài nhóm gợi ý."
        };
        Some(
            container(
                row![
                    icon("help", 16, p.blue),
                    label(hint, 14, p.ink).width(Fill),
                    p.text_action(label("Đã hiểu", 14, p.blue), Msg::Guide(Dismiss))
                ]
                .spacing(10)
                .align_y(Center),
            )
            .padding([6, 12])
            .style(move |_| panel(p.tint, 10))
            .into(),
        )
    }
    pub(super) fn guide_view(&self, p: Colors) -> Option<El<'static>> {
        if !self.guide.visible() {
            return None;
        }
        let t = self.enter.interpolate(0., 1., self.frame);
        let mut content = if let Some(i) = self.guide.slide {
            self.walkthrough(p, i, t)
        } else {
            let privacy = self.guide.privacy;
            let mut help = column![
                row![
                    p.square("left", Msg::Guide(Close)),
                    label(
                        if privacy {
                            "Quyền riêng tư và dữ liệu"
                        } else {
                            "Hướng dẫn sử dụng"
                        },
                        if self.width < 850. { 22 } else { 28 },
                        p.ink
                    )
                    .font(BOLD)
                    .width(Fill),
                    (!privacy).then(|| p
                        .text_action(label("Xem lại giới thiệu", 14, p.blue), Msg::Guide(Replay)))
                ]
                .align_y(Center)
                .spacing(8),
            ]
            .spacing(if self.height < 560. { 12 } else { 18 });
            let (entries, icons, groups): (_, &[&str], &[_]) = if privacy {
                help = help.push(label("CourseFlow lấy thông tin từ trường và lưu một bản trên máy này. Bạn có thể tắt đồng bộ từng trang trong Cài đặt.",16,p.muted));
                (
                    &PRIVACY[..],
                    &["db", "globe", "shield", "trash"],
                    &[
                        ("Dữ liệu học tập", 0..2),
                        ("Đăng nhập và xoá dữ liệu", 2..4),
                    ],
                )
            } else {
                (
                    &HELP[..],
                    &[
                        "cap",
                        "refresh",
                        "hourglass",
                        "exam",
                        "news",
                        "bell",
                        "command",
                        "help",
                    ],
                    &[("Bắt đầu", 0..2), ("Học tập", 2..6), ("Trợ giúp", 6..8)],
                )
            };
            for (heading, topics) in groups.iter().cloned() {
                let mut rows = Vec::new();
                for i in topics {
                    let (name, copy, action) = entries[i];
                    let expanded = self.guide.expanded == Some(i);
                    let accent = if expanded { p.blue } else { p.muted };
                    let toggle = p
                        .settings_btn(
                            row![
                                icon(icons[i], 16, accent),
                                label(name, 16, if expanded { p.blue } else { p.ink }).width(Fill),
                                crate::icons::rotated_icon(
                                    "right",
                                    16,
                                    accent,
                                    if expanded { 90. } else { 0. }
                                )
                            ]
                            .align_y(Center)
                            .spacing(12),
                            Msg::Guide(Topic(i)),
                        )
                        .padding([if self.height < 560. { 9 } else { 11 }, 14])
                        .width(Fill);
                    let mut topic = column![toggle];
                    if expanded {
                        let mut answer = column![].spacing(10);
                        answer = if copy.is_empty() {
                            answer.push(keys(p))
                        } else {
                            answer.push(label(copy, 14, p.muted))
                        };
                        if !action.is_empty() {
                            let action = if (2..=4).contains(&i) && !self.ready() && !self.preview {
                                "Thiết lập thông tin học tập"
                            } else {
                                action
                            };
                            answer = answer.push(p.btn(
                                label(action, 14, p.blue).font(BOLD),
                                Msg::Guide(if i == 0 { Demo } else { Go(i) }),
                                p.tint,
                            ));
                        }
                        topic = topic.push(
                            container(answer).padding(padding::left(42).right(28).bottom(14)),
                        );
                    }
                    rows.push(topic.into());
                }
                help = help.push(
                    column![
                        label(heading, 14, p.muted).font(BOLD),
                        p.settings_group(rows)
                    ]
                    .spacing(6),
                );
            }
            help.max_width(680)
        };
        if let Some(error) = self.guide.error {
            content = content.push(label(error, 14, p.danger));
        }
        let view = container(content).padding([20, 28]).center_x(Fill);
        let page = container(quiet_scroll(view).id("guide"));
        let page = if self.guide.slide.is_some() {
            page.center(Fill)
        } else {
            page.width(Fill).height(Fill)
        };
        Some(page.style(move |_| panel(p.paper, 0)).into())
    }
    fn walkthrough(&self, p: Colors, i: usize, t: f32) -> Column<'static, Msg> {
        let (title, copy) = SLIDES[i];
        let short = self.height < 540.;
        let logo = svg(svg::Handle::from_memory(
            &include_bytes!("../assets/logo.svg")[..],
        ))
        .width(26)
        .height(26);
        let head = row![
            logo,
            label("CourseFlow", 16, p.ink).font(BOLD),
            gap(),
            p.text_action(
                label(
                    if self.guide.help {
                        "Đóng"
                    } else {
                        "Bỏ qua"
                    },
                    14,
                    p.muted
                ),
                Msg::Guide(Close)
            )
        ]
        .align_y(Center)
        .spacing(8);
        let wide = self.width >= 840.;
        let c = p.entrance(stage(t, 0));
        let accent = mix(p.muted, p.blue, glide(((t - 0.35) / 0.55).clamp(0., 1.)));
        let sample = |n, symbol, name, value| {
            let a = row_stage(t, n);
            let color = p.fade(a);
            container(
                row![
                    icon(symbol, 16, color.muted),
                    label(name, 14, color.ink).width(Fill),
                    label(value, 14, accent.scale_alpha(a)).font(BOLD)
                ]
                .align_y(Center)
                .spacing(10),
            )
            .padding(row_padding(if short { 7. } else { 10. }, 0., a))
        };
        let caption = |name| label(name, 14, c.muted).font(BOLD);
        let demo = match i {
            0 => column![
                caption("Sắp đến hạn (ví dụ)"),
                sample(0, "hourglass", "Nộp bài thực hành", "Hôm nay"),
                line(p.line),
                sample(3, "exam", "Thi Cơ sở dữ liệu", "Ngày mai")
            ],
            1 => column![
                caption("Ví dụ sau khi đăng nhập"),
                sample(0, "cap", "Khoa", "Toán – Tin học"),
                line(p.line),
                row![
                    icon("user", 16, p.muted),
                    label("Courses HCMUS", 14, p.ink).width(Fill),
                    icon("tick", 16, accent.scale_alpha(row_stage(t, 3))),
                    label("Đã kết nối", 14, accent.scale_alpha(row_stage(t, 3))).font(BOLD)
                ]
                .align_y(Center)
                .spacing(8)
                .padding(row_padding(9., 0., row_stage(t, 3)))
            ],
            2 => column![
                caption("Hôm nay (ví dụ)"),
                sample(0, "today", "Cấu trúc dữ liệu, phòng I92", "07:30"),
                line(p.line),
                sample(3, "exam", "Thi Cơ sở dữ liệu", "Thứ Sáu")
            ],
            _ => column![
                caption("Nhắc hạn (ví dụ)"),
                sample(0, "hourglass", "Lab 05: Cây nhị phân", "21:00"),
                line(p.line),
                sample(3, "bell", "Nhắc trước", "1 giờ")
            ],
        }
        .spacing(4)
        .width(Fill);
        let preview = container(demo)
            .padding(if short { 14 } else { 20 })
            .width(Fill)
            .style(move |_| p.surface(14));
        let intro = column![
            label(title, if short { 22 } else { 28 }, c.ink).font(BOLD),
            label(copy, 16, c.muted)
        ]
        .width(Fill)
        .spacing(12);
        let body: El<'static> = if wide {
            container(row![intro, preview].spacing(40).align_y(Center))
                .center_y(if short { 200 } else { 238 })
                .into()
        } else {
            column![intro, preview]
                .spacing(if short { 14 } else { 22 })
                .into()
        };
        let mut dots = Row::new().align_y(Center).spacing(6);
        for n in 0..SLIDES.len() {
            dots = dots.push(
                container(space())
                    .height(6)
                    .width(if n == i { 20 } else { 6 })
                    .style(move |_| panel(if n == i { p.blue } else { p.rule }, 3)),
            );
        }
        let back = if i == 0 {
            p.btn(
                label("Thử dữ liệu mẫu", 14, p.blue).font(BOLD),
                Msg::Guide(Demo),
                p.tint,
            )
            .padding([10, 14])
        } else {
            p.text_action(label("Quay lại", 14, p.ink), Msg::Guide(Prev))
        };
        let next = p
            .text_action(
                row![
                    label(
                        if i + 1 < SLIDES.len() {
                            "Tiếp theo"
                        } else if self.guide.help {
                            "Hoàn tất"
                        } else {
                            "Bắt đầu sử dụng"
                        },
                        14,
                        p.blue
                    )
                    .font(BOLD),
                    icon("right", 16, p.blue)
                ]
                .spacing(6)
                .align_y(Center),
                Msg::Guide(Next),
            )
            .padding([10, 14])
            .style(move |_, status| button::Style {
                text_color: p.blue,
                background: Some(
                    match status {
                        button::Status::Hovered => p.tint,
                        button::Status::Pressed => p.hover,
                        _ => p.next,
                    }
                    .into(),
                ),
                border: border::rounded(11).width(4).color(p.paper),
                ..Default::default()
            });
        column![
            head,
            body,
            row![
                container(back).width(Fill),
                dots,
                container(next).align_right(Fill)
            ]
            .align_y(Center)
        ]
        .spacing(if short { 16 } else { 28 })
        .width(Fill)
        .max_width(if wide { 850 } else { 540 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn privacy_returns_to_settings_without_expanding_help() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Guide(Privacy));
        assert!(app.guide.visible());
        assert_eq!(app.guide.expanded, None);
        let _ = app.update(Msg::Guide(Topic(3)));
        assert_eq!(app.guide.expanded, Some(3));
        let _ = app.update(Msg::Escape);
        assert!(!app.guide.visible());
        assert_eq!(app.page, Page::Settings);
        assert_eq!(app.guide.expanded, None);
    }
    #[test]
    fn tour_can_finish_or_skip_and_replay_without_changing_settings() {
        let (mut app, _) = App::new(true);
        assert!(!app.guide.visible());
        app.guide.slide = Some(0);
        let _ = app.update(Msg::Guide(Prev));
        for n in 0..SLIDES.len() {
            assert_eq!(app.guide.slide, Some(n));
            let _ = app.update(Msg::Guide(Next));
        }
        assert!(!app.guide.visible());
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Guide(Help));
        let _ = app.update(Msg::Guide(Replay));
        let _ = app.update(Msg::ChooseSuggestion);
        assert_eq!(app.guide.slide, Some(1));
        let _ = app.update(Msg::Escape);
        assert!(app.guide.help && app.guide.slide.is_none());
        let _ = app.update(Msg::Escape);
        assert!(!app.guide.visible());
        assert_eq!(app.page, Page::Settings);
    }
    #[test]
    fn help_links_and_external_notices_leave_the_guide() {
        let (mut app, _) = App::new(true);
        for (i, section) in [ASSIGNMENTS, EXAMS, NEWS].into_iter().enumerate() {
            let _ = app.update(Msg::Settings);
            let _ = app.update(Msg::Guide(Help));
            let _ = app.update(Msg::Guide(Topic(i + 2)));
            let _ = app.update(Msg::Guide(Go(i + 2)));
            assert_eq!((app.page, app.section), (Page::Agenda, section));
            assert!(!app.guide.visible());
        }
        let _ = app.update(Msg::Guide(Go(5)));
        assert_eq!(app.page, Page::Inbox);
        assert!(app.alerts.editing);
        app.guide.slide = Some(2);
        app.show("");
        assert!(!app.guide.visible() && !app.alerts.editing);
    }
}
