use super::*;
use iced::advanced::widget::{
    Id, Operation,
    operation::{Outcome, Scrollable},
};
use iced::widget::column;

#[derive(Clone, Copy, Debug)]
pub(super) enum Action {
    Help,
    Privacy,
    Replay,
    Start,
    RevealStep,
    ScrollTo(u8, f32, f32),
    Forward,
    Back,
    Skip,
    Close,
    Next,
    Prev,
    Topic(usize),
    ListScroll(f32),
    Go(usize),
    Demo,
    Dismiss,
}
use Action::*;
#[derive(Default)]
pub(super) struct Guide {
    pub(super) step: u8,
    previous: u8,
    transition: Option<Animation<bool>>,
    scroll: Option<(f32, f32, Animation<bool>)>,
    help: bool,
    privacy: bool,
    slide: Option<usize>,
    expanded: Option<usize>,
    list_y: f32,
    tip: Option<Section>,
    pub(super) error: Option<&'static str>,
    logo: Option<splash::IntroLogo>,
}
impl Guide {
    fn saved_step(value: &str) -> u8 {
        value
            .strip_prefix("step-")
            .and_then(|n| n.parse().ok())
            .filter(|n| (1..=6).contains(n))
            .unwrap_or(0)
    }
    pub(super) fn new(preview: bool) -> Self {
        let dir = platform::config_dir();

        let step = if preview {
            0
        } else {
            fs::read_to_string(dir.join("welcome-seen"))
                .ok()
                .map(|s| Self::saved_step(&s))
                .unwrap_or(0)
        };
        Self {
            step,

            ..Self::default()
        }
    }
    pub(super) fn visible(&self) -> bool {
        self.help || self.privacy || self.slide.is_some()
    }
    pub(super) fn close(&mut self) {
        self.step = 0;
        self.previous = 0;
        self.transition = None;
        self.scroll = None;
        self.help = false;
        self.privacy = false;
        self.expanded = None;
        self.list_y = 0.;
        self.slide = None;
        self.error = None;
    }
}

