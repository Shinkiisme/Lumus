package io.lumus.android

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp

/** Intro slides, help articles and the privacy answers; adapted from the desktop's guide.rs for a phone. */
sealed interface GuideScreen : Screen {
    data object Intro : GuideScreen
    data object Topics : GuideScreen
    data object Privacy : GuideScreen
    data class Article(val index: Int) : GuideScreen
}

private val SLIDES = listOf(
    "Chào bạn đến với Lumus" to
        "Lumus gom deadline trên Courses, thời khoá biểu, lịch thi và tin trường vào một ứng dụng, rồi nhắc bạn trước hạn.",
    "Thiết lập cùng Lumus" to
        "Bắt đầu bằng việc chọn khoa. Sau đó, bạn có thể kết nối Courses để lấy bài tập và Portal để xem lịch học. Bạn có thể đăng nhập sau.",
)

private class Topic(val title: String, val body: String, val action: String, val open: (LumusModel) -> Unit)

private fun tab(t: Tab): (LumusModel) -> Unit = { it.showTab(t) }
private val settings: (LumusModel) -> Unit = { it.go(Screen.Settings) }

private val TOPICS = listOf(
    Topic(
        "Chọn khoa và chương trình học",
        "1. Mở Cài đặt → Hồ sơ học tập và chọn khoa bạn đang học. Nếu khoa hoặc ngành chỉ có một lựa chọn ngành hay chương trình, Lumus tự điền sẵn. Nếu học tại khoa Công nghệ Thông tin, chọn thêm chương trình học.\n\n2. Chọn ngành nếu bạn muốn tải chương trình đào tạo. Bạn có thể bổ sung ngành sau.\n\n3. Kết nối Courses để Lumus xác định khoá nhập học. Khi có PDF phù hợp, mở Chương trình đào tạo trong Môn học để xem bản đã lưu trên máy.",
        "Mở Hồ sơ học tập",
    ) { it.go(Screen.Setup) },
    Topic(
        "Kết nối và đồng bộ Courses",
        "1. Mở Cài đặt → Courses. Chạm Đăng nhập bên cạnh trang Courses bạn học và đăng nhập trên trang của trường. Khi nhận phiên hợp lệ, màn hình đăng nhập tự đóng ngay để Lumus hoàn tất xác thực và đồng bộ ngầm qua WorkManager (mã hoá tạm bằng Android Keystore). Khi hết phiên, đăng nhập lại.\n\n2. Lumus kiểm tra Courses nền theo chu kỳ trong Cài đặt thông báo. Bật hoặc tắt công tắc cạnh từng trang để tạm ngừng đồng bộ mà vẫn giữ phiên đăng nhập; chạm Đăng xuất để xoá phiên của trang đó. Trong Cài đặt → Tuỳ chọn, bạn có thể chỉnh Cỡ chữ 4 mức (90% · 100% · 110% · 125%) nhân theo cỡ chữ hệ thống.\n\n3. Muốn xem thời khoá biểu, mỗi học kỳ chọn Lấy từ Portal hoặc Lấy lại. Đăng nhập Portal HCMUS và tự giải CAPTCHA. Riêng Chương trình Đề án khoa CNTT (Tăng cường tiếng Anh, Tiên tiến) dùng Portal CTĐA. Chọn học kỳ, nhập ngày nếu thiếu PDF rồi chọn Lấy lịch. Lumus đối chiếu PDF của khoa để bổ sung phòng. Kiểm tra buổi học ở mục Lịch: chế độ Tuần hiển thị trọn 7 ngày trên một màn hình, chạm buổi học hoặc ô ngày để mở chi tiết trong ngày.\n\n4. Khi có tin nghỉ học, học bù hoặc đổi phòng, Hôm nay hiện mục Thay đổi lịch. Chọn Xem nguồn để kiểm tra, Áp dụng hoặc Bỏ qua đề xuất. Với thay đổi đã áp dụng, bạn có thể Hoàn tác. Để đổi cách xử lý, vào Cài đặt thông báo → Thay đổi lịch.",
        "Mở Cài đặt", settings,
    ),
    Topic(
        "Hỏi Lumus và deadline",
        "Trên thanh tiêu đề Hôm nay, chạm biểu tượng tìm kiếm để mở Hỏi Lumus.\n\nThử hỏi “Có tin học phí tuần này?” rồi nhắn tiếp “Còn tuần trước?”. Để tìm riêng trong Hộp thư, hỏi “Hộp thư có tin học phí nào?”. Lumus tìm trong dữ liệu đã lưu và không xác nhận bạn đã đóng tiền. Khi có nhiều môn trùng tên, gửi thêm mã môn. Chọn Chat mới để bắt đầu lại.\n\nChạm Quét ở đầu cuộc trò chuyện. Chụp ảnh, chọn ảnh hoặc dán chữ rồi chạm Phân tích. Chọn Sửa nội dung quét nếu cần. Kiểm tra ngày đăng, môn và thời hạn trước khi lưu việc, đề xuất đổi lịch hoặc gắn yêu cầu vào bài nộp.\n\nHôm nay xếp buổi học, ca thi và hạn nộp của một ngày theo giờ, kèm vạch bây giờ. Chạm một ngày trên dải tuần để xem ngày đó. Bên dưới là Ngày mai và Sắp tới (hạn và ca thi gần nhất trong 2–14 ngày). Chạm một dòng để mở chi tiết. Chạm vòng tròn bên phải để ẩn bài đã làm hoặc việc riêng. Buổi học đã kết thúc thì chạm vào khối rồi chọn Đánh dấu đã kết thúc. Lumus ngừng nhắc mục đó. Thao tác này chỉ lưu trên máy, không nộp bài lên Courses.\n\nMở Đã xong để xem lại theo ngày. Chạm mũi tên hoàn tác để đưa mục bạn đánh dấu trở lại danh sách. Bài đã nộp trên Courses không có nút hoàn tác.\n\nDeadline xếp theo ngày và tìm không dấu; chạm Lọc để chọn trạng thái hoặc nhóm theo môn. Chạm Thêm việc để thêm việc cá nhân, lưu trên máy và dùng chung mốc nhắc với deadline. Bài đã nộp vẫn hiện đến khi hết hạn. Hạn 00:00 là cuối ngày hôm trước.",
        "Mở Deadline", tab(Tab.DEADLINES),
    ),
    Topic(
        "Nộp bài và lưu nháp",
        "Trong chi tiết deadline, chọn Nộp bài để nhập nội dung và chọn tệp từ máy. Bạn xem lại toàn bộ trước khi gửi.\n\nChọn Lưu nháp nếu bài cho phép: bài chưa nộp chính thức và bạn có thể sửa tiếp. Muốn nộp, xác nhận ở bước xem lại. Lumus chỉ gửi nội dung và tệp tới Courses sau khi bạn xác nhận.\n\nBài FIT chọn cá nhân hoặc nhóm và cam kết nộp bài cũng thao tác ngay trong Lumus sau khi đăng nhập phiên web Courses trong app (dùng lại khi còn hiệu lực, đăng nhập lại khi hết hạn hoặc đổi tài khoản; bài FIT chưa từng nộp cũng có thể cần phiên web để kiểm tra fitnhom). Sau khi lưu nháp hoặc nộp thành công, Lumus nhớ lựa chọn cá nhân hoặc nhóm theo từng môn và tài khoản trên máy này. Nếu bài tiếp theo chưa có lựa chọn, bấm Dùng nhóm gần nhất của môn này hoặc Dùng lại lựa chọn làm một mình. Lumus chỉ điền những bạn còn trong danh sách lớp và báo số bạn bị thiếu. Bạn vẫn cần xem lại và xác nhận trước khi gửi. Đăng xuất sẽ xoá nhóm đã nhớ của trang đó. Biểu mẫu tuỳ biến chưa hỗ trợ sẽ mở bằng Mở trên Courses.",
        "Mở Deadline", tab(Tab.DEADLINES),
    ),
    Topic(
        "Thiết lập lịch thi",
        "Bạn xem được lịch thi công khai trên trang Khảo thí HCMUS (và bảng chi tiết trên ctda.hcmus.edu.vn nếu học Chương trình Đề án CNTT) mà không cần đăng nhập. Khi kết nối Courses, Lumus đối chiếu môn và lớp của bạn để tìm ca thi. Portal HCMUS là tuỳ chọn: khi bạn lấy thời khoá biểu từ Portal HCMUS, Lumus cũng nhận ca thi cá nhân nếu trường đã công bố.\n\nChạm Xem lịch thi gốc để đối chiếu với thông báo của trường. Nếu chưa khớp ca, chọn môn rồi chọn lớp. Môn không có thi thì chọn Không thi. Ca vấn đáp, seminar hay thi riêng giảng viên đăng trên diễn đàn môn học cũng được thêm vào đây. Muốn xem lại ca đã ẩn, mở Đã ẩn và chọn Hiện lại.\n\nNút ba chấm ở góc trên có Xem lịch thi gốc và Kế hoạch năm học: PDF được lưu trên máy sau lần tải thành công.",
        "Mở Lịch thi", { it.showExams() },
    ),
    Topic(
        "Theo dõi tin trường",
        "Lumus lấy tin từ HCMUS, CTSV, Khảo thí, web khoa bạn chọn và (với Chương trình Đề án CNTT) ctda.hcmus.edu.vn, đồng thời tự ẩn tin sau đại học và hệ đào tạo khác (từ xa, vừa làm vừa học, văn bằng 2). Chọn chủ đề hoặc tìm không dấu theo tiêu đề, nội dung và tên tệp đính kèm. Dành cho bạn ẩn tin của khoa, chương trình hay khóa khác. Chạm tiêu đề để mở bài gốc. Chạm nút ba chấm ở mỗi tin để Lưu tin, chọn Nhắc tôi tạo việc cá nhân hoặc Không quan tâm để ẩn tin. Vào Tất cả để hiện lại.\n\nKhi chọn Nhắc tôi, ứng dụng tìm hạn trong tin và vài trang đầu của mỗi PDF đủ điều kiện. Chọn hạn nếu có nhiều mốc. Các mốc đã qua nằm trong mục Xem mốc đã qua và không thể chọn. Kiểm tra lại với bài gốc vì bản quét có thể bị đọc sai, nhập thêm giờ nếu chỉ có ngày, rồi chạm Lưu.",
        "Mở Tin trường", tab(Tab.NEWS),
    ),
    Topic(
        "Tìm môn và tải tài liệu",
        "1. Mở Môn học để xem kỳ hiện tại. Chạm tên học kỳ ở đầu trang để chuyển giữa các học kỳ. Nếu thiếu môn, kiểm tra trang Courses đã kết nối rồi kéo để làm mới.\n\n2. Tìm theo tên hoặc mã môn rồi mở môn. Lumus chỉ hiện thông tin giảng viên mà Courses cho phép xem.\n\n3. Trong Tài liệu môn học, chạm một tệp để tải về, tiến độ hiện ngay trên dòng. Sau đó chạm lại để mở kể cả khi mất mạng. Liên kết ngoài (Google Drive, PDF…) chỉ mở trong trình duyệt, không lưu ngoại tuyến.\n\n4. Khi học xong một môn, chọn Đánh dấu đã kết thúc để ẩn các buổi học và học bù từ hôm nay. Lịch thi, hạn nộp và tài liệu vẫn được giữ. Chọn Mở lại môn để khôi phục.",
        "Mở Môn học", tab(Tab.SUBJECTS),
    ),
    Topic(
        "Dung lượng và tài liệu kỳ cũ",
        "Xoá một tệp trong Môn học bằng cách bấm Xoá rồi Xoá trên máy. Bạn có thể tải lại nếu Courses vẫn cho phép. Để xem dung lượng, mở Cài đặt → Tài khoản và dữ liệu → Tài liệu đã tải. Nút Xoá tất cả bên cạnh một môn chỉ xoá các tệp của môn đó sau khi bạn xác nhận.\n\nTài liệu nằm riêng trên máy này, nên xoá không ảnh hưởng bản trên Courses. Để dọn toàn bộ, dùng Đăng xuất và xoá dữ liệu trên máy trong cùng mục.",
        "Mở Tài khoản và dữ liệu", { it.go(if (it.sampling) Screen.Settings else Screen.Accounts) },
    ),
    Topic(
        "Đồng bộ Google Calendar",
        "1. Trong Cài đặt, mở Google Calendar → Mục đồng bộ. Bật ít nhất một mục, đóng bảng chọn và chạm Kết nối, rồi cấp quyền cho tài khoản Google của bạn.\n\n2. Chọn lịch Lumus đã liên kết hoặc tạo lịch Lumus mới. Dùng cùng lịch trên các thiết bị. Bạn có thể bật hoặc tắt từng nhóm Lịch học, Lịch thi, Hạn nộp và Việc riêng từ hôm qua đến 35 ngày tới; nếu tự tạo lịch học trên Google Calendar, tắt mục Lịch học để không bị ghi đè.\n\n3. Mở Google Calendar và bật hiển thị lịch Lumus. Sự kiện bạn tạo trong lịch Lumus trên Google cũng hiện trong ứng dụng.\n\nNgắt kết nối giữ nguyên lịch trên Google.",
        "Mở Cài đặt", settings,
    ),
    Topic(
        "Thông báo và nhắc đúng giờ",
        "Lần đầu mở ứng dụng, hãy cho phép gửi thông báo. Nếu lỡ từ chối, bật lại trong cài đặt thông báo của Android.\n\nLumus đặt báo thức chính xác cho mốc nhắc gần nhất, nên lời nhắc đến đúng giờ cả khi máy ở chế độ tiết kiệm pin. Trên một số máy Android 12 trở lên, nếu bạn thu hồi quyền Báo thức & lời nhắc trong cài đặt ứng dụng, lời nhắc có thể trễ vài phút.\n\nTrong Cài đặt thông báo, chọn Tối giản, Cân bằng hoặc Đầy đủ, rồi chỉnh từng nhóm, mốc nhắc, từ khoá, giờ yên lặng và chu kỳ làm mới. Chạm chuông ở góc trên để xem thông báo. Nhãn Nhắc hạn nộp và Diễn đàn giúp phân biệt các tin có tiêu đề giống nhau. Chạm từng tin để đọc nội dung, ghim, đánh dấu chưa đọc hoặc xoá.",
        "Mở Cài đặt thông báo", { it.go(Screen.Alerts) },
    ),
    Topic(
        "Kiểm tra bản mới và góp ý",
        "Lumus hỏi GitHub Releases mỗi ngày một lần xem có bản mới không, không gửi thông tin cá nhân. Bạn có thể tắt kiểm tra tự động trong Cài đặt → Cập nhật → Tự kiểm tra bản mới hoặc chạm Kiểm tra ngay để tự kiểm tra.\n\nKhi biểu tượng Cài đặt có chấm xanh, mở Cài đặt → Cập nhật và chạm Cập nhật ngay. Lumus tải tệp APK phù hợp với máy từ GitHub Releases, kiểm tra mã SHA-256 rồi mở trình cài đặt của Android. Nếu được hỏi, hãy cho phép Lumus cài ứng dụng rồi quay lại để xác nhận. Bản cập nhật giữ nguyên phiên đăng nhập và dữ liệu. Bạn cũng có thể chạm Mở trang tải để tải thủ công tại lumus-app.vercel.app.\n\nGóp ý và báo lỗi trong Cài đặt gửi ghi chú, cách liên hệ (nếu có), phiên bản và tên máy tới nhà phát triển qua Google Forms. Chỉ gửi khi bạn chạm Gửi. Đừng dán mật khẩu hay mã đăng nhập.",
        "Mở Cài đặt", settings,
    ),
    Topic(
        "Câu hỏi thường gặp",
        "Thiếu bài tập? Kiểm tra bạn đã đăng nhập trang Courses trong Cài đặt, bỏ bộ lọc và tìm kiếm rồi kéo để làm mới.\n\nKhông thấy lời nhắc? Kiểm tra quyền thông báo của Android, chế độ nhắc trong Cài đặt thông báo và giờ yên lặng.\n\nChưa thấy ca thi? Chọn đúng lớp, xem mục Đã ẩn và đối chiếu lịch gốc.",
        "Mở Cài đặt", settings,
    ),
)

