// How the app works, for questions in Hỏi Lumus: "cách đổi nền tối", "mất mạng có dùng được không".
// Needs no calendar. The same facts as the guide, short.
use crate::command::re;

// Words as people type them, still with their marks. Words that only look alike without their marks
// are told apart first: "đợi" is no "đổi", "nhạc" is no "nhắc".
pub(super) fn clear(text: &str) -> String {
    let text = text.to_lowercase();
    let marked = !text.is_ascii();
    let words = text.split(|c: char| !c.is_alphanumeric() && !"/:".contains(c));
    let words = words.filter(|w| !w.is_empty()).map(|w| match w {
        "đợi" | "đội" | "đời" | "đòi" | "đồi" | "đôi" | "đối" | "nghĩ" | "nghị" | "nhạc"
        | "thì" | "đang" => "_",
        "nghi" | "trung" | "cái" if marked => "_",
        // "Sang thứ ba" is no "sáng thứ ba".
        "sang" if marked => "qua",
        "đụng" | "cấn" | "kẹt" => "trùng",
        "bận" => "vướng",
        "rỗi" | "rỗng" | "trống" => "rảnh",
        "mùng" | "mồng" => "ngày",
        "hqua" => "hôm qua",
        "k" | "ko" | "hong" | "hông" | "hok" | "hem" | "hổng" | "kh" | "khum" => "không",
        "j" => "gì",
        "h" => "giờ",
        "r" | "rùi" => "rồi",
        "dc" | "đc" => "được",
        "t" | "tui" | "tớ" | "em" | "tôi" => "mình",
        _ => w,
    });
    let t = words.collect::<Vec<_>>().join(" ");
    let t = re!(r"\b(?:hôm|bữa|hom) (\d{1,2})\b").replace_all(&t, "ngày $1");
    t.replace("thấy báo", "thấy nhắc")
}
// The same without marks.
pub(super) fn plain(text: &str) -> String {
    let t = crate::agenda::normalize(&clear(text));
    // "Lab4" is "lab 4", and "mấy tiếng" is no "máy tính".
    let t = re!(r"\b([a-z]{3,})(\d)").replace_all(&t, "$1 $2");
    let t = re!(r"\bgk\b").replace_all(&t, "giua ky");
    let t = re!(r"\bck\b").replace_all(&t, "cuoi ky");
    let t = re!(r"\bde nhau\b|\bchong (?:gio|lich|cheo|nhau)\b").replace_all(&t, "trung gio");
    // A reminder by another name.
    let t = re!(r"\bbao (?:thuc|han)\b").replace_all(&t, "nhac");
    let t = re!(r"\b(app|no|lumus) bao vao\b").replace_all(&t, "$1 nhac vao");
    let t = re!(r"\b(khong thay|con) bao (gi|nua)\b").replace_all(&t, "$1 nhac $2");
    re!(r"\bmay (?:tieng|tiet)\b|\bdiem (?:qua|danh (?:viec|bai|deadline|task))\b|\bquy cach\b|\bnhac (?:den|toi|moi nho|lai)\b|\b(?:khoang|quang|gio|dot|di) nghi\b")
        .replace_all(&t, "_")
        .into_owned()
}

const ASKS: &str = r"\b(?:cach|sao|the nao|kieu (?:gi|nao)|o dau|cho nao|muc nao|nut|dau|nhu nao|huong dan|duoc khong|co .*khong|bao nhieu|toi da|may (?:lan|buoc))\b";