const SLIDES: [(&str, &str); 2] = [
    (
        "Chào bạn đến với Lumus",
        "Lumus gom deadline trên Courses, thời khoá biểu, lịch thi và tin trường vào một cửa sổ, rồi nhắc bạn trước hạn. Muốn xem trước mà chưa đăng nhập, bấm Xem thử trước.",
    ),
    (
        "Thiết lập cùng Lumus",
        "Bắt đầu bằng việc chọn khoa. Sau đó, bạn có thể kết nối Courses để lấy bài tập và Portal để xem lịch học. Bạn có thể đăng nhập sau.",
    ),
];
const PRIVACY: [(&str, &str, &str); 4] = [
    (
        "Máy lưu những gì?",
        "Để bạn xem lại khi mất mạng, Lumus lưu tên môn, danh sách tài liệu và liên kết của môn, nội dung bài tập, hạn nộp, trạng thái nộp, lịch thi và tin trường. Mục Môn học chỉ tải tệp khi bạn bấm Tải về. Đăng xuất vẫn giữ các tệp này trên máy. Bạn có thể xoá bản lưu trong từng môn hoặc trong Tài khoản và dữ liệu. Máy cũng lưu lựa chọn của bạn, tối đa 200 thông báo gần nhất, việc cá nhân, tin đã lưu và các thông báo bạn ghim (tối đa 50, đến khi bạn bỏ ghim). Nếu bạn lấy dữ liệu từ Portal, máy lưu thời khoá biểu và lịch thi của bạn, cùng những thay đổi lịch đọc được từ tin diễn đàn và tin trường. Nếu bạn kết nối Google Classroom, máy còn lưu lớp, bài tập, dòng đầu của bài đăng, tên tài liệu và liên kết đính kèm; ngắt kết nối sẽ xoá. Khoá học của bạn được suy ra từ mã số sinh viên trong tài khoản Courses và chỉ lưu năm khoá, không lưu mã số.\n\nNếu bật Kết nối AI, trợ lý có thể gửi dữ liệu được cấp quyền cho nhà cung cấp. Kết nối AI không truy cập dữ liệu Google Calendar. Người dùng chung tài khoản máy tính có thể đọc các tệp đã lưu. Hãy khoá màn hình khi rời máy.",
        "",
    ),
    (
        "Thông tin nào được gửi tới trường?",
        "Khi đồng bộ, Lumus gửi mã đăng nhập cho trang Courses bạn đã kết nối để lấy bài tập, tài liệu môn học và tin diễn đàn. Nếu bạn kết nối Google Classroom, Lumus đọc từ Google lớp, bài tập, trạng thái nộp và, khi bạn cho phép, tài liệu và bài đăng của lớp. Trên biểu mẫu FIT mở trong trình duyệt, tệp có thể được tải lên ngay khi bạn chọn. Ứng dụng tải lịch thi và tin công khai từ trang của trường (HCMUS, CTSV, Khảo thí, các khoa và ctda.hcmus.edu.vn; đọc lại bài sau 6 giờ và trích chữ từ PDF công khai đủ điều kiện khi có pdftotext). Khi đồng bộ, ứng dụng tải PDF kế hoạch năm học, chương trình đào tạo và (với Chương trình Đề án khoa CNTT) thời khoá biểu PDF từ trang trường hoặc Google Drive để bạn mở ngoại tuyến. Lumus tải danh mục ngành, mốc học kỳ và liên kết tài liệu công khai từ GitHub mỗi ngày. Máy tự đối chiếu với hồ sơ của bạn, không gửi ngành, khóa hay tài khoản lên GitHub. Khi bạn bấm Lấy từ Portal, bạn đăng nhập trang Portal HCMUS chính thức trong cửa sổ riêng; trang đó đọc thời khoá biểu và lịch thi rồi chuyển về máy, Lumus không thấy mật khẩu (Portal CTĐA khoa CNTT chỉ lấy lịch học). Khi bạn bấm Nhắc tôi ở Tin trường, ứng dụng có thể tải PDF công khai từ HCMUS, web khoa, ctda.hcmus.edu.vn và Google Drive. Riêng với tệp đính kèm tin trường, Lumus nhận dạng chữ trên máy, lưu chữ và nguồn tối đa 10 MB rồi bỏ PDF và ảnh trang. Việc lọc tin theo từ khoá, theo khoá học và việc tìm nghỉ học, học bù, đổi phòng hay lịch vấn đáp trong tin đều diễn ra trên máy. Khi bạn xác nhận lưu nháp hoặc nộp bài, ứng dụng gửi nội dung và tệp đã duyệt tới Courses. Nếu bạn kết nối Google Calendar, chỉ các nhóm bạn đang bật (Lịch học, Lịch thi, Hạn nộp, Việc riêng) mới được đồng bộ hai chiều trên lịch Lumus trong tài khoản Google của bạn; Lumus chỉ đọc và ghi sự kiện trên lịch Lumus đã liên kết.\n\nTác vụ nhắc việc có thể tiếp tục kiểm tra khi bạn đóng cửa sổ.\n\nMỗi ngày một lần, Lumus hỏi GitHub xem có bản mới không. Yêu cầu này không gửi thông tin cá nhân và có thể tắt trong Cài đặt → Cập nhật → Tự kiểm tra bản mới. Chấm xanh trên biểu tượng Cài đặt báo có bản mới. Trong Cài đặt → Cập nhật, bấm Kiểm tra ngay để xem kết quả tại chỗ, kể cả khi đã tắt kiểm tra tự động. Trên macOS, Windows x64 và Linux x86_64 cài từ gói tar.gz, bấm Cập nhật để Lumus tải bản mới, kiểm tra mã SHA-256, cài đặt rồi tự mở lại. Trên Mac, hãy đặt Lumus.app trong /Applications hoặc ~/Applications và bảo đảm bạn có quyền ghi vào thư mục đó. Nếu chỉ thấy Mở trang tải, hãy tải bản mới rồi cài đè. Không bấm Gỡ Lumus khi cập nhật.\n\nChỉ khi bạn bấm Gửi trong Góp ý và báo lỗi, nội dung bạn nhập, cách liên hệ (nếu có), phiên bản ứng dụng và hệ điều hành mới được gửi tới nhà phát triển qua Google Forms.\n\nKhi thấy kết quả sai, chọn “Chưa đúng” hoặc “Lumus bỏ sót điều gì?” rồi chọn lý do. Chỉ khi bạn bấm Gửi, Lumus mới gửi báo cáo qua Google Forms cho nhà phát triển. Báo cáo gồm lý do, mục xảy ra lỗi, cách Lumus tạo kết quả, phiên bản ứng dụng, hệ điều hành và đường dẫn bài gốc nếu là tin công khai của trường hoặc khoa. Ghi chú chỉ gửi khi bạn điền. Nội dung kết quả chỉ gửi khi bạn chọn “Gửi kèm nội dung này”. Bạn có thể xem lại trước khi gửi.",
        "",
    ),
    (
        "Lumus có giữ mật khẩu của tôi không?",
        "Bạn đăng nhập trên trang của trường, trong trình duyệt. Lumus lưu mã truy cập do Courses cấp trong kho bảo mật của hệ điều hành để bạn không phải đăng nhập mỗi lần. Trên Linux không có kho mật khẩu thì mã nằm trong một tệp riêng ở thư mục cấu hình của Lumus, chỉ tài khoản của bạn đọc được. Riêng khi nộp bài FIT hoặc bài cần cam kết trực tiếp, cửa sổ WebView `lumus-portal` giữ hồ sơ riêng `courses-webview/<site>` (tách khỏi `portal-webview`; trên macOS chạy ẩn danh không lưu đĩa), xuất các cookie khớp máy chủ Courses để Lumus tự xác minh tài khoản rồi lưu phiên đã mã hoá vào kho bảo mật của máy. Nếu kho không dùng được hoặc phiên quá lớn, bản sao chỉ nằm trong RAM. Lumus tự dùng lại phiên còn hiệu lực sau khi mở lại ứng dụng và thử gia hạn khi đồng bộ, tối đa một lần mỗi 25 phút cho mỗi trang đang bật. Kết nối lại, đăng xuất hoặc xoá dữ liệu sẽ xoá phiên.\n\nChỉ cho phép mở Lumus khi bạn vừa bấm Kết nối hoặc Đăng nhập lại. Đừng chia sẻ đường dẫn trả về sau khi đăng nhập.",
        "",
    ),
    (
        "Làm sao xoá dữ liệu trên máy?",
        "Tắt đồng bộ vẫn giữ mã đăng nhập. Vào Cài đặt → Tài khoản và dữ liệu để đăng xuất từng trang, đăng xuất tất cả hoặc xoá cả dữ liệu học tập trên máy. Muốn gỡ ứng dụng và dừng nhắc việc, chọn Gỡ Lumus… rồi xác nhận.\n\nBài đã nộp và tài khoản trên Courses vẫn còn. Nếu dùng máy chung, hãy đăng xuất khỏi trang trường trong trình duyệt.",
        "",
    ),
];
const SPLIT: f32 = 900.;
const HELP_TABS: [Section; 4] = [ASSIGNMENTS, EXAMS, NEWS, SUBJECTS];
const HELP: [(&str, &str, &str); 12] = [
    (
        "Chọn khoa và chương trình học",
        "1. Chọn khoa ngay khi mở Lumus lần đầu. Nếu chưa thấy khoa của mình, bấm Khoa khác. Bạn có thể đổi lại trong Cài đặt. Nếu khoa hoặc ngành chỉ có một lựa chọn ngành hay chương trình, Lumus tự điền sẵn. Nếu học tại khoa Công nghệ Thông tin, chọn thêm chương trình học.\n\n2. Chọn ngành nếu bạn muốn tải chương trình đào tạo. Bạn có thể bổ sung ngành sau.\n\n3. Bấm Đăng nhập Courses hoặc Để sau. Khi có deadline đầu tiên, bấm Bật nhắc nếu muốn nhận thông báo trước một ngày. Kết nối Courses để Lumus xác định khoá nhập học. Khi có PDF phù hợp, bấm Chương trình đào tạo trong Cài đặt để mở bản trên máy.\n\nBạn có thể xem trước giao diện bằng dữ liệu mẫu trước khi đăng nhập.",
        "Thử dữ liệu mẫu",
    ),
    (
        "Kết nối và đồng bộ Courses",
        "1. Mở Cài đặt → Courses. Kết nối trang Courses bạn học, đăng nhập trong trình duyệt rồi cho phép mở Lumus. Ứng dụng sẽ đồng bộ các môn đang học. Khi hết phiên, chọn Đăng nhập lại.\n\n2. Chọn chu kỳ Tự làm mới từ 5 đến 60 phút. Tác vụ nhắc hạn nền dùng cùng chu kỳ. Tắt một trang để ẩn bài và ngừng nhắc hạn từ trang đó. Trong Cài đặt → Giao diện, chọn cỡ chữ 90%, 100%, 110% hoặc 125%. Ở cửa sổ nhỏ, Lumus tự giảm cỡ chữ để vừa màn hình.\n\n3. Nếu muốn xem thời khoá biểu, vào Cài đặt → Đồng bộ → Thêm nguồn → Portal HCMUS rồi chọn Lấy từ Portal. Mỗi học kỳ, mở lại Portal HCMUS trong Đồng bộ để lấy lịch mới. Đăng nhập Portal HCMUS và tự giải CAPTCHA. Riêng Chương trình Đề án khoa CNTT (Tăng cường tiếng Anh, Tiên tiến) dùng Portal CTĐA. Chọn học kỳ, nhập ngày nếu thiếu PDF rồi chọn Lấy lịch. Lumus đối chiếu PDF của khoa để bổ sung phòng. Kiểm tra buổi học ở Hôm nay. Mở Lịch rồi chọn Tuần để xem theo giờ hoặc Tháng để xem nhiều tuần. Bấm một buổi học để xem chi tiết.\n\n4. Khi có tin nghỉ, học bù hay đổi phòng, mở buổi học ở Hôm nay để kiểm tra. Nếu Lumus đã đổi lịch, bạn có thể bấm Hoàn tác. Trong Cần bạn xác nhận, chọn Thêm vào lịch hoặc Bỏ qua.\n\nCa vấn đáp, seminar, thuyết trình và thi riêng trên diễn đàn cũng được xử lý như vậy. Nếu có nhiều ca, chỉ áp dụng ca của nhóm bạn. Hạn tìm thấy trong bài đăng chỉ là gợi ý. Mở thông báo, đối chiếu đoạn trích với bài gốc rồi bấm Thêm hạn hoặc Xác nhận hạn. Bạn có thể sửa giờ hoặc bỏ qua. Nếu thiếu giờ, hãy nhập giờ trước khi lưu. “Đến hết ngày” được tính là 23:59. Chọn Hoàn tác để bỏ thay đổi.\n\nĐể đổi cách xử lý, mở Cài đặt, bấm Nhắc trước khi nộp rồi chọn Thay đổi lịch.",
        "Mở Cài đặt",
    ),
    (
        "Hỏi Lumus và deadline",
        "Gõ câu hỏi vào ô tìm kiếm trên thanh trên cùng rồi chọn Hỏi Lumus, hoặc bấm / rồi Enter. Bạn có thể chuyển giữa các màn chính và Thông báo mà vẫn giữ cuộc trò chuyện. Khung chat ẩn trong Cài đặt.\n\nThử hỏi “Có tin học phí tuần này?” rồi nhắn tiếp “Còn tuần trước?”. Để tìm riêng trong Thông báo, hỏi “Thông báo có tin học phí nào?”. Lumus tìm trong dữ liệu đã lưu và không xác nhận bạn đã đóng tiền. Khi có nhiều môn trùng tên, gửi thêm mã môn. Bấm dấu + trong khung chat để bắt đầu lại.\n\nKhi thấy kết quả sai, chọn “Chưa đúng” hoặc “Lumus bỏ sót điều gì?” rồi chọn lý do. Chỉ khi bạn bấm Gửi, Lumus mới gửi báo cáo qua Google Forms cho nhà phát triển. Báo cáo gồm lý do, mục xảy ra lỗi, cách Lumus tạo kết quả, phiên bản ứng dụng, hệ điều hành và đường dẫn bài gốc nếu là tin công khai của trường hoặc khoa. Ghi chú chỉ gửi khi bạn điền. Nội dung kết quả chỉ gửi khi bạn chọn “Gửi kèm nội dung này”. Bạn có thể xem lại trước khi gửi.\n\nChọn Quét trên đầu khung chat. Kéo ảnh vào khung hoặc dán văn bản, bấm Phân tích rồi dùng mũi tên quay lại để tiếp tục chat. Kiểm tra ngày đăng, môn và thời hạn trước khi lưu việc, đề xuất đổi lịch hoặc gắn yêu cầu vào bài nộp.\n\nHôm nay cho biết giờ học, phòng và các bài cần nộp trước 5 giờ sáng hôm sau. Bấm ô môn để xem chi tiết. Kéo vạch thời gian xuống rồi thả để làm mới. Nhấn giữ Đóm rồi thả để đổi nền sáng hoặc tối. Trong Cài đặt → Giao diện, bạn có thể tắt Đóm. Đóm đứng trên vạch giờ của buổi học tiếp theo. Khi hết tiết, Hôm nay hiện buổi học tới cùng giờ và phòng nếu có lịch. Bấm một dòng để mở bài. Bấm vòng tròn để đánh dấu bài đã nộp hoặc việc đã xong. Lumus ngừng nhắc mục đó. Thao tác này chỉ lưu trên máy, không nộp bài lên Courses.\n\nMở Đã xong để xem lại theo ngày. Bấm Hoàn tác để đưa mục bạn đánh dấu trở lại danh sách. Bài đã nộp trên Courses không có nút hoàn tác.\n\nMở bộ lọc để chọn trạng thái. Bấm dấu × cạnh trạng thái để bỏ lọc. Thêm việc lưu trên máy, dùng chung mốc nhắc Deadline. Quiz có giờ đóng sẽ hiện khi Courses cho phép. Mở Quiz trên trình duyệt. Trong bộ lọc ở đầu danh sách, bật Nhóm theo môn hoặc tắt để xếp theo ngày. Bài đã nộp vẫn hiện đến khi hết hạn. Hạn 00:00 là cuối ngày hôm trước. Chọn Nộp bài để soạn và xem lại trước khi gửi. Bài FIT chọn cá nhân hoặc nhóm và cam kết nộp bài cũng nộp ngay trong Lumus sau khi đăng nhập phiên web Courses trong cửa sổ tích hợp (dùng lại khi còn hiệu lực, đăng nhập lại khi hết hạn hoặc đổi tài khoản; bài FIT chưa từng nộp cũng có thể cần phiên web để kiểm tra `fitnhom`). Sau khi lưu nháp hoặc nộp thành công, Lumus nhớ lựa chọn cá nhân hoặc nhóm theo từng môn và tài khoản trên máy này. Nếu bài tiếp theo chưa có lựa chọn, bấm Dùng nhóm gần nhất của môn này hoặc Dùng lại lựa chọn làm một mình. Lumus chỉ điền những bạn còn trong danh sách lớp và báo số bạn bị thiếu. Bạn vẫn cần xem lại và xác nhận trước khi gửi. Đăng xuất sẽ xoá nhóm đã nhớ của trang đó. Khi máy thiếu WebView hoặc biểu mẫu có trường mới chưa hỗ trợ, bạn vẫn mở được trên trình duyệt.",
        "Mở Deadline",
    ),
    (
        "Thiết lập lịch thi",
        "Bạn có thể xem lịch thi công khai trên trang Khảo thí HCMUS (và bảng chi tiết trên ctda.hcmus.edu.vn nếu học Chương trình Đề án CNTT) mà không cần đăng nhập. Khi bạn kết nối Courses, Lumus đối chiếu môn và lớp của bạn với lịch trường để tìm ca thi. Portal HCMUS là tuỳ chọn: với các chương trình dùng Portal HCMUS, Lumus cũng nhận ca thi cá nhân nếu trường đã công bố trên Portal.\n\nTrong Lịch, chọn Tuần hoặc Tháng. Bấm ô môn để xem giờ và phòng. Chọn Xem tất cả ca thi dưới lịch. Bấm Xem lịch thi gốc để đối chiếu với thông báo của trường. Nếu chưa khớp ca, chọn môn rồi chọn lớp. Với Thi riêng, nhập giờ rồi ngày theo mẫu 09:00 20/12/2026, ứng dụng tự thêm dấu : và /. Môn không có thi thì chọn Không thi. Lịch vấn đáp, seminar hay thi riêng giảng viên đăng trên diễn đàn môn học được thêm vào đây với tên riêng, ví dụ Vấn đáp. Muốn xem lại, mở Đã ẩn và chọn Hiện lại. Cuối danh sách có Kế hoạch năm học, mở PDF kế hoạch giảng dạy và học tập đã tải về máy. Khi có bản mới, ứng dụng tự thay bản cũ sau khi tải thành công.",
        "Mở Lịch",
    ),
    (
        "Theo dõi tin trường",
        "Lumus lấy tin từ HCMUS, CTSV, Khảo thí, trang web khoa bạn chọn và (với Chương trình Đề án CNTT) ctda.hcmus.edu.vn, đồng thời tự ẩn tin sau đại học và hệ đào tạo khác (từ xa, vừa làm vừa học, văn bằng 2). Chọn chủ đề, tìm không dấu theo tiêu đề, nội dung bài hoặc tên tệp đính kèm, hoặc cuộn để nạp thêm tin cũ hơn. Dành cho bạn ẩn tin của khoa, chương trình hay khoá khác; khoá lấy từ mã số sinh viên trên Courses. Bấm tiêu đề để đọc tin. Chọn Mở bài gốc để xem trên trang trường. Trong menu ⋯ của bài, chọn Lưu tin, Nhắc tôi hoặc Ẩn tin. Nút lọc trên thanh trên cùng mở bộ lọc và nút Làm mới. Vào Tất cả để hiện lại.\n\nKhi bấm Nhắc tôi, ứng dụng tìm hạn trong tin và tối đa 8 trang đầu của mỗi PDF đủ điều kiện. Chọn hạn nếu có nhiều mốc. Các mốc đã qua nằm trong nhóm “Đã hết hạn” để đối chiếu, không thể chọn làm hạn nhắc. Bấm số trang để mở tài liệu và kiểm tra vì bản quét có thể bị đọc sai. Nếu chỉ có ngày, bạn cần nhập thêm giờ. Kiểm tra với bài gốc rồi bấm Thêm việc để lưu.",
        "Mở Tin trường",
    ),
    (
        "Tìm môn và tải tài liệu",
        "1. Mở Môn học để xem kỳ hiện tại. Bấm nút lọc trên thanh trên cùng để chọn kỳ. Dùng mũi tên hai bên năm học, rồi chọn HK 1, HK 2 hoặc Hè. Bấm Kỳ hiện tại để quay về. Nếu thiếu môn, thử Chưa rõ kỳ (nếu có), kiểm tra trang Courses đã kết nối rồi bấm Làm mới.\n\n2. Tìm theo tên hoặc mã môn rồi mở môn. Bấm email để soạn thư hoặc Sao chép để lấy địa chỉ. Lumus chỉ hiện thông tin giảng viên mà Courses cho phép xem.\n\n3. Trong Tài liệu môn học, tìm đúng tuần hoặc chủ đề rồi bấm Tải về. Bấm Mở để xem bản đã lưu kể cả khi mất mạng. Liên kết dẫn đến tài liệu (Google Drive, PDF…) nằm cùng tuần, bấm Mở để xem trong trình duyệt; liên kết không được lưu ngoại tuyến. Lớp Google Classroom bạn theo dõi cũng có tài liệu, bài đăng và tệp đính kèm trong môn. Bấm để mở trong trình duyệt. Để kết nối, vào Cài đặt → Đồng bộ → Thêm nguồn → Google Classroom. Quyền đọc tài liệu và bài đăng là tuỳ chọn. Nếu thiếu, mở Google Classroom trong Đồng bộ rồi chọn Cấp thêm quyền. Với tệp trên 512 MiB, chọn Tải trên Courses để mở trực tiếp hoặc Mở trên Courses.\n\n4. Khoảng 30 phút một lần, Lumus kiểm tra tài liệu và liên kết. Lần đầu chỉ ghi nhận những gì đã có. Sau đó, mở thông báo Tài liệu mới → Mở môn học để xem các mục Mới hoặc Đã cập nhật. Bạn có thể tắt Tài liệu và liên kết mới trong Tuỳ chỉnh thông báo.\n\n5. Trong Môn học, mở môn, bấm Đánh dấu đã kết thúc rồi xác nhận. Lumus ẩn các buổi học và học bù từ hôm nay của đúng mã môn và học kỳ. Khi đồng bộ thành công, các buổi này cũng được gỡ khỏi lịch do Lumus tạo trên Google Calendar. Lịch thi, hạn nộp, tài liệu và sự kiện tự tạo vẫn được giữ. Chọn Mở lại môn để khôi phục lịch trong khoảng đồng bộ. Nếu thiếu mã môn hoặc học kỳ, ứng dụng chỉ đổi trạng thái trong danh sách.",
        "Mở Môn học",
    ),
    (
        "Dung lượng và tài liệu kỳ cũ",
        "Xoá một tệp trong Môn học bằng cách bấm Xoá rồi Xoá trên máy. Bạn có thể tải lại nếu Courses vẫn cho phép. Để xem dung lượng, mở Cài đặt → Tài khoản và dữ liệu → Tài liệu đã tải. Nút Xoá tất cả bên cạnh một môn chỉ xoá các tệp của môn đó sau khi bạn xác nhận.\n\nKhi sang kỳ mới, nếu còn tệp của các kỳ trước, chọn Giữ lại tất cả để tắt lời nhắc đến kỳ sau. Hoặc chọn Xem và xoá, kiểm tra năm học, đánh dấu từng môn rồi xác nhận số tệp và dung lượng. Không môn nào được chọn sẵn. Tệp chưa rõ kỳ và tệp của kỳ hiện tại hoặc tương lai được giữ lại. Bản trên Courses không thay đổi.",
        "Mở Tài khoản và dữ liệu",
    ),
    (
        "Chương trình đào tạo, kế hoạch năm học và TKB (PDF)",
        "Trong Cài đặt, chọn ngành và chương trình học nếu được yêu cầu. Kết nối Courses để Lumus xác định khoá nhập học. Khi đủ thông tin, bấm Chương trình đào tạo để mở PDF đúng ngành và khoá.\n\nỞ cuối mục Lịch, bấm Kế hoạch năm học để xem kế hoạch giảng dạy. Tệp này được tải theo chương trình học ngay cả khi chưa biết ngành hoặc khoá. Riêng Chương trình Đề án khoa CNTT có thêm nút Mở TKB (PDF) trong Cài đặt và trên tiêu đề lịch tuần để tải thời khoá biểu PDF từ ctda.hcmus.edu.vn.\n\nCác PDF công khai tự tải khi đồng bộ. Khi mất mạng, bấm vào mục tương ứng để mở bản đã lưu. Bản mới chỉ thay bản cũ sau khi tải và kiểm tra xong. Nếu chưa có tệp, kiểm tra mạng rồi bấm lại. Nếu tệp đã tải nhưng không mở được, chọn ứng dụng đọc PDF mặc định trên máy.",
        "Mở Cài đặt",
    ),
    (
        "Đồng bộ Google Calendar",
        "1. Mở Cài đặt → Đồng bộ → Thêm nguồn → Google Calendar. Chọn ít nhất một nhóm sự kiện. Bấm Kết nối. Đăng nhập trong trình duyệt và cấp quyền. Nếu đã đóng trang đăng nhập, bấm Huỷ rồi thử lại. Chưa thấy mục này? Hãy hoàn tất chọn khoa và chương trình học, rồi kiểm tra bản Lumus có hỗ trợ Google Calendar không.\n\n2. Mở Google Calendar và bật hiển thị lịch Lumus (lịch cũ có thể mang tên CourseFlow). Bạn có thể bật hoặc tắt từng nhóm dữ liệu đồng bộ: Lịch học, Lịch thi, Hạn nộp và Việc riêng, từ hôm qua đến 35 ngày tới. Nếu tự quản lý thời khoá biểu trên Google Calendar, tắt mục Lịch học để không bị ghi đè. Thiếu buổi học? Với chương trình hỗ trợ Portal HCMUS, mở Portal HCMUS trong Đồng bộ rồi chọn Lấy từ Portal hoặc Lấy lại.\n\n3. Các buổi cùng tên môn dùng cùng màu. Có 8 màu cho môn học, nhiều hơn 8 môn có thể trùng màu. Ca thi màu đỏ, hạn nộp màu cam, việc cá nhân màu xám.\n\nChọn cùng lịch Lumus trên cả hai máy. Khi tạo sự kiện trên Google, chọn lịch Lumus để sự kiện hiện trong ứng dụng. Nếu cả hai bên cùng sửa, chọn bản cần giữ trong Cài đặt. Ngắt kết nối giữ nguyên lịch Google.",
        "Mở Cài đặt",
    ),
    (
        "Tuỳ chỉnh thông báo",
        "Vào Cài đặt → Tuỳ chỉnh thông báo. Chọn một chế độ, sau đó mở từng nhóm để chọn mốc nhắc hoặc chủ đề. Ngăn cách từ khoá bằng dấu phẩy. Mở ⋯ cạnh tiêu đề Thông báo để lọc theo nguồn hoặc xem tin đã ghim. Chấm xanh chỉ tin chưa đọc. Bấm từng tin để đọc nội dung. Đưa chuột đến một dòng hoặc bấm Tab để thấy nút ⋯ rồi chọn Ghim hoặc Xoá. Nếu xoá nhầm, chọn Hoàn tác. Bản đã ghim vẫn còn cho đến khi bạn bỏ ghim.",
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
const KEYS: [(&str, &[&str]); 17] = [
    ("Hôm nay", &[CMD, "1"]),
    ("Deadline", &[CMD, "2"]),
    ("Lịch", &[CMD, "3"]),
    ("Môn học", &[CMD, "4"]),
    ("Tin trường", &[CMD, "5"]),
    ("Cài đặt", &[CMD, ","]),
    ("Tìm kiếm nhanh", &["/"]),
    ("Mở ô tìm kiếm", &[CMD, "K"]),
    ("Mở ô tìm kiếm (khác)", &[CMD, "F"]),
    ("Phóng to giao diện", &[CMD, "+"]),
    ("Thu nhỏ giao diện", &[CMD, "-"]),
    ("Cỡ chữ mặc định (100%)", &[CMD, "0"]),
    ("Chuyển sang mục tiếp theo", &["Tab"]),
    ("Quay về mục trước", &["Shift", "Tab"]),
    ("Chọn mục đang có viền", &["Enter"]),
    ("Quay lại hoặc đóng hộp thoại", &["Esc"]),
    ("Đổi trang hoặc chuyển tuần", &["←", "→"]),
];
fn keys(p: Colors, short: bool) -> El<'static> {
    let group = |items: &[(&'static str, &'static [&'static str])]| {
        let mut list = Column::new().width(Fill);
        for (i, &(name, caps)) in items.iter().enumerate() {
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
                    .padding([if short { 5 } else { 10 }, 0]),
            );
        }
        list
    };
    if short {
        let (left, right) = KEYS.split_at(KEYS.len().div_ceil(2));
        row![group(left), group(right)].spacing(28).into()
    } else {
        group(&KEYS).into()
    }
}
// Measure after layout so wrapped text and the one-column settings page scroll correctly.
#[derive(Default)]
struct RevealTarget {
    step: u8,
    current: f32,
    limit: f32,
    viewport: Option<iced::Rectangle>,
    target: Option<iced::Rectangle>,
}
impl RevealTarget {
    fn offset(&self) -> Option<f32> {
        let (page, target) = (self.viewport?, self.target?);
        let margin = ((page.height - target.height) / 2.).max(8.);
        Some((target.y - page.y - margin).max(0.))
    }
}
impl Operation<Msg> for RevealTarget {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation<Msg>)) {
        visit(self);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: iced::Rectangle,
        content: iced::Rectangle,
        translation: iced::Vector,
        _: &mut dyn Scrollable,
    ) {
        if id == Some(&Id::new("book")) {
            self.viewport = Some(bounds);
            self.current = translation.y;
            self.limit = (content.height - bounds.height).max(0.);
        }
    }
    fn container(&mut self, id: Option<&Id>, bounds: iced::Rectangle) {
        if id == Some(&Id::new("setup")) {
            self.target = Some(bounds);
        }
    }
    fn finish(&self) -> Outcome<Msg> {
        let Some(y) = self.offset() else {
            return Outcome::None;
        };
        Outcome::Some(Msg::Guide(ScrollTo(
            self.step,
            self.current,
            y.min(self.limit),
        )))
    }
}

