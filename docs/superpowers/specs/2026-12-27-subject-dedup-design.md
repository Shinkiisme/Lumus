# Chống trùng và gộp môn học trên Lumus desktop và Android

## Phạm vi và mục tiêu

Trong tab **Môn học** trên cả desktop và Android, Lumus gộp các mục thuộc cùng một môn học trong cùng một học kỳ thành một môn duy nhất, bao gồm cả các lớp trùng giữa nhiều khoá hoặc nhiều trang Courses (ví dụ Lý thuyết + Thực hành, FIT + HCMUS) và giữa Courses với Google Classroom. Mục tiêu là giảm trùng lặp khi xem tài liệu, giảng viên và bài tập của môn mà vẫn bảo toàn dữ liệu gốc.

- Không gộp các môn ở khác học kỳ (ví dụ học lại hoặc học cải thiện).
- Không gộp ở **Hôm nay**, **Deadline**, **Lịch** hay khi xuất **Google Calendar**; hạn nộp ở các nền tảng khác nhau giữ độc lập để tránh bỏ sót bài cần nộp.
- Không sửa đổi lớp trên Courses hay Google Classroom.
- Không di chuyển thư mục tệp đã tải trên máy (`materials/<site>/<owner>/<course_id>/`).

## Quy tắc nhận diện trùng

Mỗi nguồn có định danh ổn định: `moodle:<site_key>:<course_id>` cho khoá Courses và `classroom:<class_id>` cho lớp Google Classroom. Lumus chỉ xét gộp các nguồn trong cùng học kỳ `Option<Term>`.

### Tự gộp chặt

1. **Trích mã môn:** tìm mã môn chuẩn hợp lệ theo `exams::valid` (ví dụ `CSC10007`, `MTH00051`, `CS412`) từ `shortname` hoặc tên khoá Courses, và từ tên hoặc phân lớp Classroom.
2. **Khi cả hai nguồn đều có mã môn hợp lệ:** chỉ tự gộp khi cùng mã môn. Nếu khác mã môn, không bao giờ tự gộp kể cả khi tên chuẩn hoá giống nhau.
3. **Khi ít nhất một nguồn không có mã môn (thường gặp trên Classroom):** chuẩn hoá tên bằng cách chuyển chữ thường, bỏ dấu tiếng Việt, bỏ mã học kỳ (`CQ2627HK1`, `NH2526`, `HK1`, `25-26`...), mã lớp (`24CTT1`, `CNTN2024`, `Nhóm 1`, `Ca 2`...), nhãn phân hệ tách biệt (`LT`, `TH`, `TN`, `BT`, `Lý thuyết`, `Thực hành`, `Thí nghiệm`) và mã môn ở đầu hoặc cuối nếu có. Giữ nguyên số và ký tự phân biệt môn (`Giải tích 1` khác `Giải tích 2`, `Tiếng Anh 1` khác `Tiếng Anh 2`). Chỉ tự gộp khi tên chuẩn hoá khác rỗng và trùng khớp hoàn toàn.
4. **Lớp Google Classroom:** chỉ các lớp đang theo dõi (`follow = true`) mới tham gia gom nhóm ở học kỳ hiện tại. Không tự gộp lớp Classroom có mã học kỳ rõ ràng khác học kỳ hiện tại vào môn Courses của kỳ hiện tại. Khi một lớp bị tắt, được lưu trữ trên Google hoặc bị ngắt kết nối, lớp đó tự rút khỏi nhóm mà không làm mất môn Courses.

### Gộp và tách thủ công

Người dùng có thể **Gộp với môn khác cùng kỳ** hoặc **Tách nguồn** ngay trong chi tiết môn. Tuỳ chỉnh được lưu cục bộ trên từng máy tại `subject-merges.json` trong thư mục dữ liệu ứng dụng (không chứa thông tin đăng nhập).

- Thứ tự ưu tiên: **Tách thủ công** (ngăn tự gộp lại nguồn đã tách) > **Gộp thủ công** (ghép trong cùng học kỳ, ghi đè quyết định tách trước đó giữa hai bên) > **Tự gộp chặt**.
- Các quy tắc liên quan tới Classroom được tự động dọn khi ngắt kết nối Classroom. Các quy tắc liên quan tới một trang Courses được dọn khi đăng xuất trang đó hoặc đăng xuất tất cả. Khi xoá toàn bộ dữ liệu trên máy, `subject-merges.json` bị xoá.

## Gộp nội dung và giao diện chi tiết

### Danh sách Môn học

Mỗi nhóm hiển thị thành một thẻ duy nhất gồm:

- Tên chuẩn của môn (ưu tiên tên đầy đủ Courses sạch gọn; nếu chỉ có Classroom thì dùng tên lớp Classroom).
- Mã môn (nếu có).
- Nhãn nguồn (ví dụ `FIT · Classroom`, `FIT (2 lớp)`, `FIT · HCMUS`).
- Huy hiệu `Đã kết thúc` nếu môn đã được đánh dấu kết thúc.
- Tổng số tệp đã tải về máy và số bài tập Classroom (nếu có).

