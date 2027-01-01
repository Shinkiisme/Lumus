package io.lumus.android

import androidx.compose.ui.unit.Dp
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/** Help articles and the privacy answers; adapted from the desktop's guide.rs for a phone. */
sealed interface GuideScreen : Screen {
    data object Topics : GuideScreen
    data object Privacy : GuideScreen
    data class Article(val index: Int) : GuideScreen
}

private class Topic(val title: String, val body: String, val action: String, val open: (LumusModel) -> Unit)

private fun tab(t: Tab): (LumusModel) -> Unit = { it.showTab(t) }
private val settings: (LumusModel) -> Unit = { it.go(Screen.Settings) }

private const val REPORT_PRIVACY = "Khi thấy Lumus hiểu sai, chạm Chưa đúng rồi chọn lý do. Chỉ khi bạn chạm Gửi, Google Forms mới nhận lý do, vị trí trong ứng dụng, cách Lumus tạo kết quả, phiên bản ứng dụng, hệ thống và liên kết tin công khai nếu có. Ghi chú chỉ đi kèm khi bạn nhập. Nội dung chỉ đi kèm khi bạn đánh dấu và xem trước."

private val TOPICS = listOf(
    Topic(
        "Hôm nay",
        "Xem giờ và phòng của buổi tới, bài cần nộp và lịch ngày mai. Chạm một dòng để xem chi tiết. Dấu cộng thêm việc riêng.\n\nChạm vòng tròn để đánh dấu đã xong trên máy. Mở Đã xong để bỏ dấu. Muốn nộp bài, mở bài và chọn Nộp bài.\n\nĐốm sáng trên dây chỉ mục đang mở. Chạm biểu tượng Đóm ở góc dưới bên phải để hỏi Lumus. Giữ Đóm trên vạch giờ rồi thả để đổi nền sáng tối. Đổi sáng, tối hoặc tắt Đóm trong Cài đặt.",
        "Mở Hôm nay", tab(Tab.TODAY),
    ),
    Topic(
        "Deadline và nộp bài",
        "Hạn xếp theo ngày. Kính lúp tìm không cần dấu, Lọc chọn trạng thái hoặc nhóm theo môn. Hạn 00:00 là cuối ngày hôm trước.\n\nMở một bài để Nộp bài hoặc Lưu nháp. Bạn xem lại toàn bộ trước khi Lumus gửi tới Courses. Biểu mẫu chưa hỗ trợ thì dùng Mở trên Courses.",
        "Mở Deadline", tab(Tab.DEADLINES),
    ),
    Topic(
        "Lịch và lịch thi",
        "Chọn Tuần rồi chạm một ngày để xem buổi học và hạn nộp. Chọn Tháng để tìm ngày khác. Muốn xem buổi đã ẩn, chạm Hiện buổi nghỉ.\n\nMỗi học kỳ, mở Cài đặt → Google và Portal → Portal để lấy lịch. Đăng nhập và tự giải CAPTCHA nếu có.\n\nTrong Lịch, xem ca thi, chọn lớp nếu cần và đối chiếu lịch gốc trước ngày thi.",
        "Mở Lịch", tab(Tab.CALENDAR),
    ),
    Topic(
        "Khi lịch học thay đổi",
        "Khi thầy cô báo nghỉ, học bù hay đổi phòng trên diễn đàn, mở buổi học ở Hôm nay để đọc tin gốc. Sai thì chạm Hoàn tác.\n\nThông báo chung của trường gộp vào một thẻ ở Cần bạn xác nhận, ghi rõ các buổi bị ảnh hưởng. Lịch chỉ đổi khi bạn chạm Thêm vào lịch. Nếu chi tiết nằm trong tệp, thẻ có nút Mở thông báo.",
        "Mở Hôm nay", tab(Tab.TODAY),
    ),
    Topic(
        "Môn học và tài liệu",
        "Hết buổi nhưng còn chờ thi? Chọn Không còn buổi học. Lumus ẩn các buổi còn lại, vẫn giữ ca thi, hạn nộp và tài liệu. Đã nghỉ học khác với Đã kết thúc. Nếu môn không thi, chọn Kết thúc hẳn khi nút này hiện ra. Muốn học tiếp, chọn Mở lại môn.\n\nChạm tên học kỳ để đổi kỳ. Tệp Courses đã tải mở được khi mất mạng. Liên kết và tài liệu Classroom mở trong trình duyệt.\n\nKhi chạy nền, Lumus kiểm tra tài liệu và liên kết khoảng 30 phút một lần. Lần đầu chỉ ghi nhận. Từ lần sau, chạm Tài liệu mới → Mở môn học để tìm mục Mới hoặc Đã cập nhật.",
        "Mở Môn học", tab(Tab.SUBJECTS),
    ),
    Topic(
        "Tin trường",
        "Chọn chủ đề để lọc tin. Sắp hết hạn đưa lên đầu tối đa ba tin có hạn trong 14 ngày tới. Chạm × để ẩn một tin.\n\nChạm tiêu đề ngắn để đọc cả bài và xem bảng. Chọn Mở bài gốc để đối chiếu. Với Nhắc tôi, kiểm tra ngày giờ trước khi lưu, nhất là hạn đọc từ PDF.",
        "Mở Tin trường", tab(Tab.NEWS),
    ),
    Topic(
        "Nguồn dữ liệu",
        "Mở Cài đặt → Courses để xem các trang của trường. Google Classroom, Google Calendar và Portal nằm ở Google và Portal. Để dùng Classroom, cho phép đọc lớp và bài tập. Quyền xem tài liệu và bài đăng là tuỳ chọn. Nếu thiếu, mở Google Classroom rồi chạm Cấp thêm quyền.\n\nĐăng nhập Courses trên trang của trường; hết phiên thì đăng nhập lại. Tắt công tắc để tạm ngừng đồng bộ mà vẫn giữ phiên. Google Calendar chỉ đồng bộ các nhóm bạn bật, trên lịch Lumus.",
        "Mở Cài đặt", settings,
    ),
    Topic(
        "Thông báo và nhắc hạn",
        "Hạn tìm thấy trong bài đăng chỉ là gợi ý. Mở thông báo, kiểm tra đoạn trích rồi chạm Thêm hạn hoặc Xác nhận hạn. Bạn có thể sửa ngày giờ hoặc bỏ qua.\n\nKhi đã có deadline, Lumus hỏi bạn có muốn được nhắc không. Muốn bật sau, mở Cài đặt → Nhắc nhở và thông báo.\n\nChọn Tối giản, Cân bằng hoặc Đầy đủ. Mở Tuỳ chỉnh để chọn từng loại. Lời nhắc có thể trễ vài phút nếu máy không cho Lumus đặt báo thức chính xác.",
        "Mở Nhắc nhở và thông báo", { it.go(Screen.Alerts) },
    ),
    Topic("Báo kết quả chưa đúng", REPORT_PRIVACY, "Mở Cài đặt", settings),
    Topic(
        "Khi có gì không ổn",
        "Thiếu bài tập: kiểm tra đã đăng nhập Courses, bỏ bộ lọc rồi kéo để làm mới.\n\nKhông thấy lời nhắc: kiểm tra quyền thông báo của Android, chế độ nhắc và giờ yên lặng.\n\nBản mới hiện một dòng ở đầu Cài đặt; kiểm tra bằng tay bằng cách chạm số bản ở cuối Cài đặt. Góp ý và báo lỗi cũng ở Cài đặt, đừng dán mật khẩu.",
        "Mở Cài đặt", settings,
    ),
    Topic(
        "Hỏi Lumus và Quét",
        "Chạm biểu tượng Đóm ở góc dưới bên phải rồi thử “Mai học gì?”. Hỏi về lịch vừa đổi, giờ trùng nhau, lời nhắc hoặc cách dùng Lumus. Nếu chưa có dữ liệu, kiểm tra nguồn và làm mới. Nếu đã có dữ liệu nhưng hết bài cần nộp, Lumus sẽ nói rõ.\n\nChạm micro để nói. Lần đầu, bạn cần đồng ý tải bộ nghe. Lumus chép lời trên máy rồi gửi câu vào cuộc trò chuyện. Chọn Chat mới để đổi chủ đề.\n\nChạm Quét để dán thông báo, chọn ảnh hoặc chụp ảnh. Đối chiếu môn, ngày và giờ với bản gốc trước khi lưu.",
        "Hỏi Lumus", { it.go(Screen.Assistant(ask = true)) },
    ),
    Topic(
        "Sửa lịch",
        "Mở buổi học hoặc ca thi rồi chạm Sửa. Chạm hình lịch để chọn ngày trong tháng. Bạn có thể đổi giờ, phòng, đặt lời nhắc hoặc đánh dấu nghỉ một buổi.\n\nVới bài Courses, chọn Đặt mốc của bạn để thêm lời nhắc. Hạn thật của trường vẫn giữ nguyên. Chọn Hoàn tác ngay sau khi lưu nếu sửa nhầm.",
        "Mở Lịch", tab(Tab.CALENDAR),
    ),
    Topic(
        "Nhờ Lumus làm giúp",
        "Gõ hoặc nói “dời Kỹ năng mềm sang thứ sáu 1 giờ chiều”. Bạn cũng có thể nhờ kết thúc hoặc mở lại một môn. Mỗi lần chỉ nên nhờ một việc.\n\nĐọc thẻ rồi chọn Đồng ý, Sửa hoặc Thôi. Lịch chỉ đổi khi bạn đồng ý. Vừa lưu xong, chọn Hoàn tác nếu cần.\n\nLumus không nhắn giảng viên, nộp bài hay đăng ký học phần thay bạn.\n\nNhấn giữ biểu tượng Lumus trên màn hình chính để mở thẳng Hỏi Lumus hoặc nói ngay.",
        "Hỏi Lumus", { it.go(Screen.Assistant(ask = true)) },
    ),
)