// What the sentence says, whether it must also ask how, and the answer. The first that fits wins.
const RULES: &[(&str, bool, &str)] = &[
    (
        r"\bmat khau (?:\w+ ){0,5}(?:portal|cong|truong|app|luu|giu|o dau)\b|\b(?:luu|giu|quen|doi) (?:\w+ ){0,2}mat khau\b",
        false,
        "Lumus không giữ mật khẩu của bạn. Bạn đăng nhập trên trang của trường, máy chỉ lưu mã truy cập do Courses cấp và cất trong kho bảo mật.",
    ),
    (
        r"\bdang xuat\b|\b(?:xoa|mat) (?:het |toan bo |sach )?du lieu\b|\bdu lieu (?:\w+ ){0,4}(?:mat|xoa)\b",
        false,
        "Đăng xuất một trang chỉ xoá mã đăng nhập của trang đó, dữ liệu học tập vẫn còn trên máy. Muốn xoá hết thì vào {data} → Đăng xuất và xoá dữ liệu trên máy.",
    ),
    (
        r"\bdu lieu (?:\w+ ){0,5}(?:o dau|luu|cat|an toan|rieng tu|ai)\b|\b(?:ai|nguoi khac) (?:\w+ ){0,4}(?:coi|xem|doc|thay) (?:\w+ ){0,3}du lieu\b",
        false,
        "Dữ liệu học tập nằm trên máy của bạn. Ai mở được máy này thì cũng xem được Lumus. Muốn xoá thì vào {data}.",
    ),
    (
        r"\b(?:doi|qua|sang|chuyen|mua|dung) (?:\w+ ){0,3}(?:may|dien thoai|dt|laptop|may tinh) (?:moi|khac)\b|\bdong bo (?:\w+ ){0,3}(?:qua|sang|len|voi|ve|giua|tren) (?:cai |hai |2 )?(?:may tinh|dien thoai|dt|laptop|may)\b",
        false,
        "Mỗi máy giữ dữ liệu riêng. Bạn cài Lumus trên máy kia rồi đăng nhập lại là có lịch và bài tập của trường. Chỗ bạn tự sửa và việc bạn tự thêm không tự chuyển sang. Nếu chỉ cần xem lịch thì kết nối Google Calendar.",
    ),
    (
        r"\b(?:mat|khong co|khong|het) (?:mang|internet|wifi)\b|\boffline\b|\bngoai tuyen\b",
        false,
        "Mất mạng bạn vẫn xem được lịch, deadline và tệp đã tải, vẫn được nhắc, vẫn hỏi và nhờ mình sửa lịch được. Lumus chỉ cần mạng để làm mới, tải tệp và nộp bài.",
    ),
    (r"\b(?:tat|khoa) man hinh\b", true, "{screen}"),
    (
        r"\b(?:tat|dong) (?:may|nguon|app|ung dung|cua so)\b|\bhet pin\b",
        true,
        "Đóng Lumus rồi vẫn có nhắc. Tắt hẳn máy thì không nhắc được, bạn mở máy lại thì Lumus nhắc tiếp những việc chưa tới hạn.",
    ),
    (
        r"\b(?:hoan tac|undo|lui lai)\b",
        true,
        "Vừa lưu xong thì bấm Hoàn tác, hoặc nhắn “hoàn tác”. Mình chỉ lùi được lần sửa gần nhất. Chỗ sửa từ trước thì mở mục đó, bấm Sửa rồi chọn Về giờ của trường.",
    ),
    (
        r"\b(?:nen|che do|giao dien|mau) (?:\w+ )?(?:sang|toi)\b|\bdark mode\b|\b(?:doi|mau) nen\b",
        false,
        "{dark}",
    ),
    (
        r"\b(?:doi|chinh|tang|giam|phong) (?:\w+ )?chu\b|\bchu (?:\w+ )?(?:nho|to|be) (?:qua|the)\b|\bco chu (?:o dau|cho nao)\b",
        false,
        "Bạn đổi cỡ chữ trong Cài đặt → {size}.",
    ),
    (
        r"\b(?:ban|app|lumus|ung dung) (?:\w+ ){0,3}(?:lam|giup) (?:\w+ ){0,2}(?:gi|tro|viec nao)\b|\b(?:lam|giup) duoc (?:nhung |minh )?(?:gi|viec nao)\b|\b(?:chuc|tinh) nang (?:gi|nao)\b",
        false,
        "Bạn hỏi mình về lịch học, lịch thi, bài cần nộp, buổi nghỉ, giờ rảnh, tin trường và cách dùng app. Mình cũng làm giúp được, ví dụ “dời Toán sang thứ sáu”, “thêm việc mua sách tối mai”, “nhắc trước 2 tiếng”. Đổi gì mình cũng hỏi bạn trước.",
    ),
    (
        r"\bnguoi that\b|\brobot\b|\bban la (?:ai|gi)\b|\bchatgpt\b",
        false,
        "Mình là trợ lý trong Lumus, không phải người thật. Mình chạy ngay trên máy của bạn.",
    ),
    (
        r"\bdiem danh(?: (?:mon|buoi|lop|khong|o|tinh|co|bao)\b|$)|\bcam thi\b|\bchuyen can\b|\bbuoi vang\b|\bvang (?:may|bao nhieu|qua)\b|\bnghi qua\b|\bduoc nghi may\b|\bnghi (?:\w+ ){0,6}(?:co|bi) sao\b",
        false,
        "Lumus không có số buổi vắng hay quy định điểm danh. Bạn xem đề cương môn học hoặc hỏi giảng viên nhé.",
    ),
    (
        r"\b(?:nop|tre) (?:\w+ ){0,8}(?:bi sao|bi tru|tru diem|co sao)\b",
        false,
        "Mình không biết quy định nộp trễ của môn này. Bạn xem trong bài trên Courses hoặc hỏi giảng viên nhé.",
    ),
    (
        r"^diem\b|\b(?:xem|coi|tra|biet|co) (?:duoc )?diem\b|\bdiem (?:so|tong ket|trung binh|giua ky|cuoi ky|qua trinh|ren luyen)\b|\bgpa\b",
        false,
        "Lumus chưa có điểm của bạn. Bạn xem điểm trên Portal của trường nhé.",
    ),
    (
        r"\b(?:hieu|noi|nghe) (?:\w+ ){0,4}tieng anh\b",
        false,
        "Mình chỉ hiểu chắc tiếng Việt, có dấu hay không dấu đều được. Câu tiếng Anh thì mình dễ hiểu sai.",
    ),
    (
        r"\bgiong (?:noi|mien|dia phuong|bac|nam|hue)\b|\bmicro?\b",
        false,
        "Bấm micro trong Hỏi Lumus rồi nói. Bộ nghe dùng cho tiếng Việt, giọng địa phương có thể nghe sai vài chữ nên bạn xem lại câu trước khi đồng ý.",
    ),
    (
        r"\bghi de\b|\bdong bo (?:\w+ ){0,3}(?:mat|con|giu)\b",
        false,
        "Chỗ bạn tự sửa được giữ lại khi đồng bộ. Nếu trường đổi đúng buổi đó, chỗ bạn sửa có thể không dùng được nữa và Lumus sẽ báo cho bạn.",
    ),
    (
        r"\b(?:ket noi|lien ket|dong bo|them|dang nhap|lay) (?:\w+ ){0,3}(?:portal|classroom|google|courses)\b",
        true,
        "Mở {source}, chọn trang bạn cần rồi đăng nhập.",
    ),
    (
        r"\b(?:danh dau|cho|dat|de) (?:\w+ ){0,8}(?:mon|hoc phan) (?:\w+ ){0,6}ket thuc\b|^(?:\w+ ){0,2}ket thuc (?:\w+ ){0,3}(?:mon|hoc phan)\b",
        false,
        "Nhắn cho mình, ví dụ “kết thúc môn Giải tích” hoặc “kết thúc tất cả các môn”. Tự làm thì mở Môn học, chọn môn rồi bấm Không còn buổi học. Buổi học từ hôm nay được gỡ khỏi lịch, còn lịch thi, hạn nộp và tài liệu vẫn giữ.",
    ),
    (
        r"\b(?:danh dau|tick|xong) (?:\w+ ){0,5}(?:di dau|bien dau|bien mat|o dau|xem lai)\b|\b(?:bo|go|huy) (?:\w+ )?(?:danh dau|tick)\b|\b(?:danh dau|tick) (?:\w+ )?nham\b",
        false,
        "Bài đánh dấu xong chuyển sang mục Đã xong. Mở Đã xong để xem lại hoặc hoàn tác. Dấu này chỉ nằm trên máy, không nộp bài thay bạn.",
    ),
    (
        r"\b(?:mon|buoi|lich|lop) (?:\w+ ){0,5}(?:bien mat|mat tieu|khong hien|dau mat)\b",
        false,
        "Buổi đã nghỉ thì Lumus ẩn đi, bấm Hiện buổi nghỉ trong Lịch để xem lại. Nếu thiếu cả môn thì bạn kiểm tra học kỳ đang chọn trong Môn học rồi làm mới.",
    ),
    (
        r"\b(?:app|lumus) (?:\w+ ){0,2}(?:bao (?:the nao|kieu|ra sao|cho minh|khong)|cap nhat khong)\b|\b(?:doi|nghi|huy) (?:\w+ ){0,8}(?:biet|coi|xem) (?:\w+ ){0,2}(?:bang cach nao|o dau|kieu gi|the nao)\b",
        false,
        "Khi thầy cô báo nghỉ, học bù hay đổi phòng trên Courses, Lumus sửa lịch và gửi thông báo cho bạn. Thông báo chung của trường thì hiện ở Cần bạn xác nhận, lịch chỉ đổi khi bạn đồng ý.",
    ),
    (
        r"\btu y\b|\bkhong hoi (?:minh|truoc|chua)\b",
        false,
        "Bạn nhờ thì mình luôn hỏi trước khi đổi. Riêng tin nghỉ, học bù, đổi phòng của thầy cô trên Courses thì Lumus tự sửa lịch rồi báo cho bạn, sai thì bấm Hoàn tác.",
    ),
    (
        r"\b(?:doi|sua|dat) (?:\w+ ){0,8}(?:nhom|ban|lop|khac) (?:\w+ )?(?:co )?thay khong\b",
        false,
        "Không. Sửa trong Lumus chỉ đổi trên máy của bạn, trường và bạn cùng lớp không thấy.",
    ),
    (
        r"\b(?:doi|sua) .*\b(?:doi|thay doi) theo\b",
        false,
        "Khi lưu, bạn chọn Chỉ buổi này hoặc Từ buổi này trở đi. Chọn Chỉ buổi này thì các tuần sau vẫn như cũ.",
    ),
    (
        r"\bcanh bao\b.*\btrung\b|\btrung\b.*\bcanh bao\b",
        false,
        "Khi bạn dời buổi học hay ca thi mà trùng giờ môn khác, Lumus ghi rõ trước khi bạn đồng ý.",
    ),
    (
        r"\bmat (?:phi|tien)\b|\bmien phi\b|\btra phi\b",
        true,
        "Lumus miễn phí, bạn dùng phần nào cũng không mất tiền.",
    ),
    (
        r"\btat thong bao\b.*\b(?:bu|tre|mat|bat lai)\b|\byen lang\b.*\b(?:bu|tre|mat)\b",
        false,
        "Lời nhắc rơi vào giờ yên lặng sẽ chờ hết giờ yên lặng mới hiện. Việc tới hạn trước lúc đó thì vẫn hiện nhưng không kêu.",
    ),
    (
        r"\btat (?:\w+ )?thong bao\b",
        true,
        "Vào Cài đặt → Nhắc nhở và thông báo để tắt hết hoặc tắt từng loại. Chỉ muốn yên ban đêm thì nhắn “yên lặng từ 22 giờ đến 6 giờ”.",
    ),
    (
        r"\b(?:huy|tat|bo|doi|dat|them|cai) (?:\w+ ){0,3}nhac\b.*\b(?:kieu gi|cach|lam sao|the nao|o dau)\b|\b(?:cach|lam sao) (?:\w+ ){0,2}(?:huy|tat|bo|doi|dat|them|cai) (?:\w+ ){0,3}nhac\b",
        false,
        "Mở mục đó, bấm Sửa rồi đổi Nhắc tôi trước. Hoặc nhắn cho mình, ví dụ “nhắc trước 2 tiếng”. Mốc nhắc chung nằm trong Cài đặt → Nhắc nhở và thông báo.",
    ),
    (
        r"\bcai dat (?:\w+ )?(?:o|nam|cho nao|dau)\b",
        false,
        "Nhắn “mở cài đặt” là mình mở cho bạn.",
    ),
    (
        r"\b(?:slide|tai lieu|giao trinh|bai giang) (?:\w+ ){0,7}(?:o dau|dau|chua|tab nao|moi khong)\b|^(?:co )?(?:slide|tai lieu|giao trinh) (?:moi|mon|chuong|cua|ve)\b",
        false,
        "Mở Môn học rồi chọn môn để xem slide và tài liệu. Có tài liệu mới trên Courses thì Lumus gửi thông báo Tài liệu mới.",
    ),
    (
        r"\btin chi\b",
        false,
        "Mình chưa tra được số tín chỉ từ đây. Bạn xem trong Chương trình đào tạo, {plan}.",
    ),
    (
        r"\b(?:cach|lam sao|huong dan|lam the nao) (?:\w+ ){0,3}(?:them|tao|ghi)\b|\b(?:them|tao) (?:\w+ ){0,2}(?:viec|task|deadline) (?:\w+ ){0,12}(?:o dau|the nao|kieu gi|cho nao|lam sao)\b",
        false,
        "Nhắn cho mình, ví dụ “thêm việc mua sách 6 giờ tối mai”. Muốn tự nhập thì {add}.",
    ),
    (
        r"\b(?:cach|lam sao|huong dan|lam the nao) (?:\w+ ){0,3}(?:sua|doi|chuyen|huy)\b|\b(?:sua|doi|chuyen|huy) (?:\w+ ){0,5}(?:duoc khong|lam sao)\b|\b(?:sua|doi|chuyen|huy) (?:\w+ ){0,7}(?:bam|nhan|mo|vao) (?:\w+ )?(?:dau|cho nao|nut nao)\b|\bban co the (?:\w+ )?(?:sua|doi|chuyen|huy)\b|\bco the (?:sua|doi|chuyen|huy)\b.*\bkhong\b",
        false,
        "Mở buổi học, ca thi hoặc bài đó rồi bấm Sửa. Hoặc nhắn cho mình, ví dụ “dời Toán sang thứ sáu 1 giờ chiều”. Việc này chỉ đổi lịch trong Lumus, trường không biết.",
    ),
    (
        r"\b(?:cach|lam sao|huong dan|lam the nao) (?:\w+ ){0,2}nop\b",
        false,
        "Mở Deadline, chọn bài rồi bấm Nộp bài. Bạn thêm tệp, xem lại rồi gửi. Bài nào Lumus chưa hỗ trợ thì mở trên Courses để nộp.",
    ),
    (
        r"\b(?:quet|chup) (?:\w+ ){0,2}(?:anh|thong bao|lich)\b|\bdoc anh\b",
        true,
        "Mở Hỏi Lumus rồi bấm Quét, sau đó chọn ảnh hoặc dán chữ. Bạn kiểm tra môn, ngày và giờ rồi mới lưu.",
    ),
    (
        r"\b(?:ai|thay nao|co nao|giang vien nao) day\b|\bten (?:giang vien|thay|co)\b|\b(?:giao vien|giang vien|gv|thay|co) (?:\w+ ){0,4}la ai\b|\b(?:giao vien|giang vien|gv|thay|co) day (?:\w+ ){0,5}ten (?:la )?gi\b|\b(?:email|mail|so dien thoai|sdt) (?:cua )?(?:thay|co|giang vien|gv)\b",
        false,
        "Mình chưa tra được giảng viên từ đây. Mở Môn học rồi chọn môn, Lumus có tên giảng viên thì hiện ở đó.",
    ),
    (
        r"\bquyen (?:doi|sua|huy)\b|\bduoc tu doi\b",
        false,
        "Mình không biết quy định của trường. Bạn hỏi giảng viên hoặc phòng đào tạo nhé. Trong Lumus, bạn sửa lịch nào cũng chỉ đổi trên máy của mình.",
    ),
];