private val PRIVACY = listOf(
    "Máy lưu những gì?" to
        "Để bạn xem lại khi mất mạng, Lumus lưu tên môn, nội dung bài tập, hạn nộp, trạng thái nộp, lịch thi và tin trường. Mục Môn học chỉ tải tệp khi bạn chạm Tải về. Đăng xuất vẫn giữ các tệp này trên máy. Máy cũng lưu lựa chọn của bạn, hộp thông báo, việc cá nhân và tin đã lưu. Nếu bạn lấy dữ liệu từ Portal, máy lưu thời khoá biểu và lịch thi của bạn, cùng những thay đổi lịch đọc được từ tin diễn đàn và tin trường. Khóa học của bạn được suy ra từ mã số sinh viên trong tài khoản Courses và chỉ lưu năm khóa, không lưu mã số.\n\nTất cả nằm trong bộ nhớ riêng của ứng dụng, các ứng dụng khác không đọc được. Hãy khoá màn hình khi rời máy.",
    "Thông tin nào được gửi tới trường?" to
        "Lumus xử lý câu hỏi và ảnh bạn chọn trên máy. Máy lưu các đoạn yêu cầu bạn đã gắn vào bài và ghi nhớ gợi ý bạn bỏ qua. Việc đã lưu có thể đồng bộ với Google Calendar theo lựa chọn của bạn.\n\nKhi đồng bộ, Lumus gửi mã đăng nhập cho trang Courses bạn đã kết nối để lấy bài tập và tin diễn đàn. Ứng dụng tải lịch thi, tin công khai và PDF công khai (kế hoạch năm học, chương trình đào tạo và thời khoá biểu PDF cho Chương trình Đề án CNTT) từ trang của trường, ctda.hcmus.edu.vn hoặc Google Drive. Lumus tải danh mục ngành, mốc học kỳ và liên kết tài liệu công khai từ GitHub mỗi ngày. Máy tự đối chiếu với hồ sơ của bạn, không gửi ngành, khóa hay tài khoản lên GitHub. Khi bạn chạm Lấy từ Portal, bạn đăng nhập trang Portal HCMUS chính thức; trang đó đọc thời khoá biểu và lịch thi rồi chuyển về máy, Lumus không thấy mật khẩu (Portal CTĐA khoa CNTT chỉ lấy lịch học). Khi bạn chọn Nhắc tôi ở Tin trường, ứng dụng nhận dạng chữ trong tệp đính kèm ngay trên máy và chỉ lưu phần chữ cùng nguồn, không giữ PDF hay ảnh trang. Việc lọc tin và tìm nghỉ học, học bù, đổi phòng hay lịch vấn đáp đều diễn ra trên máy. Khi bạn xác nhận lưu nháp hoặc nộp bài, ứng dụng gửi nội dung và tệp đã duyệt tới Courses. Nếu bạn kết nối Google Calendar, chỉ các nhóm bạn đang bật (Lịch học, Lịch thi, Hạn nộp, Việc riêng) mới được đồng bộ trên lịch Lumus trong tài khoản Google của bạn; Lumus chỉ đọc và ghi sự kiện trên lịch Lumus.\n\nLời nhắc được kiểm tra nền kể cả khi bạn đóng ứng dụng.\n\nMỗi ngày một lần, Lumus hỏi GitHub xem có bản mới không. Yêu cầu này không gửi thông tin cá nhân và có thể tắt trong Cài đặt → Cập nhật → Tự kiểm tra bản mới. Khi bạn chạm Cập nhật ngay, Lumus tải tệp APK phù hợp với máy từ GitHub Releases, kiểm tra mã SHA-256 rồi mở trình cài đặt của Android để bạn xác nhận. Phiên đăng nhập và dữ liệu được giữ nguyên. Bạn cũng có thể tải thủ công tại lumus-app.vercel.app.\n\nChỉ khi bạn chạm Gửi trong Góp ý và báo lỗi, nội dung bạn nhập, cách liên hệ (nếu có), phiên bản ứng dụng và tên máy mới được gửi tới nhà phát triển qua Google Forms.",
    "Lumus có giữ mật khẩu của tôi không?" to
        "Không. Bạn đăng nhập trên trang của trường. Lumus chỉ lưu mã truy cập do Courses cấp, được mã hoá bằng khoá trong Android Keystore và cất trong bộ nhớ riêng của ứng dụng, để bạn không phải đăng nhập mỗi lần. Khi nộp bài FIT hoặc bài cần cam kết trực tiếp, Lumus dùng chung bộ lưu trữ Android WebView/CookieManager mặc định với cửa sổ Portal, chỉ đọc cookie đúng phạm vi máy chủ Courses và xác minh đúng tài khoản trước khi đọc biểu mẫu. Đăng xuất từng trang sẽ xoá cookie Courses của trang đó (báo nếu chưa xoá hết MoodleSession); đăng xuất tất cả hoặc xoá dữ liệu sẽ xoá toàn bộ cookie và dữ liệu WebView. Nếu máy được đặt lại, bạn chỉ cần đăng nhập lại.",
    "Làm sao xoá dữ liệu trên máy?" to
        "Chạm Đăng xuất trong Cài đặt → Courses để xoá mã đăng nhập của trang đó, dữ liệu học tập vẫn còn. Muốn xoá cả dữ liệu học tập, vào Cài đặt → Tài khoản và dữ liệu → Đăng xuất và xoá dữ liệu trên máy. Gỡ Lumus khỏi máy cũng xoá toàn bộ dữ liệu và dừng nhắc việc.\n\nBài đã nộp và tài khoản trên Courses vẫn còn. Nếu dùng máy chung, hãy đăng xuất khỏi trang trường trong trình duyệt.",
)

