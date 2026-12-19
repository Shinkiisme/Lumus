---
version: 1
slug: "site-index-html"
primary_target: "site/index.html"
related_targets: ["site/privacy/index.html","site/terms/index.html"]
---

# Website Lumus, trang chủ (site/index.html). Mode: Persuade

Scope: trang chủ tiếng Việt; /privacy và /terms song ngữ dùng chung hệ thống, mode Read.
Audience: sinh viên HCMUS cân nhắc tải app; người duyệt Google OAuth đọc Privacy/Terms.
Action: tải bản cài đúng hệ điều hành (GitHub Releases).
Proof: ảnh chụp Lumus trên máy tính và Android v0.2.1 trong site/assets/app/, ghi rõ dữ liệu mẫu.
Constraints: HTML/CSS tĩnh trên Vercel, không theo dõi, không phông từ máy chủ ngoài. Góp ý qua biểu mẫu liên kết ở cuối trang.

## Direction contract
THESIS: Sinh viên thấy ngay bài cần nộp, phòng học và lịch thi trong giao diện Lumus thật.
OWN-WORLD: Dùng logo Prism, nền xanh Lumus, chữ Geist và ảnh chụp ứng dụng với dữ liệu mẫu. Không dùng ảnh tạo bằng AI, tranh trang trí hay khung máy giả.
STORY: Xem Lab 05 và bài SQL trên cả hai thiết bị, thử nhắc hạn cho từng bài, đổi lịch học bù, xem video theo từng phần và tải bản phù hợp.
FIRST VIEWPORT: Bên trái là hai câu hỏi về lịch học và bài cần nộp, dòng đầu màu mực, dòng sau màu xanh. Bên phải là mô tả ngắn, nút tải và video. Sáu mục nằm trên ảnh Hôm nay. Trên 960px, ảnh máy tính và Android nằm cạnh nhau. Từ 561px đến 960px ưu tiên máy tính, từ 560px trở xuống ưu tiên Android.
FORM: Bảng lịch cá nhân, lựa chọn thứ ba. Chọn mục nào thì màn hình app và diễn giải đổi theo mục đó. seed:aa6da8a6aec8ce53
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
