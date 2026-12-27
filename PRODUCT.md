# Product

<!-- impeccable:product-schema 1 -->

## Platform

web (this record covers the public website in `site/`; the desktop app in `apps/desktop` is native Rust/Iced and the Android app in `apps/android` uses Kotlin/Compose + Rust UniFFI)

## Stack

Website: static HTML/CSS, no build step, served by Vercel from `site/`. Chosen by the user.

## Users

Sinh viên HCMUS học trên Courses (FIT, HCMUS, CTĐA). Họ có nhiều môn, deadline rải trên nhiều trang Courses, lịch thi và tin trường nằm ở nơi khác, và hay lỡ hạn hoặc tin nghỉ học, đổi phòng. Website phục vụ hai nhóm: sinh viên đang cân nhắc tải app, và người duyệt của Google đọc Privacy/Terms khi xác minh OAuth.

## Product Purpose

Lumus là ứng dụng miễn phí trên máy tính (Windows, macOS, Linux) và Android, gom deadline, lịch thi, thời khoá biểu và tin trường HCMUS vào một chỗ, nhắc đúng lúc, cho nộp bài ngay trong ứng dụng. Thành công: sinh viên không lỡ hạn và không phải mở năm trang web mỗi ngày.

## Positioning

Làm riêng cho HCMUS: đọc trực tiếp Courses FIT/HCMUS/CTĐA, Portal HCMUS (cùng PDF thời khoá biểu, lịch thi chi tiết và kế hoạch năm học trên `ctda.hcmus.edu.vn` cho Chương trình Đề án CNTT) và tin trường, hiểu nghỉ học, học bù, đổi phòng, gia hạn từ tin đăng. Mọi xử lý nằm trên máy người dùng, không có máy chủ trung gian.

## Operating Context

App chạy trực tiếp trên thiết bị của sinh viên, đăng nhập Courses qua trình duyệt, mã lưu trong kho khóa bảo mật của hệ điều hành (Credential Manager, Keychain, Secret Service, Android Keystore). Thông báo hệ thống nhắc hạn kể cả khi đóng ứng dụng. Tải bản cài và APK từ GitHub Releases.

## Capabilities and Constraints

- **Hỏi Lumus** dùng dữ liệu đã lưu trên máy. Thử hỏi “Có tin học phí tuần này?” rồi nhắn tiếp “Còn tuần trước?”. Để giới hạn nguồn, hỏi “Hộp thư có tin học phí nào?”. Lumus tìm thông báo, không xác nhận số tiền còn nợ hay trạng thái thanh toán. Có thể lọc theo ngày đăng, hỏi tiếp và chọn kết quả theo số.

- Hỏi Lumus, Quét ảnh và văn bản, gợi ý việc từ thông báo, đề xuất đổi lịch và kiểm tra yêu cầu bài nộp có sẵn trên Desktop và Android. Lõi Rust nhúng gói mô hình Edge AI (~5,48 MiB) kiểm tra bằng SHA-256, luôn bật và tự lùi về quy tắc nếu gặp lỗi. Ảnh do người dùng chọn được nhận dạng tại thiết bị. Không có dữ liệu câu hỏi hay ảnh nào rời khỏi máy, và các thao tác này độc lập với MCP.

- Hôm nay, Deadline, Lịch tuần/tháng, Lịch thi, Tin trường, Môn học và tài liệu, Nộp bài, Nhắc hạn, Portal HCMUS (riêng Chương trình Đề án khoa CNTT lấy lịch học từ Portal CTĐA và đối chiếu PDF của khoa), Google Calendar (đồng bộ hai chiều trong lịch Lumus kèm công tắc từng loại sự kiện), Kết nối AI qua MCP (mặc định tắt, chỉ trên máy tính), Góp ý.
- Google Classroom là nguồn chỉ đọc tuỳ chọn sau khi chọn khoa và chương trình. Mỗi máy theo dõi một tài khoản, tự nhận diện kỳ và cho phép chọn từng lớp. Môn học hiển thị cả bài không hạn. Bài có hạn dùng chung danh sách và mốc nhắc của Lumus. Người dùng nộp bài trên Classroom. Các hạn này không xuất sang Google Calendar.
- Cả hai nền tảng yêu cầu chọn ít nhất một nhóm trước khi kết nối hoặc đồng bộ Google Calendar. Google Calendar xác minh tài khoản, đọc danh sách lịch và quản lý sự kiện trong lịch do ứng dụng tạo. Chỉ tải sự kiện từ lịch Lumus đã liên kết. Android dùng Dịch vụ Google Play, desktop lưu mã làm mới trong kho khoá hệ điều hành.
- Không có máy chủ Lumus, không phân tích, không quảng cáo. Góp ý đi qua Google Forms khi người dùng bấm Gửi. Kiểm tra bản mới là yêu cầu công khai tới GitHub.
- Giấy phép Apache 2.0, tác giả Shinkii. Không phải sản phẩm chính thức của HCMUS.
- Bộ cài máy tính chưa ký số (SmartScreen, Gatekeeper sẽ cảnh báo); bản Android phát hành trực tiếp dạng APK (chưa lên Google Play).

## Brand Commitments

- Tên Lumus, logo Prism `apps/desktop/assets/logo.svg` gồm ba dải trắng và xanh nhạt trên nền xanh chuyển sắc.
- Giọng: tiếng Việt, câu ngắn, nói thẳng việc người dùng làm, không quảng cáo thổi phồng.
- Trang chủ tiếng Việt. Privacy và Terms song ngữ Việt/Anh.
- Liên hệ công khai duy nhất: GitHub Issues `https://github.com/Shinkiisme/Lumus/issues`. Không công khai email.

## Evidence on Hand

- Ảnh chụp app với dữ liệu mẫu trong `docs/` (today, home-light, done, settings, planner, detail, subjects, subject, notifications, inbox, guide, guide-article, guide-article-dark, mcp, submit-compose, submit-review, welcome; Android: android-today, android-week, android-deadline, android-done, android-inbox, android-settings, android-exams, android-subjects).
- Link tải: `https://github.com/Shinkiisme/Lumus/releases/latest/download/` + `Lumus-Setup.exe`, `Lumus-macOS.dmg`, `Lumus-Linux-x86_64.tar.gz` và `https://github.com/Shinkiisme/Lumus/releases/download/android-v0.9.1/lumus-android-0.9.1-arm64-v8a.apk`.
- Không có số người dùng, đánh giá hay lời chứng thực. Không được bịa.

## Product Principles

1. Dữ liệu ở trên máy người dùng; nói rõ cái gì rời máy và khi nào.
2. Nhắc đúng việc, đúng lúc, không ồn.
3. Người dùng quyết định: AI chỉ chuẩn bị, nộp bài cần xác nhận.
4. Nói thật về giới hạn (bộ cài chưa ký, OCR có thể sai).
