# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

HTML, CSS và JavaScript tĩnh trong `site/`, phục vụ qua Vercel. Không cần bước dựng. Bản máy tính dùng Rust và Iced. Bản Android dùng Kotlin, Compose và Rust qua UniFFI.

## Users

Sinh viên HCMUS học trên Courses (FIT, HCMUS, CTĐA). Họ có nhiều môn, deadline rải trên nhiều trang Courses, lịch thi và tin trường nằm ở nơi khác, và hay lỡ hạn hoặc tin nghỉ học, đổi phòng. Trang web giúp sinh viên quyết định có tải ứng dụng hay không. Google đọc chính sách quyền riêng tư và điều khoản khi xác minh OAuth.

## Product Purpose

Lumus là ứng dụng miễn phí trên máy tính (Windows, macOS, Linux) và Android, gom deadline, lịch thi, thời khoá biểu, tài liệu và tin trường HCMUS. Trang chủ giúp sinh viên thử một ngày học, tìm bản cài và hiểu dữ liệu đi đâu.

## Positioning

Lumus đọc trực tiếp Courses FIT/HCMUS/CTĐA, Portal HCMUS (cùng PDF thời khoá biểu, lịch thi chi tiết và kế hoạch năm học trên `ctda.hcmus.edu.vn` cho Chương trình Đề án CNTT) và tin trường, hiểu nghỉ học, học bù, đổi phòng, gia hạn từ tin đăng. Ứng dụng kết nối trực tiếp đến các nguồn, không có máy chủ Lumus.

## Operating Context

Lumus chạy trực tiếp trên thiết bị của sinh viên, đăng nhập Courses qua trình duyệt, mã lưu trong kho bảo mật của hệ điều hành (Credential Manager, Keychain, Secret Service, Android Keystore). Trên Linux không có kho mật khẩu, mã Courses nằm trong tệp riêng của người dùng. Thông báo hệ thống nhắc hạn kể cả khi đóng ứng dụng. Tải bản cài và APK từ GitHub Releases.

## Capabilities and Constraints

- Trên Hôm nay, xem giờ và phòng học kế tiếp, bài cần nộp, ca thi gần nhất và lịch ngày mai. Đóm đứng trên vạch giờ, ăn dấu tích, có thể tắt. Dấu tích chỉ lưu trên máy. Nộp bài cần xác nhận.
- Hạn tìm thấy trong thông báo, bài đăng hoặc PDF chỉ là gợi ý cho tới khi sinh viên xác nhận. Lịch học có thể tự cập nhật theo tuỳ chọn, có nguồn và thao tác hoàn tác.
- Sửa buổi học, ca thi và mốc deadline của riêng mình bằng tay, hoặc bằng một câu gõ hay nói trong Hỏi Lumus. Luôn có bước chọn hoặc đồng ý và hoàn tác. Thay đổi chỉ nằm trên máy, không gửi cho trường. Bộ đọc câu lệnh nằm sẵn trong bản cài.
- Thông báo chung của trường và khoa về nghỉ học, đổi phòng, dời buổi, học trực tuyến, đổi lịch thi được gộp thành một thẻ chờ xác nhận.
- Trên máy tính (trừ bản Flatpak), lịch tuần có thể nằm trên màn hình nền khi cửa sổ chính đã đóng.
- Tin trường chia theo chủ đề, có tiêu đề ngắn, đưa tin sắp hết hạn lên đầu và mở được cả bài kèm bảng.
- Điện thoại có dáng riêng: thanh dưới và công tắc nằm trên một sợi dây có đốm sáng, ngày được chọn trên lịch tháng.
- Khi tác vụ nền chạy, tài liệu và liên kết được kiểm tra khoảng 30 phút một lần. Lần đầu chỉ ghi nhận. Từ lần sau, thông báo Tài liệu mới đưa đến môn, nơi các mục Mới hoặc Đã cập nhật đứng đầu từng phần.

- **Hỏi Lumus** dùng dữ liệu đã lưu trên máy. Thử hỏi “Có tin học phí tuần này?” rồi nhắn tiếp “Còn tuần trước?”. Để giới hạn nguồn, hỏi “Thông báo có tin học phí nào?”. Lumus tìm thông báo, không xác nhận số tiền còn nợ hay trạng thái thanh toán. Có thể lọc theo ngày đăng, hỏi tiếp và chọn kết quả theo số. Có thể nói thay vì gõ ở ô tìm kiếm và ô chat, giọng nói được nhận dạng tại thiết bị sau khi người dùng đồng ý tải bộ nghe (37 MB).