impl Guide {
    pub(super) fn scrolling(&self) -> bool {
        self.scroll.is_some()
    }

    pub(super) fn logo_animating(&self, at: Instant) -> bool {
        self.slide == Some(0) && self.logo.as_ref().is_some_and(|l| l.animating(at))
    }

    pub(super) fn logo_tick(&mut self, at: Instant, dark: bool) {
        if let Some(logo) = self.logo.as_mut() {
            logo.tick(at, dark);
        }
    }

    pub(super) fn replay_logo(&mut self, at: Instant, dark: bool) {
        self.logo = Some(splash::IntroLogo::new(at, dark));
    }

    pub(super) fn scroll_frame(&mut self, at: Instant) -> Task<Msg> {
        let Some((from, to, animation)) = &self.scroll else {
            return Task::none();
        };
        let y = animation.interpolate(*from, *to, at);
        if !animation.is_animating(at) {
            self.scroll = None;
        }
        widget::operation::scroll_to(
            "book",
            widget::operation::AbsoluteOffset {
                x: None,
                y: Some(y),
            },
        )
    }
}

impl App {
    pub(super) fn step_progress(&self) -> f32 {
        self.guide
            .transition
            .as_ref()
            .map_or(1., |a| a.interpolate(0., 1., self.frame))
    }

