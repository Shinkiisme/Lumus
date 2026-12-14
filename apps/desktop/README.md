# CourseFlow Desktop

CourseFlow dùng Rust stable và Iced. Bản Windows có [bộ cài trong GitHub Actions](https://github.com/Shinkiisme/courseflow/actions/workflows/windows.yml?query=branch%3Amain). Trên Linux, ứng dụng cần OpenSSL, GIO, D-Bus phiên người dùng và trình duyệt mặc định. Kho khóa cần hỗ trợ Secret Service và có `/usr/bin/secret-tool`.

## Phát triển trên nhánh `main`

Linux và Windows dùng chung giao diện, xử lý dữ liệu và lịch sử phiên bản. Rust chọn `src/platform/linux.rs` hoặc `src/platform/windows.rs` khi biên dịch. Mã giao tiếp qua named pipe trên Windows nằm trong `src/platform/pipe.rs`.

Mỗi lần đẩy lên `main`, GitHub Actions chạy kiểm thử, Clippy và biên dịch bản phát hành cho cả hai hệ điều hành. [Linux](https://github.com/Shinkiisme/courseflow/actions/workflows/linux.yml) đóng gói tệp chạy vào **CourseFlow-Linux-x86_64**. [Windows](https://github.com/Shinkiisme/courseflow/actions/workflows/windows.yml) tạo và kiểm tra bộ cài **CourseFlow-Setup**.

## Giao diện

Trong thư mục `apps/desktop`, chạy `cargo run --locked` để mở ứng dụng. Trên Linux, sau khi sửa mã, chạy `./install.sh` ở thư mục gốc để cập nhật bản đang dùng. Dùng `cargo run --locked -- --preview` để xem dữ liệu mẫu ngoại tuyến ngày 13/12/2026.

Lần đầu mở ứng dụng, bạn có thể xem sáu bước giới thiệu hoặc chọn **Thử dữ liệu mẫu** để khám phá CourseFlow trong cửa sổ riêng mà không cần đăng nhập. Chọn **Bỏ qua** để đến bước chọn khoa.

Vào **Cài đặt → Hướng dẫn sử dụng** để tra cứu từng tính năng hoặc chọn **Xem lại giới thiệu**.

Chọn khoa khi mở CourseFlow lần đầu. Riêng sinh viên khoa Công nghệ Thông tin cần chọn thêm chương trình học trước khi đồng bộ, kể cả khi đã chọn khoa ở phiên bản trước.

Trong **Cài đặt** (biểu tượng bánh răng), chọn **Khoa** → **Ngành** (không bắt buộc) → **Chương trình học**. Nếu bỏ qua ngành, bạn thấy tất cả chương trình của khoa. Ứng dụng tự lưu lựa chọn. Đổi khoa sẽ xóa lựa chọn ngành và chương trình. Đổi ngành chỉ xóa chương trình nếu ngành mới không có chương trình đó.

Để gỡ ứng dụng, vào **Cài đặt → Gỡ CourseFlow…** rồi xác nhận **Gỡ CourseFlow**. Thao tác này cũng xoá tác vụ nhắc hạn, thông tin đăng nhập Courses, cài đặt và dữ liệu đã lưu trên máy. Chế độ xem trước không xoá gì.

Mọi khoa đều dùng [HCMUS](https://courses.hcmus.edu.vn). Khoa Công nghệ Thông tin dùng thêm [FIT](https://courses.fit.hcmus.edu.vn) cho Chính quy đại trà và Cử nhân tài năng, hoặc [CTĐA](https://courses.ctda.hcmus.edu.vn) cho Tăng cường tiếng Anh, Tiên tiến, Chất lượng cao và Việt – Pháp.

Chọn **Kết nối** cho từng trang. Đăng nhập trên trình duyệt và cho phép mở lại CourseFlow. Bạn có thể kết nối thêm trang trong **Cài đặt → Đồng bộ**. Mở ứng dụng hoặc làm mới chỉ dùng các phiên đã lưu. Khi một phiên hết hạn, chọn **Đăng nhập lại** cho trang đó.

- **Deadline** hiện cả bài đã nộp với nhãn **Đã nộp** cho đến khi hết hạn. Chọn **Theo ngày** để xem theo ngày đến hạn hoặc **Theo môn** để nhóm bài theo từng môn trên mỗi trang Courses. Ở chế độ **Theo ngày**, cuộn gần cuối để tự động nạp thêm 16 bài. Đổi ngày, tìm kiếm hoặc làm mới sẽ đưa danh sách về đầu.
- **Lịch thi** ghép lịch giữa kỳ và cuối kỳ của trường với các môn trên Courses. Chọn ngày trên lịch tháng để lọc. Nếu chưa khớp lớp, chọn lớp hoặc **Thi riêng** và nhập `dd/mm/yyyy hh:mm`. Luôn đối chiếu với [thông báo của trường](https://ktdbcl.hcmus.edu.vn/index.php/cong-tac-kh-o-thi/l-ch-thi-h-c-ky).
  - Để ẩn một kỳ thi, mở môn rồi chọn **Ẩn thi giữa kỳ** hoặc **Ẩn thi cuối kỳ**. Mở **Đã ẩn** và chọn **Hiện lại** để khôi phục lựa chọn ca thi trước đó. Mục này thu gọn khi khởi động và nhớ trạng thái đóng mở trong phiên.
- **Tin trường** lấy tin từ [HCMUS](https://hcmus.edu.vn/category/dao-tao/dai-hoc/thong-tin-danh-cho-sinh-vien/). Chọn **Dành cho bạn** hoặc **Tất cả**, lọc chủ đề và tìm theo tiêu đề. Ứng dụng lưu tối đa 30 tin trong `news.json` để xem lại khi mất mạng.
- **Ctrl+1**, **Ctrl+2** và **Ctrl+3** lần lượt mở Deadline, Lịch thi và Tin trường. Khi chuyển trang, các dòng hiện dần từ trên xuống. Tắt hiệu ứng chuyển động trong hệ điều hành để hiện ngay toàn bộ danh sách.
- Bấm vào bài tập để đọc mô tả, mở tệp đính kèm và liên kết hoặc chọn **Mở trên Courses** để xem bài gốc.
- Tác vụ nhắc hạn cũng báo **chủ đề mới trên diễn đàn** các môn (không tính reply). Lần chạy đầu báo các chủ đề đăng trong 24 giờ trước đó.
- Mỗi lần kiểm tra chỉ hiện **một** thông báo nổi; các mục mới từ các trang được gộp chung. Mỗi trang hết phiên có một lời nhắc đăng nhập riêng.
- Bấm vào thông báo nổi để mở ứng dụng: một mục thì hiện luôn nội dung, nhiều mục thì mở danh sách. Nếu ứng dụng đang mở thì dùng lại cửa sổ đó; việc đưa cửa sổ lên trước hiện chỉ làm được trên niri. Cần `notify-send` 0.8 trở lên.
- Bài tập mới không đặt hạn nộp cũng được báo một lần.
- Mở ứng dụng là thấy ngay danh sách của lần đồng bộ gần nhất, rồi được cập nhật ngầm. Danh sách (tên bài, môn, hạn, trạng thái nộp, mô tả và liên kết; không có khóa đăng nhập) lưu tại `items.json` trong cùng thư mục với `notices.json`.
- Ô tìm kiếm tìm theo tên bài hoặc môn, không cần dấu, không cần đúng thứ tự từ, gõ tắt chữ đầu được (`csdl` ra Cơ sở dữ liệu) và bỏ qua lỗi gõ nhỏ khi không có gì khớp đúng. Gợi ý hiện bên dưới, chọn bằng chuột hoặc phím ↑ ↓ Enter.
- Nút chuông mở **Thông báo → Gần đây**, nhóm 5 thông báo mới nhất theo ngày, lưu tại `~/.local/share/courseflow/notices.json`. Bấm vào một thông báo để đọc nội dung ngay trong ứng dụng.
- Chọn ngày trên lịch nhỏ bên phải để lọc bài. Chọn lại ngày đó để bỏ lọc.
- Nhấn `/` để tìm theo tên bài hoặc môn, có thể gõ không dấu. Nhấn `Esc` để đóng chi tiết, đóng Cài đặt hoặc xóa tìm kiếm.
- Hạn từ 00:00 đến 04:59 được chú thích thuộc đêm hôm trước, trong danh sách, hộp chi tiết và thông báo nhắc hạn.
- Ứng dụng mặc định dùng giao diện tối. Nút mặt trời hoặc mặt trăng lưu lựa chọn vào thư mục cấu hình người dùng tại `courseflow/theme`.

Ứng dụng lấy dữ liệu khi mở hoặc khi chọn **Làm mới**. Hạn nộp dùng giờ địa phương và trường `duedate` của bài, chưa tính gia hạn riêng. Bài không có hạn hoặc không nhận bài nộp được bỏ qua. Moodle trả danh sách bài trong một lần gọi. CourseFlow phân trang trên máy theo hạn nộp, mã bài và trang Courses. Ứng dụng chỉ kiểm tra trạng thái cho các bài đã nạp trong Lịch nộp. Bài nhóm hoặc kết quả không rõ được đánh dấu **Cần kiểm tra**. Khi có cảnh báo, hãy đối chiếu trực tiếp trên Courses.

## Tuỳ chỉnh thông báo

Bấm **chuông → Tuỳ chỉnh** hoặc **Cài đặt → Thông báo**. Bấm tên nhóm có mũi tên để xem chi tiết. Dùng công tắc bên phải để bật hoặc tắt từng nguồn. Tắt **Nhận thông báo** vẫn giữ các lựa chọn trước đó. Lựa chọn tự lưu trong `alerts.json` ở thư mục cấu hình. Chế độ xem trước không ghi thay đổi.

- **Cân bằng** là mặc định. Nhắc hạn nộp trước 24 giờ, nhắc thi trước 24 giờ và 2 giờ, báo chủ đề diễn đàn mới và tin học vụ, học bổng, học phí, tốt nghiệp trong **Dành cho bạn**.
- **Tối giản** chỉ bật Deadline và Lịch thi. **Đầy đủ** bật cả bốn nguồn, tất cả chủ đề và mọi mốc nhắc. Có thể chọn nhiều mốc. Muốn bỏ mốc cuối cùng, tắt **Sắp đến hạn** hoặc **Sắp đến giờ thi**.
- **Tin trường** kiểm tra trang tin mới nhất mỗi 30 phút khi tác vụ nền chạy. Lần đầu chỉ ghi nhận các tin đã có. Từ khoá trong tiêu đề được so khớp không dấu, phân cách bằng dấu phẩy. Tin khớp một từ khoá được báo kể cả ngoài bộ lọc, miễn là nhóm Tin trường đang bật.
- **Lịch thi** dùng ca đã xác định hoặc giờ thi riêng và bỏ qua các kỳ thi đã ẩn. Tác vụ nền dùng lại lịch đã lưu, kiểm tra nguồn khi lịch quá 12 giờ. Khi mới bật, các ca có sẵn chỉ được nhắc nếu đến mốc đã chọn.
- **Giờ yên lặng** mặc định tắt. Khi bật, thông báo chỉ vào **Gần đây**. Tuỳ chọn ngoại lệ cho phép hiện thông báo đã chọn khi còn tối đa 1 giờ trước hạn nộp hoặc 2 giờ trước ca thi. Ngoại lệ không tự thêm mốc nhắc.

## Đăng nhập và kiểm tra bằng terminal

Trong `apps/desktop`, các lệnh `--live`, `--login` và `--token` nhận tham số `fit`, `hcmus` hoặc `ctda` (mặc định là `fit`).

```sh
cargo run --locked -- --live fit
cargo run --locked -- --live hcmus
cargo run --locked -- --live ctda
```

1. Nếu chưa có khóa đã lưu, ứng dụng mở trang Courses đã chọn. Dùng đúng tài khoản và phương thức đăng nhập bạn thường dùng, ví dụ Microsoft 365.
2. Chỉ xác nhận mở CourseFlow khi bạn vừa yêu cầu đăng nhập. Giữ terminal mở trong lúc chờ, tối đa ba phút. Không chia sẻ URL trả về, ảnh thanh địa chỉ hoặc token.
3. CourseFlow kiểm tra thông tin tài khoản bằng `core_webservice_get_site_info` và danh sách bài bằng `mod_assign_get_assignments` trước khi lưu khóa riêng cho từng trang. Tài khoản chưa có bài hoặc chỉ có bài nhóm vẫn kết nối được.

Lần sau `--live` dùng lại khóa đã lưu. Khi Moodle trả về `invalidtoken`, ứng dụng thử đăng nhập qua trình duyệt một lần. Lỗi mạng và lỗi quyền truy cập không kích hoạt đăng nhập lại.

- `--login` chủ động đăng nhập lại. Nếu thành công, khóa mới thay thế khóa của trang đã chọn.
- `--token` giữ cách nhập token thủ công cho một lần chạy, không lưu.
- `--demo` dùng dữ liệu giả lập, không cần mạng sau khi biên dịch.
- `cargo test --locked` chạy kiểm thử ngoại tuyến.
- `cargo test --locked live_read_only -- --ignored --nocapture` kiểm tra dữ liệu thực bằng phiên đã lưu và chỉ in số liệu tổng hợp.

## Tích hợp Linux

Lần đăng nhập qua trình duyệt đầu tiên tạo `io.courseflow.Login.desktop` trong thư mục ứng dụng của người dùng và đăng ký riêng `courseflow://`. Nếu ứng dụng khác đã đăng ký giao thức này, CourseFlow dừng lại. Chỉ tiến trình đang chờ đúng phiên mới nhận phản hồi qua D-Bus.

Trang `courses.hcmus.edu.vn` bỏ qua `courseflow://` và luôn trả về `moodlemobile://`, nên khi đăng nhập HCMUS hoặc CTĐA, ứng dụng đăng ký thêm `moodlemobile://`, chỉ khi chưa có ứng dụng nào khác giữ nó.

Luồng đăng nhập phụ thuộc vào cấu hình Moodle tại trường. Nếu Moodle chỉ cho phép ứng dụng chính thức, không chuyển tiếp liên kết thủ công và không đặt lại khóa của điện thoại. Liên hệ quản trị viên để hỏi về quyền Web Services cho ứng dụng riêng.

CourseFlow không đọc dữ liệu hồ sơ Brave. Moodle trả khóa qua URI nên trình duyệt và hệ thống mở liên kết có thể xử lý dữ liệu nhạy cảm. Ứng dụng không in URI, token hoặc nội dung bài tập. Yêu cầu REST chỉ gửi tới courses.fit.hcmus.edu.vn, courses.hcmus.edu.vn hoặc courses.ctda.hcmus.edu.vn qua HTTPS và không theo chuyển hướng.