- Hỏi Lumus, Quét ảnh và văn bản, gợi ý việc từ thông báo, đề xuất đổi lịch và kiểm tra yêu cầu bài nộp có sẵn trên Desktop và Android. Lõi Rust nhúng gói mô hình Edge AI (~5,48 MiB) kiểm tra bằng SHA-256, mặc định bật và tự lùi về quy tắc nếu gặp lỗi. Ảnh do người dùng chọn được nhận dạng tại thiết bị. Không có dữ liệu câu hỏi hay ảnh nào rời khỏi máy, và các thao tác này độc lập với MCP.

- Hôm nay, Deadline, Lịch tuần/tháng, Lịch thi, Tin trường, Môn học và tài liệu, Nộp bài, Nhắc hạn, Portal HCMUS (riêng Chương trình Đề án khoa CNTT lấy lịch học từ Portal CTĐA và đối chiếu PDF của khoa), Google Calendar (đồng bộ hai chiều trong lịch Lumus kèm công tắc từng loại sự kiện), Kết nối AI qua MCP (mặc định tắt, chỉ trên máy tính), Góp ý.
- Google Classroom là nguồn chỉ đọc tuỳ chọn sau khi chọn khoa và chương trình. Mỗi máy theo dõi một tài khoản, tự nhận diện kỳ và cho phép chọn từng lớp. Quyền đọc tài liệu và bài đăng là tuỳ chọn. Tài liệu, bài đăng và tệp đính kèm mở trong trình duyệt. Môn học hiển thị cả bài không hạn. Bài có hạn dùng chung danh sách và mốc nhắc của Lumus. Người dùng nộp bài trên Classroom. Các hạn này không xuất sang Google Calendar.
- Cả hai nền tảng yêu cầu chọn ít nhất một nhóm trước khi kết nối hoặc đồng bộ Google Calendar. Google Calendar xác minh tài khoản, đọc danh sách lịch và quản lý sự kiện trong lịch do ứng dụng tạo. Chỉ tải sự kiện từ lịch Lumus đã liên kết. Android dùng Dịch vụ Google Play, desktop lưu mã làm mới trong kho khoá hệ điều hành.
- Không có máy chủ Lumus, không phân tích, không quảng cáo. Góp ý đi qua Google Forms khi người dùng bấm Gửi. Kiểm tra bản mới là yêu cầu công khai tới GitHub.
- Giấy phép Apache 2.0, tác giả Shinkii. Không phải sản phẩm chính thức của HCMUS.
- Bộ cài Windows và macOS chưa ký số nên SmartScreen hoặc Gatekeeper có thể cảnh báo. Bản Android phát hành trực tiếp dạng APK (chưa lên Google Play).

## Brand Commitments

- Tên Lumus, logo Prism `apps/desktop/assets/logo.svg` gồm ba dải trắng và xanh nhạt trên nền xanh chuyển sắc.
- Viết tiếng Việt, câu ngắn, nói thẳng việc người dùng làm, không quảng cáo thổi phồng.
- Trang chủ tiếng Việt. Privacy và Terms song ngữ Việt/Anh.
- Liên hệ qua Góp ý và báo lỗi hoặc GitHub Issues `https://github.com/Shinkiisme/Lumus/issues`. Không công khai email.

## Evidence on Hand

- Ảnh máy tính và Android trong `docs/` dùng chung dữ liệu mẫu. Bản WebP cho trang chủ nằm trong `site/assets/app/`.
- Bản cài nằm ở `https://github.com/Shinkiisme/Lumus/releases/latest/download/` + `Lumus-Setup.exe`, `Lumus-macOS.dmg`, `Lumus-Linux-x86_64.tar.gz` và `https://github.com/Shinkiisme/Lumus/releases/download/android-v0.12.0/lumus-android-0.12.0-arm64-v8a.apk`.
- Không có số người dùng, đánh giá hay lời chứng thực. Không được bịa.

## Product Principles

1. Nói rõ dữ liệu nào ở trên máy, dữ liệu nào được gửi đi và khi nào.
2. Nhắc đúng việc, đúng lúc, không ồn.
3. Người dùng kiểm tra gợi ý và xác nhận trước khi gửi bài.
4. Nói thật về giới hạn (bộ cài chưa ký, OCR có thể sai).
