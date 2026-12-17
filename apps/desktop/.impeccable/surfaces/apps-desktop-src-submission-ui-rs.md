---
version: 1
slug: "apps-desktop-src-submission-ui-rs"
primary_target: "apps/desktop/src/submission_ui.rs"
related_targets: []
---

# Nộp trên Courses (submission_ui.rs, Phase::Web). Mode: Operate

## Direction contract
THESIS: Một thẻ nhắc ngắn trong lúc sinh viên làm bài ở trình duyệt, không phải trang hướng dẫn. Người dùng uỷ quyền chọn (phương án C).
OWN-WORLD: Theme Lumus sẵn có: Geist, nền paper, viền line bo 16 như Chi tiết bài, nhấn blue.
STORY: Bài cá nhân hoặc nhóm mở thẳng trình duyệt, không qua màn này. Thẻ chỉ dành cho yêu cầu từ AI và bài chỉ cần cam kết: mở biểu mẫu, làm ở đó, quay lại bấm kiểm tra.
FIRST VIEWPORT: Thanh trên. Thẻ tối đa 560px giữa màn: môn, tên, hạn và trạng thái, một đường kẻ, một câu hướng dẫn, cam kết thu gọn, hai nút ở góc phải thẻ.
FORM: Thẻ gọn, thứ 6 trong danh sách; seed:890662ea9f60750a
FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
