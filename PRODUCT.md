# Product

<!-- impeccable:product-schema 1 -->

## Platform

web (this record covers the public website in `site/`; the desktop app in `apps/desktop` is native Rust/Iced)

## Stack

Website: static HTML/CSS, no build step, served by Vercel from `site/`. Chosen by the user.

## Users

Sinh viên HCMUS học trên Courses (FIT, HCMUS, CTĐA). Họ có nhiều môn, deadline rải trên nhiều trang Courses, lịch thi và tin trường nằm ở nơi khác, và hay lỡ hạn hoặc tin nghỉ học, đổi phòng. Website phục vụ hai nhóm: sinh viên đang cân nhắc tải app, và người duyệt của Google đọc Privacy/Terms khi xác minh OAuth.

## Product Purpose

CourseFlow là ứng dụng desktop (Windows, macOS, Linux) gom deadline, lịch thi, thời khoá biểu và tin trường HCMUS vào một cửa sổ, nhắc đúng lúc, cho nộp bài ngay trong app. Thành công: sinh viên không lỡ hạn và không phải mở năm trang web mỗi ngày.

## Positioning

Làm riêng cho HCMUS: đọc trực tiếp Courses FIT/HCMUS/CTĐA, Portal HCMUS và tin trường, hiểu nghỉ học, học bù, đổi phòng, gia hạn từ tin đăng. Mọi xử lý nằm trên máy người dùng, không có máy chủ trung gian.

## Operating Context

App chạy trên máy sinh viên, đăng nhập Courses qua trình duyệt, mã lưu trong kho khóa của hệ điều hành. Thông báo hệ thống nhắc hạn kể cả khi đóng cửa sổ. Tải bản cài từ GitHub Releases.

## Capabilities and Constraints

- Hôm nay, Deadline, Lịch tuần/tháng, Lịch thi, Tin trường, Môn học và tài liệu, Nộp bài, Nhắc hạn, Portal HCMUS, Google Calendar (một chiều), Kết nối AI qua MCP (mặc định tắt), Góp ý.
- Google Calendar dùng duy nhất scope `https://www.googleapis.com/auth/calendar.app.created`: chỉ tạo và sửa lịch do CourseFlow tạo, không đọc lịch khác. Gửi lên Google: tên môn, giờ, phòng, tên bài, tên việc cá nhân. Refresh token nằm trong kho khóa hệ điều hành.
- Không có máy chủ CourseFlow, không phân tích, không quảng cáo. Góp ý đi qua Google Forms khi người dùng bấm Gửi. Kiểm tra bản mới là yêu cầu công khai tới GitHub.
- Giấy phép Apache 2.0, tác giả Shinkii. Không phải sản phẩm chính thức của HCMUS.
- Bộ cài chưa ký số (SmartScreen, Gatekeeper sẽ cảnh báo).

## Brand Commitments

- Tên CourseFlow, logo `apps/desktop/assets/logo.svg` (ô xanh `#1d5fbf`, nét chữ C trắng, nét xanh nhạt, chấm vàng `#ffbf57`).
- Giọng: tiếng Việt, câu ngắn, nói thẳng việc người dùng làm, không quảng cáo thổi phồng.
- Trang chủ tiếng Việt. Privacy và Terms song ngữ Việt/Anh.
- Liên hệ công khai duy nhất: GitHub Issues `https://github.com/Shinkiisme/courseflow/issues`. Không công khai email.

## Evidence on Hand

- Ảnh chụp app với dữ liệu mẫu trong `docs/` (today, home-light, planner, detail, subjects, subject, notifications, inbox, guide, mcp, submit-compose, submit-review, welcome).
- Link tải: `https://github.com/Shinkiisme/courseflow/releases/latest/download/` + `CourseFlow-Setup.exe`, `CourseFlow-macOS.dmg`, `CourseFlow-Linux-x86_64.tar.gz`.
- Không có số người dùng, đánh giá hay lời chứng thực. Không được bịa.

## Product Principles

1. Dữ liệu ở trên máy người dùng; nói rõ cái gì rời máy và khi nào.
2. Nhắc đúng việc, đúng lúc, không ồn.
3. Người dùng quyết định: AI chỉ chuẩn bị, nộp bài cần xác nhận.
4. Nói thật về giới hạn (bộ cài chưa ký, OCR có thể sai).
