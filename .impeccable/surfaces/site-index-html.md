---
version: 1
slug: "site-index-html"
primary_target: "site/index.html"
related_targets: ["site/privacy/index.html","site/terms/index.html"]
---

# Website CourseFlow, trang chủ (site/index.html). Mode: Persuade

Scope: trang chủ tiếng Việt; /privacy và /terms song ngữ dùng chung hệ thống, mode Read.
Audience: sinh viên HCMUS cân nhắc tải app; người duyệt Google OAuth đọc Privacy/Terms.
Action: tải bản cài đúng hệ điều hành (GitHub Releases).
Proof: ảnh app thật trong docs/ (dữ liệu mẫu, ghi rõ).
Constraints: HTML/CSS tĩnh trên Vercel, không theo dõi, không phông từ máy chủ ngoài. Liên hệ chỉ qua GitHub Issues.

## Direction contract
THESIS: Website là cửa sổ CourseFlow. Thanh trên của trang chính là thanh tab của app, nên người xem học cách dùng app ngay khi điều hướng. Không dùng hero chia đôi hay lưới thẻ tính năng.
OWN-WORLD: Thế giới của app: nền trắng, mực #161719, xanh #1d5fbf, nền nhấn #eaf3ff, đường kẻ #e6e7ea, chấm vàng #ffbf57 lấy từ logo. Phông Geist tự host, bo góc 16, tab đang chọn có nền xám nhạt và gạch chân xanh như trong app.
STORY: Năm trang (Courses FIT, HCMUS, CTĐA, Portal, tin trường) gộp vào một cửa sổ. Người xem lần lượt đi qua Hôm nay, Deadline, Lịch thi, Tin trường, Môn học bằng ảnh app thật, tin rằng dữ liệu nằm trên máy mình, rồi tải app.
FIRST VIEWPORT: Thanh trên cao 76px: logo, năm tab, nút "Tải cho Windows" (người dùng chọn Windows làm mặc định). Tiêu đề 84px "Bạn lo học, CourseFlow lo nhớ." (người dùng chọn thay câu cũ) kèm một câu phụ và các link tải cho hệ khác. Cửa sổ app có khung bo góc và bóng mềm, rộng gần hết trang, chứa ảnh Hôm nay thật, mép dưới bị cắt ở cuối màn hình. Tương tác đặc trưng: bấm tab thì ảnh trong cửa sổ chuyển cảnh và gạch chân trượt sang tab mới. Khi cuộn, mỗi phần ứng với một tab và tab trên cùng tự sáng theo.
FORM: Trang là cửa sổ app, thứ 5 trong danh sách; seed:e010f784105e79ae
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