Lớp Classroom đứng độc lập vẫn dùng chung màn hình chi tiết môn để xem bài tập và có thể gộp thủ công với một môn Courses cùng kỳ.

### Chi tiết môn

- **Mở nguồn:** giữ nút mở trực tiếp tới từng nguồn. Khi có từ hai khoá Courses cùng một trang (ví dụ LT và TH trên FIT), hiển thị nhãn ngắn để phân biệt từng khoá. Với Classroom, chỉ hiển thị nút mở lớp hoặc mở bài khi có liên kết trực tiếp hợp lệ trên `classroom.google.com` (ẩn nếu chỉ là URL gốc hoặc trống).
- **Giảng viên:** tải và gộp từ tất cả khoá Courses trong nhóm, chống trùng theo email không phân biệt hoa thường hoặc theo tên chuẩn hoá; ưu tiên giữ bản có email.
- **Bài tập Classroom:** hiển thị trực tiếp trong chi tiết môn với tên bài, trạng thái (`Chưa nộp`, `Đã nộp`, `Đã trả bài`, `Đã huỷ nộp`, `Chưa rõ trạng thái`), hạn nộp theo giờ địa phương hoặc `Không có hạn`, và nút mở thẳng trên Classroom khi có liên kết trực tiếp.
- **Tài liệu và liên kết:** tải từ mọi khoá Courses trong nhóm. Nếu một nguồn lỗi mạng, vẫn hiển thị phần đã tải từ nguồn còn lại và bài Classroom kèm thông báo lỗi từng phần. Gộp các mục (section) có tên chuẩn hoá giống nhau; chống trùng tệp cùng `(tên chuẩn hoá, dung lượng)` và ưu tiên giữ bản đã tải về máy; chống trùng liên kết theo URL chuẩn hoá. Khi nhóm có từ hai khoá Courses trở lên, gắn nhãn nguồn nhỏ trên từng mục để phân biệt bản gốc.
- **Tải, mở, xoá tệp và dọn kỳ cũ:** mỗi tài liệu luôn giữ tham chiếu tới khoá Courses gốc để tải, mở và xoá đúng thư mục đĩa. Quản lý dung lượng và quy trình dọn tài liệu kỳ cũ tiếp tục hoạt động trên từng bản tệp gốc.
- **Đánh dấu đã kết thúc:** áp dụng đồng bộ cho các nguồn Courses trong nhóm (ưu tiên khoá `(term, code)` chung nếu có; nếu không thì đồng bộ theo danh sách `end_key` của các thành viên trong nhóm).

## Kiến trúc dùng chung và kiểm thử

Đặt bộ chuẩn hoá tên/mã môn, thuật toán gom nhóm, lưu và dọn `subject-merges.json`, cùng logic gộp chi tiết (giảng viên, tài liệu, liên kết, bài tập Classroom) trong mô-đun Rust dùng chung của `subjects` để desktop và lõi Android biên dịch cùng một mã. Trên Android, cập nhật kiểu dữ liệu UniFFI (`SubjectInfo`, `SubjectDetail`, và các hàm gộp/tách thủ công) để `SubjectsTab` và `SubjectScreen` hiển thị thống nhất mà không nhân đôi quy tắc trong Kotlin.

Kiểm thử bắt buộc cho cả desktop và lõi Android:

- Gộp lớp LT và TH cùng mã trên cùng một trang Courses.
- Gộp hai lớp cùng mã giữa FIT và HCMUS.
- Gộp Courses và Classroom khớp mã môn hoặc khớp tên sau chuẩn hoá.
- Không tự gộp khi khác mã môn hợp lệ, kể cả khi tên chuẩn hoá trùng nhau.
- Không gộp `Giải tích 1` với `Giải tích 2`, hoặc các môn ở khác học kỳ.
- Không tự gộp lớp Classroom có mã học kỳ khác học kỳ hiện tại vào môn Courses của kỳ hiện tại.
- Gộp thủ công lớp Classroom đặt tên viết tắt vào môn Courses; tách thủ công vẫn giữ nguyên sau khi tải lại.
- Tắt hoặc ngắt Classroom rút sạch nguồn khỏi nhóm mà không làm mất môn Courses.
- Chống trùng giảng viên (ưu tiên bản có email), tài liệu (ưu tiên bản đã tải) và liên kết (theo URL chuẩn hoá).
- Một nguồn Courses lỗi mạng vẫn hiển thị tài liệu của nguồn còn lại và bài Classroom cùng thông báo lỗi từng phần.
- Tải, mở và xoá tệp luôn thao tác đúng khoá Courses gốc trên đĩa.