@Composable
fun IntroScreen(modifier: Modifier, model: LumusModel) {
    var page by rememberSaveable { mutableIntStateOf(0) }
    val reduced = LocalReducedMotion.current
    BackHandler(enabled = page > 0) { page-- }
    FadingColumn(modifier, verticalArrangement = Arrangement.Center) {
        Row(Modifier.fillMaxWidth().padding(bottom = 24.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SLIDES.indices.forEach { i ->
                val barColor by animateColorAsState(
                    targetValue = if (i <= page) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant,
                    animationSpec = tween(fadeDuration(Motion.MediumMs, reduced)),
                    label = "introProgress",
                )
                Box(
                    Modifier.weight(1f).height(4.dp).clip(CircleShape)
                        .background(barColor),
                )
            }
        }
        AnimatedContent(
            targetState = page,
            transitionSpec = { directionalSlideTransition(targetState.compareTo(initialState), reduced, 0.12f, Motion.MediumMs) },
            label = "introSlide",
        ) { activePage ->
            val (title, copy) = SLIDES[activePage]
            val logoProgress = remember(activePage) { Animatable(if (reduced || activePage != 0) 1f else 0f) }
            LaunchedEffect(activePage, reduced) {
                if (activePage == 0) {
                    if (reduced) {
                        logoProgress.snapTo(1f)
                    } else {
                        logoProgress.snapTo(0f)
                        logoProgress.animateTo(1f, tween(durationMillis = INTRO_LOGO_MS, easing = LinearEasing))
                    }
                }
            }
            Column {
                if (activePage == 0) {
                    Column(horizontalAlignment = Alignment.Start) {
                        LumusLogoMark(progress = { logoProgress.value }, size = 80.dp, showHalo = true)
                        Spacer(Modifier.height(12.dp))
                        Text(
                            "Lumus",
                            style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.graphicsLayer {
                                val st = logoStage(logoProgress.value)
                                alpha = st.wordmarkAlpha
                                translationY = st.wordmarkShift * 8.dp.toPx()
                            },
                        )
                    }
                } else {
                    Box(
                        Modifier.size(56.dp).clip(MaterialTheme.shapes.large).background(MaterialTheme.colorScheme.primaryContainer),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(icon("cap"), null, Modifier.size(28.dp), tint = MaterialTheme.colorScheme.primary)
                    }
                }
                Spacer(Modifier.height(16.dp))
                Column(
                    modifier = if (activePage == 0 && !reduced) {
                        Modifier.graphicsLayer {
                            val st = logoStage(logoProgress.value)
                            alpha = 0.25f + 0.75f * st.wordmarkAlpha
                            translationY = st.wordmarkShift * 10.dp.toPx()
                        }
                    } else {
                        Modifier
                    },
                ) {
                    Text(title, style = MaterialTheme.typography.headlineSmall)
                    Spacer(Modifier.height(8.dp))
                    Muted(copy)
                    Spacer(Modifier.height(24.dp))
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        if (activePage + 1 < SLIDES.size) {
                            LButton("Tiếp tục", { page++ }, Modifier.fillMaxWidth())
                            if (!model.sampling) LButton("Thử dữ liệu mẫu", { model.startSample() }, Modifier.fillMaxWidth(), kind = Kind.Tint)
                        } else {
                            LButton("Bắt đầu thiết lập", model::startTour, Modifier.fillMaxWidth())
                            if (!model.sampling) LButton("Thử dữ liệu mẫu", { model.startSample() }, Modifier.fillMaxWidth(), kind = Kind.Tint)
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                                LButton("Quay lại", { page-- }, kind = Kind.Quiet)
                                LButton("Bỏ qua hướng dẫn", model::finishIntro, kind = Kind.Quiet)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun TopicsScreen(modifier: Modifier, model: LumusModel) {
    FadingColumn(modifier) {
        SectionHeader("Chủ đề")
        Group {
            TOPICS.forEachIndexed { i, t ->
                if (i > 0) Hairline(start = Gutter)
                GroupRow(t.title, onClick = { model.go(GuideScreen.Article(i)) }, chevron = true)
            }
        }
    }
}

@Composable
fun ArticleScreen(index: Int, modifier: Modifier, model: LumusModel) {
    val t = TOPICS[index]
    FadingColumn(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(t.title, style = MaterialTheme.typography.titleLarge)
        Text(t.body, style = MaterialTheme.typography.bodyLarge)
        LButton(t.action, { t.open(model) }, Modifier.fillMaxWidth(), kind = Kind.Tint)
    }
}

@Composable
fun PrivacyScreen(modifier: Modifier) {
    FadingColumn(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((q, a) in PRIVACY) {
            SectionHeader(q)
            Text(a, style = MaterialTheme.typography.bodyLarge)
        }
    }
}

/** The "Trợ giúp" block at the end of Settings. */
@Composable
fun GuideSettings(model: LumusModel) {
    SectionHeader("Trợ giúp")
    Group {
        GroupRow("Hướng dẫn sử dụng", "Cách dùng từng tab", onClick = { model.go(GuideScreen.Topics) }, leading = { Icon(icon("book"), null) }, chevron = true)
        Hairline(start = Gutter)
        GroupRow("Quyền riêng tư và dữ liệu", "Máy lưu gì và gửi gì đi", onClick = { model.go(GuideScreen.Privacy) }, leading = { Icon(icon("shield"), null) }, chevron = true)
        Hairline(start = Gutter)
        GroupRow("Hướng dẫn từng bước", "Làm nổi từng khu vực của ứng dụng", onClick = model::startTour, leading = { Icon(icon("cap"), null) }, chevron = true)
        Hairline(start = Gutter)
        if (!model.sampling) {
            GroupRow("Thử dữ liệu mẫu", "Xem ứng dụng với dữ liệu giả, không đăng nhập", onClick = { model.startSample() }, leading = { Icon(icon("eye"), null) }, chevron = true)
            Hairline(start = Gutter)
        }
        GroupRow("Xem lại giới thiệu", onClick = { model.go(GuideScreen.Intro) }, leading = { Icon(icon("today"), null) }, chevron = true)
    }
}

fun guideTitle(s: GuideScreen) = when (s) {
    GuideScreen.Intro -> "Giới thiệu"
    GuideScreen.Topics -> "Hướng dẫn sử dụng"
    GuideScreen.Privacy -> "Quyền riêng tư và dữ liệu"
    is GuideScreen.Article -> "Hướng dẫn"
}

@Composable
fun GuideContent(s: GuideScreen, modifier: Modifier, model: LumusModel) = when (s) {
    GuideScreen.Intro -> IntroScreen(modifier, model)
    GuideScreen.Topics -> TopicsScreen(modifier, model)
    GuideScreen.Privacy -> PrivacyScreen(modifier)
    is GuideScreen.Article -> ArticleScreen(s.index, modifier, model)
}