private val PRIVACY = listOf(
    "Báo kết quả chưa đúng gửi những gì?" to REPORT_PRIVACY,
    "Máy lưu những gì?" to
        "Để bạn xem lại khi mất mạng, Lumus lưu tên môn, danh sách tài liệu và liên kết của môn, nội dung bài tập, hạn nộp, trạng thái nộp, lịch thi và tin trường. Mục Môn học chỉ tải tệp khi bạn chạm tệp đó. Đăng xuất vẫn giữ các tệp này trên máy. Máy cũng lưu lựa chọn của bạn, hộp thông báo, việc cá nhân và tin đã lưu. Nếu bạn lấy dữ liệu từ Portal, máy lưu thời khoá biểu và lịch thi của bạn, cùng những thay đổi lịch đọc được từ tin diễn đàn và tin trường. Những chỗ bạn tự sửa trong lịch cũng chỉ nằm trên máy. Nếu bạn kết nối Google Classroom, máy còn lưu lớp, bài tập, dòng đầu của bài đăng, tên tài liệu và liên kết đính kèm; ngắt kết nối sẽ xoá. Khóa học của bạn được suy ra từ mã số sinh viên trong tài khoản Courses và chỉ lưu năm khóa, không lưu mã số.\n\nTất cả nằm trong bộ nhớ riêng của ứng dụng, các ứng dụng khác không đọc được. Hãy khoá màn hình khi rời máy.",
    "Thông tin nào được gửi tới trường?" to
        "Lumus xử lý câu hỏi, giọng nói và ảnh bạn chọn trên máy, không lưu bản ghi âm. Lần đầu dùng micro, nếu bạn đồng ý, Lumus tải bộ nghe tiếng Việt từ Hugging Face. Máy lưu các đoạn yêu cầu bạn đã gắn vào bài và ghi nhớ gợi ý bạn bỏ qua. Việc đã lưu có thể đồng bộ với Google Calendar theo lựa chọn của bạn.\n\nKhi đồng bộ, Lumus gửi mã đăng nhập cho trang Courses bạn đã kết nối để lấy bài tập, tài liệu môn học và tin diễn đàn. Nếu bạn kết nối Google Classroom, Lumus đọc từ Google lớp, bài tập, trạng thái nộp và, khi bạn cho phép, tài liệu và bài đăng của lớp. Ứng dụng tải lịch thi, tin công khai và PDF công khai (kế hoạch năm học, chương trình đào tạo và thời khoá biểu PDF cho Chương trình Đề án CNTT) từ trang của trường, ctda.hcmus.edu.vn hoặc Google Drive. Lumus tải danh mục ngành, mốc học kỳ và liên kết tài liệu công khai từ GitHub mỗi ngày. Máy tự đối chiếu với hồ sơ của bạn, không gửi ngành, khóa hay tài khoản lên GitHub. Khi bạn chạm Lấy từ Portal, bạn đăng nhập trang Portal HCMUS chính thức; trang đó đọc thời khoá biểu và lịch thi rồi chuyển về máy, Lumus không thấy mật khẩu (Portal CTĐA khoa CNTT chỉ lấy lịch học). Khi bạn chọn Nhắc tôi ở Tin trường, ứng dụng nhận dạng chữ trong tệp đính kèm ngay trên máy và chỉ lưu phần chữ cùng nguồn, không giữ PDF hay ảnh trang. Việc lọc tin và tìm nghỉ học, học bù, đổi phòng hay lịch vấn đáp đều diễn ra trên máy. Khi bạn xác nhận lưu nháp hoặc nộp bài, ứng dụng gửi nội dung và tệp đã duyệt tới Courses. Nếu bạn kết nối Google Calendar, chỉ các nhóm bạn đang bật (Lịch học, Lịch thi, Hạn nộp, Việc riêng) mới được đồng bộ trên lịch Lumus trong tài khoản Google của bạn; Lumus chỉ đọc và ghi sự kiện trên lịch Lumus.\n\nLời nhắc được kiểm tra nền kể cả khi bạn đóng ứng dụng.\n\nMỗi ngày một lần, Lumus hỏi GitHub xem có bản mới không. Yêu cầu này không gửi thông tin cá nhân và có thể tắt trong Cài đặt → số bản ở cuối trang → Tự kiểm tra bản mới. Khi bạn chạm Cập nhật ngay, Lumus tải tệp APK phù hợp với máy từ GitHub Releases, kiểm tra mã SHA-256 rồi mở trình cài đặt của Android để bạn xác nhận. Phiên đăng nhập và dữ liệu được giữ nguyên. Bạn cũng có thể tải thủ công tại lumus-app.vercel.app.\n\nKhi bạn chạm Gửi trong Góp ý và báo lỗi, nội dung bạn nhập, cách liên hệ (nếu có), phiên bản ứng dụng và tên máy mới được gửi tới nhà phát triển qua Google Forms.",
    "Lumus có giữ mật khẩu của tôi không?" to
        "Không. Bạn đăng nhập trên trang của trường. Lumus chỉ lưu mã truy cập do Courses cấp, được mã hoá bằng khoá trong Android Keystore và cất trong bộ nhớ riêng của ứng dụng, để bạn không phải đăng nhập mỗi lần. Khi nộp bài FIT hoặc bài cần cam kết trực tiếp, Lumus dùng chung bộ lưu trữ Android WebView/CookieManager mặc định với cửa sổ Portal, chỉ đọc cookie đúng phạm vi máy chủ Courses và xác minh đúng tài khoản trước khi đọc biểu mẫu. Đăng xuất từng trang sẽ xoá cookie Courses của trang đó (báo nếu chưa xoá hết MoodleSession); đăng xuất tất cả hoặc xoá dữ liệu sẽ xoá toàn bộ cookie và dữ liệu WebView. Nếu máy được đặt lại, bạn chỉ cần đăng nhập lại.",
    "Làm sao xoá dữ liệu trên máy?" to
        "Chạm Đăng xuất trong Cài đặt → Courses để xoá mã đăng nhập của trang đó, dữ liệu học tập vẫn còn. Muốn xoá cả dữ liệu học tập, vào Cài đặt → Dữ liệu trên máy → Đăng xuất và xoá dữ liệu trên máy. Gỡ Lumus khỏi máy cũng xoá toàn bộ dữ liệu và dừng nhắc việc.\n\nBài đã nộp và tài khoản trên Courses vẫn còn. Nếu dùng máy chung, hãy đăng xuất khỏi trang trường trong trình duyệt.",
)