    pub(super) fn setup_page(&mut self) {
        if !self.ready() && !self.preview {
            self.guide.step = 1;
        }
        let has_gcal = self.preview || gcal::available();
        if self.guide.step == 4 && !has_gcal {
            self.guide.step = 5;
        }
        self.page = match self.guide.step {
            1..=4 => Page::Settings,
            6 => Page::Inbox,
            _ => Page::Agenda,
        };
        self.alerts.editing = self.guide.step == 6;
        if self.guide.step == 5 {
            self.section = TODAY;
        }
        self.sync_modal = match self.guide.step {
            2 => Some(sync_ui::Modal::Source(sync_ui::Source::Courses)),
            3 => Some(sync_ui::Modal::Source(sync_ui::Source::Portal)),
            4 => Some(sync_ui::Modal::Source(sync_ui::Source::GoogleCalendar)),
            _ => None,
        };
        if self.sync_modal.is_some() {
            self.popup = switch(true);
        }
    }

    fn set_step(&mut self, mut step: u8) -> Task<Msg> {
        let has_gcal = self.preview || gcal::available();
        if step == 4 && self.guide.step == 5 && !has_gcal {
            step = 3;
        }
        if self.guide.step == 4 && self.google_waiting.is_some() {
            let _ = self.google_action(gcal::Action::Cancel);
        }
        let previous = self.guide.step;
        let page = self.page;
        self.guide.close();
        self.guide.tip = None;
        self.picker = None;
        self.guide.step = if step > 6 { 0 } else { step };
        if self.guide.step == 0 {
            self.page = Page::Agenda;
            self.alerts.editing = false;
            self.sync_modal = None;
        } else {
            self.setup_page();
        }
        let seen = if self.guide.step == 0 {
            "1".to_owned()
        } else {
            format!("step-{}", self.guide.step)
        };
        self.save_setting(platform::config_dir().join("welcome-seen"), &seen);
        self.enter_page();
        self.guide.transition = Some(appear(self.frame, 330, Easing::EaseInOutCubic));
        if page == self.page && self.page == Page::Settings && previous != 0 {
            self.guide.previous = previous;
            Task::none()
        } else {
            Task::batch([top(), self.ensure_subjects()])
        }
    }