// What only the school knows: where to look.
pub(super) fn school(t: &str) -> Option<&'static str> {
    Some(if re!(r"\bhoc phi\b").is_match(t) {
        "Lumus không có số học phí của bạn. Hạn đóng do trường thông báo, bạn nhắn “tìm tin học phí” để xem."
    } else if re!(r"\bnghi (?:le|tet)\b|\b(?:le|tet) (?:\w+ ){0,3}nghi\b|\ble keo\b").is_match(t) {
        "Lịch nghỉ lễ, Tết do trường thông báo. Bạn nhắn “tìm tin nghỉ Tết” để xem."
    } else if re!(r"\bdang ky (?:hoc phan|mon|hoc ky|chuyen nganh)\b").is_match(t) {
        "Đợt đăng ký do trường thông báo. Bạn nhắn “tìm tin đăng ký học phần” để xem."
    } else if re!(r"^(?:(?:tim|xem|doc|co) )?(?:thong )?tin\b|\b(?:truong|khoa) (?:\w+ ){0,2}(?:dang|cho nghi|dong cua|cap nhat)\b").is_match(t) {
        "Mình chưa trả lời chắc được câu này. Bạn mở Tin trường rồi tìm trong tin mới nhất nhé."
    } else if re!(r"\bgi moi\b|\bmoi dang gi\b").is_match(t) {
        "Tin mới của môn học nằm trong Thông báo, tin của trường nằm trong Tin trường."
    } else {
        return None;
    })
}

