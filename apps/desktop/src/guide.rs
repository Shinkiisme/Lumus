use super::*;
use iced::advanced::widget::{
    Id, Operation,
    operation::{Outcome, Scrollable},
};
use iced::widget::column;
use intelligence_ui::Mode;
use sync_ui::{Modal, Source};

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
    Go(To),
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

struct Article {
    title: &'static str,
    icon: &'static str,
    body: &'static str,
    action: &'static str,
    to: To,
}
/// Where the button under an article leads.
#[derive(Clone, Copy, Debug)]
pub(super) enum To {
    Demo,
    Settings,
    Tab(Section),
    Source(Source),
    Chat(Mode),
    Alerts,
    Accounts,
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
const PRIVACY: [Article; 4] = [
    Article {
        title: "Máy lưu những gì?",
        icon: "db",
        body: "Để bạn xem lại khi mất mạng, Lumus lưu tên môn, danh sách tài liệu và liên kết của môn, nội dung bài tập, hạn nộp, trạng thái nộp, lịch thi và tin trường. Mục Môn học chỉ tải tệp khi bạn bấm Tải về. Đăng xuất vẫn giữ các tệp này trên máy. Bạn có thể xoá bản lưu trong từng môn hoặc trong Tài khoản và dữ liệu. Máy cũng lưu lựa chọn của bạn, tối đa 200 thông báo gần nhất, việc cá nhân, tin đã lưu và các thông báo bạn ghim (tối đa 50, đến khi bạn bỏ ghim). Nếu bạn lấy dữ liệu từ Portal, máy lưu thời khoá biểu và lịch thi của bạn, cùng những thay đổi lịch đọc được từ tin diễn đàn và tin trường. Những chỗ bạn tự sửa trong lịch cũng chỉ nằm trên máy. Nếu bạn kết nối Google Classroom, máy còn lưu lớp, bài tập, dòng đầu của bài đăng, tên tài liệu và liên kết đính kèm; ngắt kết nối sẽ xoá. Khoá học của bạn được suy ra từ mã số sinh viên trong tài khoản Courses và chỉ lưu năm khoá, không lưu mã số.\n\nNếu bật Kết nối AI, trợ lý có thể gửi dữ liệu được cấp quyền cho nhà cung cấp. Kết nối AI không truy cập dữ liệu Google Calendar. Người dùng chung tài khoản máy tính có thể đọc các tệp đã lưu. Hãy khoá màn hình khi rời máy.",
        action: "",
        to: To::Settings,
    },
    Article {
        title: "Thông tin nào được gửi tới trường?",
        icon: "globe",
        body: "Khi đồng bộ, Lumus gửi mã đăng nhập cho trang Courses bạn đã kết nối để lấy bài tập, tài liệu môn học và tin diễn đàn. Nếu bạn kết nối Google Classroom, Lumus đọc từ Google lớp, bài tập, trạng thái nộp và, khi bạn cho phép, tài liệu và bài đăng của lớp. Trên biểu mẫu FIT mở trong trình duyệt, tệp có thể được tải lên ngay khi bạn chọn. Ứng dụng tải lịch thi và tin công khai từ trang của trường (HCMUS, CTSV, Khảo thí, các khoa và ctda.hcmus.edu.vn; đọc lại bài sau 6 giờ và trích chữ từ PDF công khai đủ điều kiện khi có pdftotext). Khi đồng bộ, ứng dụng tải PDF kế hoạch năm học, chương trình đào tạo và (với Chương trình Đề án khoa CNTT) thời khoá biểu PDF từ trang trường hoặc Google Drive để bạn mở ngoại tuyến. Lumus tải danh mục ngành, mốc học kỳ và liên kết tài liệu công khai từ GitHub mỗi ngày. Máy tự đối chiếu với hồ sơ của bạn, không gửi ngành, khóa hay tài khoản lên GitHub. Lần đầu dùng micro, nếu bạn đồng ý, Lumus tải bộ nghe tiếng Việt từ Hugging Face. Giọng nói và câu bạn nhờ Lumus được xử lý trên máy, không lưu bản ghi âm và không gửi đi. Khi bạn bấm Lấy từ Portal, bạn đăng nhập trang Portal HCMUS chính thức trong cửa sổ riêng; trang đó đọc thời khoá biểu và lịch thi rồi chuyển về máy, Lumus không thấy mật khẩu (Portal CTĐA khoa CNTT chỉ lấy lịch học). Khi bạn bấm Nhắc tôi ở Tin trường, ứng dụng có thể tải PDF công khai từ HCMUS, web khoa, ctda.hcmus.edu.vn và Google Drive. Riêng với tệp đính kèm tin trường, Lumus nhận dạng chữ trên máy, lưu chữ và nguồn tối đa 10 MB rồi bỏ PDF và ảnh trang. Việc lọc tin theo từ khoá, theo khoá học và việc tìm nghỉ học, học bù, đổi phòng hay lịch vấn đáp trong tin đều diễn ra trên máy. Khi bạn xác nhận lưu nháp hoặc nộp bài, ứng dụng gửi nội dung và tệp đã duyệt tới Courses. Nếu bạn kết nối Google Calendar, chỉ các nhóm bạn đang bật (Lịch học, Lịch thi, Hạn nộp, Việc riêng) mới được đồng bộ hai chiều trên lịch Lumus trong tài khoản Google của bạn; Lumus chỉ đọc và ghi sự kiện trên lịch Lumus đã liên kết.\n\nTác vụ nhắc việc có thể tiếp tục kiểm tra khi bạn đóng cửa sổ.\n\nMỗi ngày một lần, Lumus hỏi GitHub xem có bản mới không. Yêu cầu này không gửi thông tin cá nhân và có thể tắt trong Cài đặt → Cập nhật → Tự kiểm tra bản mới. Chấm xanh trên biểu tượng Cài đặt báo có bản mới. Trong Cài đặt → Cập nhật, bấm Kiểm tra ngay để xem kết quả tại chỗ, kể cả khi đã tắt kiểm tra tự động. Trên macOS, Windows x64 và Linux x86_64 cài từ gói tar.gz, bấm Cập nhật để Lumus tải bản mới, kiểm tra mã SHA-256, cài đặt rồi tự mở lại. Trên Mac, hãy đặt Lumus.app trong /Applications hoặc ~/Applications và bảo đảm bạn có quyền ghi vào thư mục đó. Nếu chỉ thấy Mở trang tải, hãy tải bản mới rồi cài đè. Không bấm Gỡ Lumus khi cập nhật.\n\nChỉ khi bạn bấm Gửi trong Góp ý và báo lỗi, nội dung bạn nhập, cách liên hệ (nếu có), phiên bản ứng dụng và hệ điều hành mới được gửi tới nhà phát triển qua Google Forms.\n\nKhi thấy kết quả sai, chọn “Chưa đúng” hoặc “Lumus bỏ sót điều gì?” rồi chọn lý do. Chỉ khi bạn bấm Gửi, Lumus mới gửi báo cáo qua Google Forms cho nhà phát triển. Báo cáo gồm lý do, mục xảy ra lỗi, cách Lumus tạo kết quả, phiên bản ứng dụng, hệ điều hành và đường dẫn bài gốc nếu là tin công khai của trường hoặc khoa. Ghi chú chỉ gửi khi bạn điền. Nội dung kết quả chỉ gửi khi bạn chọn “Gửi kèm nội dung này”. Bạn có thể xem lại trước khi gửi.",
        action: "",
        to: To::Settings,
    },
    Article {
        title: "Lumus có giữ mật khẩu của tôi không?",
        icon: "shield",
        body: "Bạn đăng nhập trên trang của trường, trong trình duyệt. Lumus lưu mã truy cập do Courses cấp trong kho bảo mật của hệ điều hành để bạn không phải đăng nhập mỗi lần. Trên Linux không có kho mật khẩu thì mã nằm trong một tệp riêng ở thư mục cấu hình của Lumus, chỉ tài khoản của bạn đọc được. Riêng khi nộp bài FIT hoặc bài cần cam kết trực tiếp, cửa sổ WebView `lumus-portal` giữ hồ sơ riêng `courses-webview/<site>` (tách khỏi `portal-webview`; trên macOS chạy ẩn danh không lưu đĩa), xuất các cookie khớp máy chủ Courses để Lumus tự xác minh tài khoản rồi lưu phiên đã mã hoá vào kho bảo mật của máy. Nếu kho không dùng được hoặc phiên quá lớn, bản sao chỉ nằm trong RAM. Lumus tự dùng lại phiên còn hiệu lực sau khi mở lại ứng dụng và thử gia hạn khi đồng bộ, tối đa một lần mỗi 25 phút cho mỗi trang đang bật. Kết nối lại, đăng xuất hoặc xoá dữ liệu sẽ xoá phiên.\n\nChỉ cho phép mở Lumus khi bạn vừa bấm Kết nối hoặc Đăng nhập lại. Đừng chia sẻ đường dẫn trả về sau khi đăng nhập.",
        action: "",
        to: To::Settings,
    },
    Article {
        title: "Làm sao xoá dữ liệu trên máy?",
        icon: "trash",
        body: "Tắt đồng bộ vẫn giữ mã đăng nhập. Vào Cài đặt → Tài khoản và dữ liệu để đăng xuất từng trang, đăng xuất tất cả hoặc xoá cả dữ liệu học tập trên máy. Muốn gỡ ứng dụng và dừng nhắc việc, chọn Gỡ Lumus… rồi xác nhận.\n\nBài đã nộp và tài khoản trên Courses vẫn còn. Nếu dùng máy chung, hãy đăng xuất khỏi trang trường trong trình duyệt.",
        action: "",
        to: To::Settings,
    },
];
const SPLIT: f32 = 900.;
const HELP: [Article; 20] = [
    Article {
        title: "Chọn khoa",
        icon: "cap",
        body: "1. Chọn khoa khi mở Lumus lần đầu. Không thấy khoa của mình thì bấm Khoa khác.\n\n2. Chọn thêm ngành hoặc chương trình nếu Lumus hỏi.\n\n3. Bấm Đăng nhập Courses. Chưa muốn đăng nhập thì bấm Để sau.\n\nBạn có thể đổi khoa trong Cài đặt → Khoa.",
        action: "Thử dữ liệu mẫu",
        to: To::Demo,
    },
    Article {
        title: "Kết nối Courses",
        icon: "refresh",
        body: "1. Mở Cài đặt → Đồng bộ → Courses HCMUS và bấm Kết nối ở trang bạn học.\n\n2. Đăng nhập trong trình duyệt rồi cho phép mở lại Lumus.\n\n3. Quay lại Lumus. Bài tập và môn học sẽ tự hiện.\n\nKhi hết phiên, bấm Đăng nhập lại. Tắt một trang nếu bạn không muốn thấy bài và lời nhắc từ trang đó.",
        action: "Mở Courses",
        to: To::Source(Source::Courses),
    },
    Article {
        title: "Lấy lịch học từ Portal",
        icon: "user",
        body: "1. Mở Cài đặt → Đồng bộ → Thêm nguồn → Portal HCMUS.\n\n2. Bấm Lấy từ Portal, đăng nhập và tự giải CAPTCHA.\n\n3. Mở Lịch để kiểm tra giờ và phòng.\n\nSang học kỳ mới, mở lại Portal và bấm Lấy lại. Chương trình Đề án khoa CNTT dùng Portal CTĐA: chọn học kỳ rồi bấm Lấy lịch.",
        action: "Mở Portal",
        to: To::Source(Source::Portal),
    },
    Article {
        title: "Hôm nay",
        icon: "clock",
        body: "Khối lớn là buổi học tới, có giờ và phòng. Bên dưới là bài cần nộp hôm nay. Bấm vào để xem chi tiết.\n\nBấm vòng tròn cạnh một bài để đánh dấu đã xong và ngừng nhắc. Dấu này chỉ nằm trên máy, không nộp bài lên Courses. Mở Đã xong để hoàn tác.\n\nĐóm đứng trên vạch giờ. Kéo vạch xuống rồi thả để làm mới. Đổi nền sáng hoặc tối bằng nút mặt trăng cạnh nút Cài đặt, hoặc giữ Đóm rồi thả. Bạn có thể tắt Đóm trong Cài đặt → Chung.",
        action: "Mở Hôm nay",
        to: To::Tab(TODAY),
    },
    Article {
        title: "Deadline và nộp bài",
        icon: "hourglass",
        body: "1. Mở Deadline và chọn bài cần nộp.\n\n2. Bấm Nộp bài rồi thêm tệp hoặc nội dung.\n\n3. Xem lại, tích các mục xác nhận rồi gửi.\n\nVới bài nhóm, Lumus nhớ nhóm của từng môn để lần sau bạn chọn lại nhanh. Biểu mẫu nào Lumus chưa hỗ trợ thì mở trên trình duyệt để nộp.\n\nHạn 00:00 là cuối ngày hôm trước. Nếu không chắc trường đã nhận bài, kiểm tra trên Courses trước khi gửi lại.\n\nBấm Thêm việc để ghi việc riêng. Lumus nhắc việc này giống như deadline.",
        action: "Mở Deadline",
        to: To::Tab(ASSIGNMENTS),
    },
    Article {
        title: "Lịch và lịch thi",
        icon: "exam",
        body: "Chọn Tuần để xem theo giờ hoặc Tháng để xem nhiều tuần. Bấm một buổi để xem chi tiết. Buổi đã báo nghỉ được ẩn, bấm Hiện buổi nghỉ ở chế độ Tuần để xem lại.\n\nBấm Xem tất cả ca thi dưới lịch để xem lịch thi. Nếu Lumus chưa biết lớp của bạn, chọn môn rồi chọn lớp.\n\nMôn thi riêng thì chọn Thi riêng rồi nhập giờ và ngày. Môn không thi thì chọn Không thi. Muốn xem lại môn đã ẩn, mở Đã ẩn.\n\nTrước ngày thi, bấm Xem lịch thi gốc để đối chiếu.",
        action: "Mở Lịch",
        to: To::Tab(EXAMS),
    },
    Article {
        title: "Sửa lịch và hạn",
        icon: "draft",
        body: "1. Bấm vào một buổi học, ca thi hoặc bài, rồi bấm Sửa. Với bài trên Courses, nút là Đặt mốc của bạn.\n\n2. Đổi ngày, giờ, phòng hoặc Nhắc tôi trước, rồi bấm Lưu. Buổi học lặp lại hỏi bạn sửa Chỉ buổi này hay Từ buổi này trở đi.\n\n3. Sửa nhầm thì bấm Hoàn tác. Muốn trở lại như cũ thì bấm Về giờ của trường.\n\nSửa ở đây chỉ đổi trên máy của bạn, trường không biết. Hạn thật vẫn giữ nguyên, Lumus nộp bài theo hạn đó.",
        action: "Mở Lịch",
        to: To::Tab(EXAMS),
    },
    Article {
        title: "Khi lịch học thay đổi",
        icon: "alert",
        body: "Khi thầy cô báo nghỉ, học bù hay đổi phòng trên diễn đàn, Hôm nay sẽ hiện thay đổi đó. Bấm vào để đọc tin gốc. Sai thì bấm Hoàn tác.\n\nThông báo chung của trường gộp vào một thẻ ở Cần bạn xác nhận, ghi rõ các buổi bị ảnh hưởng. Lịch chỉ đổi khi bạn bấm Thêm vào lịch. Nếu chi tiết nằm trong tệp, thẻ có nút Mở thông báo.\n\nHạn tìm thấy trong bài đăng chỉ là gợi ý. Mở thông báo, đọc đoạn trích rồi bấm Thêm hạn nếu đúng.",
        action: "Mở Hôm nay",
        to: To::Tab(TODAY),
    },
    Article {
        title: "Môn học và tài liệu",
        icon: "book",
        body: "1. Mở Môn học rồi chọn môn. Năm học và học kỳ chọn ở đầu trang.\n\n2. Bấm Tải về ở tài liệu bạn cần. Tệp đã tải mở được khi mất mạng.\n\n3. Hết buổi thì bấm Không còn buổi học. Lịch ẩn các buổi còn lại, Lumus vẫn nhắc thi và hạn nộp. Thi và nộp xong, môn tự thành Đã kết thúc. Môn không thi thì bấm Kết thúc hẳn.\n\nKhi có tài liệu hoặc liên kết mới, bạn nhận thông báo Tài liệu mới. Lumus kiểm tra khoảng 30 phút một lần. Lần đầu chỉ ghi nhận những gì đã có.",
        action: "Mở Môn học",
        to: To::Tab(SUBJECTS),
    },
    Article {
        title: "Tin trường",
        icon: "news",
        body: "Dành cho bạn ẩn tin của khoa, chương trình hay khoá khác. Chọn Tất cả để xem hết.\n\nSắp hết hạn giữ tối đa 3 việc cần làm trong 14 ngày. Sự kiện, việc làm và học bổng chỉ vào đây khi bạn lưu tin. Bấm × để ẩn.\n\nBấm tiêu đề để đọc. Trong menu ⋯ của bài có Lưu tin, Nhắc tôi và Ẩn tin.\n\nKhi bạn chọn Nhắc tôi, Lumus tìm hạn trong tin và tệp PDF. So với bài gốc rồi bấm Thêm việc, vì bản quét có thể bị đọc sai.",
        action: "Mở Tin trường",
        to: To::Tab(NEWS),
    },
    Article {
        title: "Hỏi Lumus",
        icon: "assistant",
        body: "1. Bấm biểu tượng Đóm ở góc trên bên phải.\n\n2. Gõ “Mai học gì?” rồi bấm Gửi. Muốn nói thì bấm micro, nói xong bấm lại để gửi.\n\n3. Hỏi tiếp ngay trong khung, ví dụ “Còn tuần trước?”. Bấm Chat mới để bắt đầu lại.\n\nLần đầu dùng micro cần tải bộ nghe 37 MB. Giọng nói được xử lý trên máy.\n\nLumus chỉ tìm trong dữ liệu đã lưu. Nếu lịch vừa đổi, hãy làm mới trước khi hỏi.\n\nThấy sai thì bấm Chưa đúng và chọn lý do. Báo cáo chỉ được gửi khi bạn bấm Gửi.",
        action: "Hỏi Lumus",
        to: To::Chat(Mode::Ask),
    },
    Article {
        title: "Nhờ Lumus làm giúp",
        icon: "assistant",
        body: "1. Bấm Ctrl+K (trên Mac là ⌘K), rồi gõ hoặc nói điều bạn muốn, ví dụ “dời Toán rời rạc sang thứ sáu 1 giờ chiều”.\n\n2. Lumus luôn hỏi trước khi đổi. Xem thẻ rồi bấm Đồng ý, Sửa hoặc Thôi. Câu có nhiều cách hiểu thì chọn cách đúng.\n\n3. Nói thêm để đổi thẻ, ví dụ “à 3 giờ cơ”. Lưu rồi vẫn Hoàn tác được.\n\nCâu ngắn, mỗi câu một việc thì Lumus dễ hiểu đúng hơn. Phần này chạy cả khi mất mạng.\n\nLumus không nhắn giảng viên, không nộp bài và không đăng ký học phần thay bạn.",
        action: "Hỏi Lumus",
        to: To::Chat(Mode::Ask),
    },
    Article {
        title: "Quét thông báo",
        icon: "scan",
        body: "1. Mở Hỏi Lumus rồi bấm Quét.\n\n2. Thả ảnh vào khung hoặc dán văn bản, sau đó bấm Phân tích.\n\n3. Kiểm tra môn, ngày và giờ rồi mới lưu.\n\nẢnh được đọc ngay trên máy.",
        action: "Mở Quét",
        to: To::Chat(Mode::Scan),
    },
    Article {
        title: "Google Classroom",
        icon: "layers",
        body: "1. Mở Cài đặt → Đồng bộ → Thêm nguồn → Google Classroom.\n\n2. Đăng nhập Google và cho phép đọc lớp và bài tập.\n\n3. Cho phép thêm tài liệu và bài đăng nếu bạn muốn xem trong từng môn. Quyền này là tuỳ chọn.\n\nNếu thiếu tài liệu, mở lại Google Classroom và bấm Cấp thêm quyền. Bài Classroom vẫn nộp trên Classroom.",
        action: "Mở Google Classroom",
        to: To::Source(Source::Classroom),
    },
    Article {
        title: "Google Calendar",
        icon: "today",
        body: "1. Mở Cài đặt → Đồng bộ → Thêm nguồn → Google Calendar.\n\n2. Chọn nhóm muốn đồng bộ, như Lịch học hoặc Hạn nộp, rồi bấm Kết nối.\n\n3. Mở Google Calendar và bật lịch Lumus.\n\nLumus chỉ đọc và ghi sự kiện trên lịch Lumus. Khi ngắt kết nối, lịch trên Google vẫn còn.",
        action: "Mở Google Calendar",
        to: To::Source(Source::GoogleCalendar),
    },
    Article {
        title: "Nhắc hạn và thông báo",
        icon: "bell",
        body: "1. Mở Cài đặt → Nhắc nhở và thông báo.\n\n2. Chọn một chế độ. Mở từng nhóm nếu muốn đổi mốc nhắc.\n\n3. Đặt Giờ yên lặng nếu không muốn bị báo ban đêm.\n\nTrong Thông báo, nút ⋯ ở mỗi dòng có Ghim và Xoá. Xoá nhầm thì bấm Hoàn tác.",
        action: "Mở Tuỳ chỉnh",
        to: To::Alerts,
    },
    Article {
        title: "Tệp đã tải",
        icon: "db",
        body: "Mở Cài đặt → Tài khoản và dữ liệu → Tài liệu đã tải để xem dung lượng.\n\nBấm Xoá tất cả cạnh một môn để xoá tệp của môn đó trên máy. Bản trên Courses vẫn còn.\n\nSang kỳ mới, Lumus hỏi bạn có muốn dọn tệp kỳ cũ không. Bạn chọn từng môn và xác nhận trước khi xoá.",
        action: "Mở Tài khoản và dữ liệu",
        to: To::Accounts,
    },
    Article {
        title: "Chương trình đào tạo và PDF",
        icon: "file",
        body: "Bấm Chương trình đào tạo trong Cài đặt để mở PDF đúng ngành và khoá của bạn. Lumus biết khoá sau khi bạn kết nối Courses.\n\nKế hoạch năm học nằm cuối danh sách ca thi trong Lịch.\n\nChương trình Đề án khoa CNTT có thêm Mở TKB (PDF) trong cửa sổ Portal.\n\nTệp đã tải mở được khi mất mạng.",
        action: "Mở Cài đặt",
        to: To::Settings,
    },
    Article {
        title: "Phím tắt",
        icon: "command",
        body: "",
        action: "",
        to: To::Settings,
    },
    Article {
        title: "Câu hỏi thường gặp",
        icon: "help",
        body: "Thiếu bài tập? Kiểm tra trang Courses đang bật, bỏ bộ lọc rồi bấm Làm mới.\n\nKhông thấy lời nhắc? Kiểm tra quyền thông báo của máy, công tắc Nhận thông báo và Giờ yên lặng.\n\nChưa thấy ca thi? Chọn đúng lớp, xem mục Đã ẩn và đối chiếu lịch gốc.\n\nThiếu môn? Kiểm tra học kỳ đang chọn, thử Chưa rõ kỳ rồi bấm Làm mới.\n\nChữ quá nhỏ? Đổi cỡ chữ trong Cài đặt → Chung.",
        action: "Mở Cài đặt",
        to: To::Settings,
    },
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
    ("Mở ô tìm kiếm", &[CMD, "F"]),
    ("Mở hoặc đóng Hỏi Lumus", &[CMD, "K"]),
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
            Go(To::Demo) => {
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
            Go(to) => {
                self.guide.close();
                let ready = self.ready() || self.preview;
                match to {
                    To::Accounts => return self.update(Msg::Accounts(accounts::Action::Open)),
                    To::Alerts => {
                        return self.update(Msg::Alerts(notification_settings::Action::Tab(true)));
                    }
                    To::Source(source)
                        if self
                            .sync_summaries()
                            .iter()
                            .any(|s| s.source == source && s.available) =>
                    {
                        // No screenshot behind the window: the last frame still shows the guide.
                        return self.update(Msg::Frost(Overlay::Sync(Modal::Source(source)), None));
                    }
                    To::Tab(section) if ready => {
                        if section == SUBJECTS && self.subjects.selected() {
                            let _ = self.subject_action(subjects::Action::Back);
                        }
                        return self.update(Msg::Section(section));
                    }
                    To::Chat(mode) if ready => {
                        let task = self.update(Msg::Section(TODAY));
                        return Task::batch([
                            task,
                            self.update(Msg::Insight(intelligence_ui::Action::Mode(mode))),
                        ]);
                    }
                    _ => {}
                }
            }
            Dismiss => {
                self.guide.tip = None;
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
                container(vertical_scroll(p, view).thread(-14.).id("guide"))
                    .center(Fill)
                    .style(move |_| panel(p.paper, 0))
                    .into(),
            );
        }

        let privacy = self.guide.privacy;
        let split = self.width >= SPLIT;
        let short = self.height < 570.;
        let compact_list = self.height < 820.;
        let (entries, groups): (&'static [Article], &[_]) = if privacy {
            (
                &PRIVACY,
                &[
                    ("Dữ liệu học tập", 0..2),
                    ("Đăng nhập và xoá dữ liệu", 2..4),
                ],
            )
        } else {
            (
                &HELP,
                &[
                    ("Bắt đầu", 0..3),
                    ("Mỗi ngày", 3..10),
                    ("Hỏi và quét", 10..13),
                    ("Kết nối và dữ liệu", 13..18),
                    ("Trợ giúp", 18..HELP.len()),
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
        let progress = self.transition(Change::Article).min(glide(t));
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
                        icon(entries[i].icon, 16, accent),
                        label(entries[i].title, 15, ink)
                            .width(Fill)
                            .font(if selected { BOLD } else { FONT }),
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
                // On the line between the two panes.
                .thread(if split { 24. } else { 0. })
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
            let Article {
                title: name,
                body: copy,
                action,
                to,
                ..
            } = entries[i];
            let mut article = column![label(name, if short { 20 } else { 22 }, c.ink).font(BOLD)]
                .spacing(16)
                .width(Fill);
            if copy.is_empty() {
                article = article.push(keys(c, short));
            } else {
                for paragraph in copy.split("\n\n") {
                    let text = |copy| label(copy, 16, c.ink).width(Fill);
                    article = article.push(match paragraph.split_once(". ") {
                        Some((n, step)) if n.parse::<u8>().is_ok() => El::from(
                            row![label(n, 16, c.blue).font(BOLD).width(14), text(step)].spacing(10),
                        ),
                        _ => text(paragraph).into(),
                    });
                }
            }
            if !action.is_empty() {
                let action =
                    if matches!(to, To::Tab(_) | To::Chat(_)) && !self.ready() && !self.preview {
                        "Thiết lập thông tin học tập"
                    } else {
                        action
                    };
                article = article.push(c.btn(
                    label(action, 14, c.blue).font(BOLD),
                    Msg::Guide(Go(to)),
                    c.tint,
                ));
            }
            let shift = (10. * (1. - progress)).round();
            let body = container(article)
                .padding(padding::left(shift).right(24. - shift).top(4).bottom(20))
                .width(Fill);
            panes = panes.push(
                vertical_scroll(p, body)
                    .thread(-4.)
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
            row![logo(26.), label("Lumus", 16, p.ink).font(BOLD), gap(), skip]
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
                Msg::Guide(Go(To::Demo)),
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
        for i in [1, HELP.len() - 2, HELP.len() - 1] {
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
    fn help_stays_short() {
        for a in &HELP {
            let words = a.body.split_whitespace().count();
            assert!(words <= 110, "{}: {words}", a.title);
        }
    }
    #[test]
    fn help_links_and_external_notices_leave_the_guide() {
        let (mut app, _) = App::new(true);
        for (i, article) in HELP.iter().enumerate() {
            if app.page != Page::Settings {
                let _ = app.update(Msg::Settings);
            }
            let _ = app.update(Msg::Guide(Help));
            let _ = app.update(Msg::Guide(Topic(i)));
            assert!(app.guide_view(LIGHT).is_some());
            let _ = app.update(Msg::Guide(Go(article.to)));
            assert!(!app.guide.visible(), "{}", article.title);
            match article.to {
                To::Demo => assert_eq!(app.page, Page::Agenda),
                To::Settings => assert_eq!(app.page, Page::Settings),
                To::Tab(section) => assert_eq!((app.page, app.section), (Page::Agenda, section)),
                To::Source(source) => {
                    // A build without Google keys cannot offer the Google sources.
                    let mut sources = app.sync_summaries().into_iter();
                    let offered = sources.any(|s| s.source == source && s.available);
                    let window = offered.then_some(Modal::Source(source));
                    assert_eq!(app.sync_modal, window);
                    app.sync_modal = None;
                    app.clear_popup();
                }
                To::Chat(mode) => {
                    assert!(app.chat_available());
                    assert_eq!(app.scanning_image(), mode == Mode::Scan);
                    let _ = app.close_insight();
                }
                To::Alerts => {
                    assert_eq!(app.page, Page::Inbox);
                    assert!(app.alerts.editing);
                }
                To::Accounts => {
                    assert!(app.accounts.is_some());
                    let _ = app.update(Msg::Escape);
                }
            }
        }
        let _ = app.update(Msg::Guide(Help));
        app.guide.slide = Some(2);
        app.show("");
        assert!(!app.guide.visible() && !app.alerts.editing);
    }
}