    // Keep the real widget in its page, including its normal messages and hit area.
    pub(super) fn guided<'a>(&self, p: Colors, step: u8, content: impl Into<El<'a>>) -> El<'a> {
        let content = content.into();
        if self.guide.step == 0 {
            return content;
        }
        let t = self.step_progress();
        if self.guide.step != step {
            let leaving = step != 0 && self.guide.previous == step;
            let opacity = if leaving { t } else { 1. };
            let veil = container(space()).width(Fill).height(Fill).style(move |_| {
                panel(p.paper.scale_alpha(0.55 * opacity), 12).border(
                    border::rounded(12)
                        .width(2)
                        .color(p.blue.scale_alpha(1. - opacity)),
                )
            });
            return stack![content, opaque(veil)].into();
        }
        let target = container(content).padding(4).width(Fill).style(move |_| {
            panel(p.tint.scale_alpha(t), 14)
                .border(border::rounded(14).color(p.blue.scale_alpha(t)).width(2))
        });
        let group = container(column![target, self.setup_hint(p)].spacing(6)).id("setup");
        widget::sensor(group)
            .key((step, self.height as u32))
            .anticipate(f32::MAX)
            .on_show(|_| Msg::Guide(RevealStep))
            .on_resize(|_| Msg::Guide(RevealStep))
            .into()
    }

    pub(super) fn setup_hint(&self, p: Colors) -> El<'static> {
        let step = self.guide.step;
        let p = p.fade(self.step_progress());
        let has_gcal = self.preview || gcal::available();
        let count = if has_gcal { 6 } else { 5 };
        let number = if step > 4 { step + count - 6 } else { step };
        let ctda = !self.preview && self.studies.is_fit_ctda();
        let waiting = SITES.into_iter().any(|s| self.waiting(s));
        let hint = match step {
            1 if self.studies.faculty.is_none() => "Bấm Khoa để chọn khoa bạn đang học.",
            1 if !self.ready() => "Chọn chương trình học. Bạn có thể chọn ngành sau.",
            1 if self.studies.major.is_none() => {
                "Chọn ngành để tự tải chương trình đào tạo khi xác định được khoá."
            }
            1 => "Đã chọn thông tin học tập. Bấm Tiếp theo để sang kết nối Courses.",
            2 if self.busy => {
                "Đang chờ Courses. Nếu trình duyệt mở, hãy đăng nhập và cho phép mở lại Lumus."
            }
            2 if waiting => "Bấm Kết nối ở trang bạn học, rồi đăng nhập trong trình duyệt.",
            2 if self.error.is_some() => "Chưa tải được bài tập. Bạn có thể thử lại sau.",
            2 => "Các trang Courses đang bật đã được kiểm tra.",
            3 if ctda => "Đăng nhập Portal CTĐA và chọn học kỳ để lấy lịch học.",
            3 if self.portal.terms.is_empty() => {
                "Bấm Lấy từ Portal rồi đăng nhập để lấy thời khoá biểu."
            }
            3 => "Kiểm tra học kỳ. Khi sang học kỳ mới, bấm Lấy lại.",
            4 if self.google_busy => {
                "Hoàn tất đăng nhập trong trình duyệt hoặc bấm Huỷ để thử lại."
            }
            4 if self.google.is_some() => {
                "Đã kết nối. Mở Google Calendar và bật hiển thị lịch Lumus (lịch cũ có thể mang tên CourseFlow)."
            }
            4 => "Chọn ít nhất một mục rồi bấm Kết nối để dùng Google Calendar.",
            5 => match self.section {
                TODAY => "Hôm nay tổng hợp việc sắp tới. Bấm các mục ở thanh trên cùng để xem thử.",
                SUBJECTS => {
                    "Chọn môn để xem giảng viên và tải tài liệu. Dùng mũi tên để đổi năm học."
                }
                ASSIGNMENTS => "Deadline cho biết bài nào sắp đến hạn và trạng thái nộp.",
                EXAMS => "Chọn môn để xem ca thi. Kế hoạch năm học nằm cuối trang.",
                _ => "Tin trường cho phép lọc tin theo chủ đề và tạo lời nhắc.",
            },
            _ => "Bật nhận thông báo và chọn chế độ nhắc phù hợp. Thay đổi được lưu tự động.",
        };
        let next = match step {
            2 if waiting || self.busy || self.error.is_some() => "Để sau",
            3 if !ctda && self.portal.terms.is_empty() => "Để sau",
            4 if self.google.is_none() => "Để sau",
            6 => "Hoàn tất",
            _ => "Tiếp theo",
        };
        let actions = row![
            (step > 1).then(|| p.text_action(label("Quay lại", 14, p.ink), Msg::Guide(Back))),
            p.text_action(label("Bỏ qua hướng dẫn", 14, p.muted), Msg::Guide(Skip)),
            gap(),
            (step != 1 || self.ready()).then(|| p.btn(
                label(next, 14, p.blue).font(BOLD),
                Msg::Guide(Forward),
                p.tint
            ))
        ]
        .spacing(8)
        .align_y(Center);
        column![
            row![
                label(format!("Bước {number}/{count}"), 14, p.blue).font(BOLD),
                label(hint, 14, p.ink).width(Fill)
            ]
            .spacing(10),
            actions
        ]
        .spacing(6)
        .padding([4, if step == 5 { 0 } else { 6 }])
        .into()
    }

    pub(super) fn guide_action(&mut self, action: Action) -> Task<Msg> {
        match action {
            RevealStep => {
                return iced::advanced::widget::operate(RevealTarget {
                    step: self.guide.step,
                    ..Default::default()
                });
            }
            ScrollTo(step, from, to) => {
                if step == self.guide.step && step != 0 && self.picker.is_none() {
                    self.guide.scroll = None;
                    if (from - to).abs() >= 1. {
                        let now = Instant::now();
                        self.guide.scroll =
                            Some((from, to, appear(now, 330, Easing::EaseInOutCubic)));
                        return self.guide.scroll_frame(now);
                    }
                }
                return Task::none();
            }
            Start => return self.set_step(1),
            Skip => return self.set_step(0),
            Forward => return self.set_step(self.guide.step + 1),
            Back => return self.set_step(self.guide.step.saturating_sub(1)),
            Help => self.guide.help = true,
            Privacy => {
                self.guide.privacy = true;
            }
            Replay => {
                self.guide.slide = Some(0);
                self.guide.replay_logo(Instant::now(), self.dark);
            }
            Next | Prev | Close => {
                if let Some(i) = self.guide.slide {
                    match action {
                        Prev if i == 0 => return Task::none(),
                        Prev => self.guide.slide = Some(i - 1),
                        Next if i + 1 < SLIDES.len() => self.guide.slide = Some(i + 1),
                        Next if !self.guide.help && !self.preview => return self.set_step(1),
                        _ => {
                            self.guide.slide = None;
                            self.save_setting(platform::config_dir().join("welcome-seen"), "1");
                        }
                    }
                } else if matches!(action, Close) {
                    if self.width < SPLIT && self.guide.expanded.take().is_some() {
                        self.animate(Change::Article);
                        return widget::operation::scroll_to(
                            "guide-list",
                            widget::operation::AbsoluteOffset {
                                x: None,
                                y: Some(self.guide.list_y),
                            },
                        );
                    }
                    self.guide.close()
                } else {
                    return Task::none();
                }
            }
            ListScroll(y) => {
                self.guide.list_y = y;
                return Task::none();
            }
            Topic(i) => {
                self.guide.expanded = Some(i);
                self.animate(Change::Article);
                return widget::operation::snap_to(
                    "guide-article",
                    widget::operation::RelativeOffset::START,
                );
            }
            Go(i) => {
                self.guide.close();
                if i == 6 {
                    return self.update(Msg::Accounts(accounts::Action::Open));
                }
                if i == 9 {
                    return self.update(Msg::Alerts(notification_settings::Action::Tab(true)));
                }
                if (2..=5).contains(&i) && (self.ready() || self.preview) {
                    let section = HELP_TABS[i - 2];
                    if section == SUBJECTS && self.subjects.selected() {
                        let _ = self.subject_action(subjects::Action::Back);
                    }
                    return self.update(Msg::Section(section));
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
        if self.preview || !matches!(section, EXAMS | NEWS | SUBJECTS) {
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
        let hint = if self.section == SUBJECTS {
            "Đổi năm học bằng mũi tên, chọn học kỳ rồi mở môn để tải tài liệu."
        } else if self.section == EXAMS {
            "Bấm vào buổi học để xem chi tiết. Mở Xem tất cả ca thi để chọn lớp, nhập giờ thi riêng hoặc ẩn kỳ thi."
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
        if let Some(i) = self.guide.slide {
            let mut content = self.walkthrough(p, i, t);
            if let Some(error) = self.guide.error {
                content = content.push(label(error, 14, p.danger));
            }
            let view = container(content).padding([20, 28]).center_x(Fill);
            return Some(
                container(vertical_scroll(p, view).id("guide"))
                    .center(Fill)
                    .style(move |_| panel(p.paper, 0))
                    .into(),
            );
        }

        let privacy = self.guide.privacy;
        let split = self.width >= SPLIT;
        let short = self.height < 570.;
        let compact_list = self.height < 820.;
        let (entries, icons, groups): (_, &[&str], &[_]) = if privacy {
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
                    "book",
                    "db",
                    "file",
                    "today",
                    "bell",
                    "command",
                    "help",
                ],
                &[
                    ("Bắt đầu", 0..2),
                    ("Học tập", 2..5),
                    ("Môn học và tài liệu", 5..8),
                    ("Lịch và thông báo", 8..10),
                    ("Trợ giúp", 10..HELP.len()),
                ],
            )
        };
        let active = self
            .guide
            .expanded
            .filter(|i| *i < entries.len())
            .or(split.then_some(0));
        let title = if privacy {
            "Quyền riêng tư và dữ liệu"
        } else {
            "Hướng dẫn sử dụng"
        };
        let mut header = row![
            p.tip(p.square("left", Msg::Guide(Close)), "Đóng (Esc)"),
            label(title, if split { 26 } else { 22 }, p.ink)
                .font(BOLD)
                .width(Fill),
        ]
        .align_y(Center)
        .spacing(8);
        let mut topics = Column::new()
            .spacing(if compact_list { 10 } else { 15 })
            .width(Fill);
        if !privacy && (split || active.is_none()) {
            let actions = row![
                p.text_action(label("Xem lại giới thiệu", 14, p.blue), Msg::Guide(Replay)),
                (!self.preview).then(|| p.btn(
                    label("Hướng dẫn từng bước", 14, p.blue).font(BOLD),
                    Msg::Guide(Start),
                    p.tint
                ))
            ]
            .spacing(6)
            .align_y(Center);
            if split {
                header = header.push(actions);
            } else {
                topics = topics.push(actions);
            }
        }
        let progress = self
            .transition(Change::Article)
            .min(glide(short_progress(t)));
        let c = p.fade(0.35 + 0.65 * progress);
        let mut panes = row![].spacing(24).height(Fill);
        if split || active.is_none() {
            let nav = if split { p } else { c };
            for (heading, range) in groups.iter().cloned() {
                let mut list =
                    column![container(label(heading, 13, nav.muted).font(BOLD)).padding([3, 10])]
                        .spacing(2);
                for i in range {
                    let selected = active == Some(i);
                    let ink = if selected { nav.blue } else { nav.ink };
                    let accent = if selected { nav.blue } else { nav.muted };
                    let row = row![
                        icon(icons[i], 16, accent),
                        label(entries[i].0, 15, ink).width(Fill).font(if selected {
                            BOLD
                        } else {
                            FONT
                        }),
                        (!split).then(|| icon("right", 14, nav.muted))
                    ]
                    .spacing(10)
                    .align_y(Center);
                    list = list.push(
                        nav.btn(
                            row,
                            Msg::Guide(Topic(i)),
                            if selected { nav.tint } else { CLEAR },
                        )
                        .padding([
                            if short {
                                7
                            } else if compact_list {
                                6
                            } else {
                                9
                            },
                            10,
                        ])
                        .width(Fill),
                    );
                }
                topics = topics.push(list);
            }
            let list = vertical_scroll(p, container(topics).padding(padding::right(14).bottom(14)))
                .id("guide-list")
                .height(Fill)
                .on_scroll(|v| Msg::Guide(ListScroll(v.absolute_offset().y)));
            panes = panes.push(if split {
                list.width(320)
            } else {
                list.width(Fill)
            });
        }
        if split {
            panes = panes.push(
                container(space())
                    .width(1)
                    .height(Fill)
                    .style(move |_| panel(p.line, 0)),
            );
        }
        if let Some(i) = active {
            let (name, copy, action) = entries[i];
            let mut article = column![label(name, if short { 20 } else { 22 }, c.ink).font(BOLD)]
                .spacing(16)
                .width(Fill);
            if copy.is_empty() {
                article = article.push(keys(c, short));
            } else {
                for paragraph in copy.split("\n\n") {
                    article = article.push(label(paragraph, 16, c.ink).width(Fill));
                }
            }
            if !action.is_empty() {
                let action = if (2..=5).contains(&i) && !self.ready() && !self.preview {
                    "Thiết lập thông tin học tập"
                } else {
                    action
                };
                article = article.push(c.btn(
                    label(action, 14, c.blue).font(BOLD),
                    Msg::Guide(if i == 0 { Demo } else { Go(i) }),
                    c.tint,
                ));
            }
            let shift = (10. * (1. - progress)).round();
            let body = container(article)
                .padding(padding::left(shift).right(24. - shift).top(4).bottom(20))
                .width(Fill);
            panes = panes.push(
                vertical_scroll(p, body)
                    .id("guide-article")
                    .height(Fill)
                    .width(Fill),
            );
        }
        let content = column![header, line(p.line), panes]
            .spacing(if short { 10 } else { 18 })
            .height(Fill)
            .max_width(1060);
        Some(
            container(content)
                .padding([if short { 12 } else { 20 }, if split { 28 } else { 16 }])
                .center_x(Fill)
                .height(Fill)
                .style(move |_| panel(p.paper, 0))
                .into(),
        )
    }
    fn walkthrough(&self, p: Colors, i: usize, t: f32) -> Column<'static, Msg> {
        let (title, copy) = SLIDES[i];
        let short = self.height < 540.;
        let skip = p.text_action(
            label(
                if self.guide.help {
                    "Đóng"
                } else {
                    "Bỏ qua"
                },
                14,
                p.muted,
            ),
            Msg::Guide(Close),
        );
        let head = if i == 0 {
            row![gap(), skip].align_y(Center).spacing(8)
        } else {
            row![
                svg(LOGO.clone()).width(26).height(26),
                label("Lumus", 16, p.ink).font(BOLD),
                gap(),
                skip
            ]
            .align_y(Center)
            .spacing(8)
        };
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
            _ => column![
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
        }
        .spacing(4)
        .width(Fill);
        let preview = container(demo)
            .padding(if short { 14 } else { 20 })
            .width(Fill)
            .style(move |_| p.surface(14));
        let intro = if i == 0 {
            let (handle, st) = match &self.guide.logo {
                Some(logo) => (logo.handle(self.dark), logo.stage(self.frame)),
                None => (splash::settled_logo(self.dark, true), splash::stage(1.)),
            };
            let hero = row![
                image(handle)
                    .width(if short { 88 } else { 104 })
                    .height(if short { 88 } else { 104 })
                    .filter_method(image::FilterMethod::Linear),
            ]
            .align_y(Center);
            let word =
                container(label("Lumus", 14, p.blue.scale_alpha(st.wordmark_alpha)).font(BOLD))
                    .padding(padding::top(st.wordmark_shift * 6.));
            column![
                column![hero, word].spacing(2),
                label(title, if short { 22 } else { 28 }, c.ink).font(BOLD),
                label(copy, 16, c.muted)
            ]
            .width(Fill)
            .spacing(12)
        } else {
            column![
                label(title, if short { 22 } else { 28 }, c.ink).font(BOLD),
                label(copy, 16, c.muted)
            ]
            .width(Fill)
            .spacing(12)
        };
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
        let next = submission_ui::primary(
            p,
            if i + 1 < SLIDES.len() {
                "Tiếp theo"
            } else if self.guide.help {
                "Hoàn tất"
            } else {
                "Bắt đầu thiết lập"
            },
            Msg::Guide(Next),
        );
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
    fn guide_centres_offscreen_controls_without_scrolling_past_the_top() {
        let mut reveal = RevealTarget::default();
        assert_eq!(reveal.offset(), None);
        reveal.viewport = Some(iced::Rectangle {
            y: 76.,
            height: 400.,
            ..Default::default()
        });
        for (y, height, expected) in [(96., 100., 0.), (676., 100., 450.), (676., 500., 592.)] {
            reveal.target = Some(iced::Rectangle {
                y,
                height,
                ..Default::default()
            });
            assert_eq!(reveal.offset(), Some(expected));
        }
    }

    #[test]
    fn step_scroll_animates_and_stale_measurements_are_ignored() {
        let (mut app, _) = App::new(true);
        let _ = app.guide_action(Start);
        let _ = app.guide_action(Forward);
        assert_eq!(app.guide.previous, 1);
        let _ = app.guide_action(ScrollTo(1, 30., 280.));
        assert!(!app.guide.scrolling());
        let _ = app.guide_action(ScrollTo(2, 30., 280.));
        assert_eq!(app.guide.scrolling(), motion_allowed());
        let now = Instant::now();
        if let Some((from, to, animation)) = &app.guide.scroll {
            let y = animation.interpolate(*from, *to, now + Duration::from_millis(150));
            assert!(y > *from && y < *to);
        }
        let _ = app.update(Msg::Frame(now + Duration::from_secs(1)));
        assert!(!app.guide.scrolling());
        assert_eq!(app.step_progress(), 1.);
    }

    #[test]
    fn setup_can_resume_go_back_skip_and_finish() {
        assert_eq!(Guide::saved_step("1"), 0);
        assert_eq!(Guide::saved_step("step-7"), 0);
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Guide(Start));
        assert_eq!((app.guide.step, app.page), (1, Page::Settings));
        let _ = app.update(Msg::Pick(Picker::Faculty));
        let _ = app.update(Msg::Escape);
        assert_eq!(app.guide.step, 1);
        let _ = app.update(Msg::Guide(Forward));
        let _ = app.update(Msg::Guide(Forward));
        assert_eq!(app.guide.step, 3);
        let _ = app.update(Msg::Guide(Forward));
        let has_gcal = app.preview || gcal::available();
        if has_gcal {
            assert_eq!(app.guide.step, 4);
            let _ = app.update(Msg::Guide(Forward));
        }
        assert_eq!((app.guide.step, app.page), (5, Page::Agenda));
        let _ = app.update(Msg::Guide(Back));
        assert_eq!(app.guide.step, if has_gcal { 4 } else { 3 });
        let _ = app.update(Msg::Guide(Skip));
        assert_eq!(app.guide.step, 0);
        app.guide.step = Guide::saved_step("step-6");
        app.setup_page();
        assert!(app.alerts.editing);
        let _ = app.update(Msg::Guide(Forward));
        assert_eq!((app.guide.step, app.page), (0, Page::Agenda));
        assert!(!app.alerts.editing);
    }

    #[test]
    fn compact_help_keeps_the_list_position_and_back_returns_to_the_list() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::Resize(Size::new(640., 460.)));
        let _ = app.update(Msg::Guide(Help));
        let _ = app.update(Msg::Guide(ListScroll(156.)));
        for i in [1, 10, 11] {
            let _ = app.update(Msg::Guide(Topic(i)));
            assert_eq!(app.guide.expanded, Some(i));
            assert_eq!(app.transition(Change::Article) < 1., motion_allowed());
            let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(300)));
            assert_eq!(app.transition(Change::Article), 1.);
            assert!(app.guide_view(DARK).is_some());
            let _ = app.update(Msg::Resize(Size::new(SPLIT, 460.)));
            assert!(app.guide_view(LIGHT).is_some());
            let _ = app.update(Msg::Resize(Size::new(SPLIT - 1., 460.)));
            assert_eq!(app.guide.expanded, Some(i));
            let _ = app.update(Msg::Escape);
            assert!(app.guide.help && app.guide.expanded.is_none());
            assert_eq!(app.guide.list_y, 156.);
        }
        let _ = app.update(Msg::Escape);
        assert!(!app.guide.visible());
        assert_eq!(app.guide.list_y, 0.);
    }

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
        for (i, section) in [ASSIGNMENTS, EXAMS, NEWS, SUBJECTS].into_iter().enumerate() {
            let _ = app.update(Msg::Settings);
            let _ = app.update(Msg::Guide(Help));
            let _ = app.update(Msg::Guide(Topic(i + 2)));
            let _ = app.update(Msg::Guide(Go(i + 2)));
            assert_eq!((app.page, app.section), (Page::Agenda, section));
            assert!(!app.guide.visible());
        }
        let _ = app.update(Msg::Settings);
        for i in 0..HELP.len() {
            let _ = app.update(Msg::Guide(Help));
            let _ = app.update(Msg::Guide(Topic(i)));
            assert!(app.guide_view(LIGHT).is_some());
            let _ = app.update(Msg::Guide(Close));
        }
        let _ = app.update(Msg::Guide(Help));
        let _ = app.update(Msg::Guide(Go(6)));
        assert!(app.accounts.is_some() && !app.guide.visible());
        let _ = app.update(Msg::Escape);
        for i in [7, 8] {
            let _ = app.update(Msg::Guide(Help));
            let _ = app.update(Msg::Guide(Go(i)));
            assert_eq!(app.page, Page::Settings);
            assert!(!app.guide.visible());
        }
        let _ = app.update(Msg::Guide(Help));
        let _ = app.update(Msg::Guide(Go(9)));
        assert_eq!(app.page, Page::Inbox);
        assert!(app.alerts.editing);
        app.guide.slide = Some(2);
        app.show("");
        assert!(!app.guide.visible() && !app.alerts.editing);
    }
}