/** Title and rows share the left edge of every other page. */
@Composable
private fun GuidePage(title: String, modifier: Modifier, gap: Dp = 0.dp, content: @Composable ColumnScope.() -> Unit) =
    FadingColumn(modifier.page(), contentPadding = PaddingValues(bottom = 32.dp)) {
        ScreenHeader(title)
        Spacer(Modifier.height(8.dp))
        Column(Modifier.flatInset(), verticalArrangement = Arrangement.spacedBy(gap), content = content)
    }

@Composable
fun TopicsScreen(modifier: Modifier, model: LumusModel) = GuidePage("Hướng dẫn sử dụng", modifier) {
    TOPICS.forEachIndexed { i, t ->
        GroupRow(t.title, onClick = { model.go(GuideScreen.Article(i)) }, chevron = true)
    }
}

@Composable
fun ArticleScreen(index: Int, modifier: Modifier, model: LumusModel) {
    val t = TOPICS[index]
    GuidePage("Hướng dẫn", modifier, 12.dp) {
        Text(t.title, style = MaterialTheme.typography.titleLarge)
        Text(t.body, style = MaterialTheme.typography.bodyLarge)
        LButton(t.action, { t.open(model) }, Modifier.fillMaxWidth(), kind = Kind.Tint)
    }
}

@Composable
fun PrivacyScreen(modifier: Modifier) = GuidePage("Quyền riêng tư", modifier, 8.dp) {
    for ((q, a) in PRIVACY) {
        SectionHeader(q)
        Text(a, style = MaterialTheme.typography.bodyLarge)
    }
}

fun guideTitle(s: GuideScreen) = when (s) {
    GuideScreen.Topics -> "Hướng dẫn sử dụng"
    GuideScreen.Privacy -> "Quyền riêng tư và dữ liệu"
    is GuideScreen.Article -> "Hướng dẫn"
}

@Composable
fun GuideContent(s: GuideScreen, modifier: Modifier, model: LumusModel) = when (s) {
    GuideScreen.Topics -> TopicsScreen(modifier, model)
    GuideScreen.Privacy -> PrivacyScreen(modifier)
    is GuideScreen.Article -> ArticleScreen(s.index, modifier, model)
}