pub(crate) fn how(text: &str) -> Option<String> {
    static FITS: std::sync::LazyLock<Vec<regex_lite::Regex>> = std::sync::LazyLock::new(|| {
        (RULES.iter())
            .map(|rule| regex_lite::Regex::new(rule.0).unwrap())
            .collect()
    });
    let t = plain(text);
    if re!(r"^(?:tim|loc|liet ke)\b").is_match(&t) {
        return None;
    }
    let asks = re!(ASKS).is_match(&t);
    let (_, rule) =
        (FITS.iter().zip(RULES)).find(|(fits, rule)| (asks || !rule.1) && fits.is_match(&t))?;
    let phone = cfg!(lumus_mobile);
    let mut answer = rule.2.to_owned();
    // Where things are: on the desktop, on the phone.
    for (slot, desktop, mobile) in [
        (
            "{data}",
            "Cài đặt → Tài khoản và dữ liệu",
            "Cài đặt → Dữ liệu trên máy",
        ),
        (
            "{dark}",
            "Vào Cài đặt → Chung → Chế độ tối, hoặc nhắn “bật chế độ tối”. Lumus giữ nguyên lựa chọn của bạn, không tự đổi theo giờ.",
            "Vào Cài đặt → Giao diện, hoặc nhắn “bật chế độ tối”. Chọn Theo hệ thống thì đổi theo điện thoại, chọn Sáng hoặc Tối thì giữ nguyên.",
        ),
        (
            "{screen}",
            "Tắt màn hình vẫn có nhắc. Máy ngủ thì không nhắc được, bạn mở lại thì Lumus nhắc tiếp những việc chưa tới hạn.",
            "Tắt màn hình vẫn có nhắc.",
        ),
        ("{size}", "Chung", "Cỡ chữ"),
        (
            "{source}",
            "Cài đặt → Đồng bộ",
            "Cài đặt → Courses, hoặc Google và Portal",
        ),
        ("{plan}", "mở từ Cài đặt", "ở cuối trang Môn học"),
        (
            "{add}",
            "mở Deadline và bấm Thêm việc",
            "bấm nút cộng ở Hôm nay",
        ),
    ] {
        answer = answer.replace(slot, if phone { mobile } else { desktop });
    }
    Some(if phone {
        answer.replace("Bấm", "Chạm").replace("bấm", "chạm")
    } else {
        answer
    })
}
