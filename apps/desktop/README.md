# CourseFlow Desktop

Ứng dụng Rust + Iced chạy trên Linux với Rust stable, OpenSSL, GIO, D-Bus phiên người dùng và trình duyệt mặc định. Kho khóa cần hỗ trợ Secret Service và có `/usr/bin/secret-tool`. Trên máy hiện tại GNOME Keyring cung cấp dịch vụ này.

## Giao diện

Trong thư mục `apps/desktop`, chạy `cargo run --locked` để mở ứng dụng. Sau khi sửa mã, chạy `./install.sh` ở thư mục gốc để cập nhật bản đang dùng. Dùng `cargo run --locked -- --preview` để xem dữ liệu mẫu ngoại tuyến ngày 13/12/2026.

- **Lịch nộp** chỉ hiện bài còn hạn và ẩn bài đã xác nhận nộp. Cuộn gần cuối để tự động nạp thêm 16 bài. Đổi ngày, tìm kiếm hoặc làm mới sẽ đưa danh sách về đầu.
- Tác vụ nhắc hạn cũng báo **chủ đề mới trên diễn đàn** các môn (không tính reply). Lần chạy đầu báo các chủ đề đăng trong 24 giờ trước đó.
- Mỗi lần kiểm tra chỉ hiện **một** thông báo nổi; nhiều mục mới thì gộp chung.
- Bấm vào thông báo nổi để mở ứng dụng: một mục thì hiện luôn nội dung, nhiều mục thì mở danh sách. Nếu ứng dụng đang mở thì dùng lại cửa sổ đó; việc đưa cửa sổ lên trước hiện chỉ làm được trên niri. Cần `notify-send` 0.8 trở lên.
- Bài tập mới không đặt hạn nộp cũng được báo một lần.
- Nút chuông mở **Thông báo gần đây**, liệt kê 5 thông báo mới nhất mà tác vụ nhắc hạn đã gửi, lưu tại `~/.local/share/courseflow/notices.json`. Bấm vào một thông báo để đọc nội dung ngay trong ứng dụng.
- Chọn ngày trên lịch nhỏ bên phải để lọc bài. Chọn lại ngày đó để bỏ lọc.
- Nhấn `/` để tìm theo tên bài hoặc môn, có thể gõ không dấu. Nhấn `Esc` để đóng chi tiết hoặc xóa tìm kiếm.
- Ứng dụng mặc định dùng Dusk. Nút mặt trời hoặc mặt trăng lưu lựa chọn vào thư mục cấu hình người dùng tại `courseflow/theme`.

Ứng dụng lấy dữ liệu khi mở hoặc khi chọn **Làm mới**. Hạn nộp dùng giờ địa phương và trường `duedate` của bài, chưa tính gia hạn riêng. Bài không có hạn hoặc không nhận bài nộp được bỏ qua. Moodle trả danh sách bài trong một lần gọi. CourseFlow phân trang trên máy bằng cặp hạn nộp và mã bài. Ứng dụng chỉ kiểm tra trạng thái cho các bài đã nạp trong Lịch nộp. Bài nhóm hoặc kết quả không rõ được đánh dấu **Cần kiểm tra**. Khi có cảnh báo, hãy đối chiếu trực tiếp trên Courses.

## Đăng nhập và kiểm tra bằng terminal

Từ thư mục `apps/desktop`, chạy cùng một lệnh cho lần đầu và những lần sau.

```sh
cargo run --locked -- --live
```

1. Nếu chưa có khóa đã lưu, ứng dụng mở trang chính thức của Courses HCMUS. Dùng đúng tài khoản và phương thức đăng nhập bạn thường dùng, ví dụ Microsoft 365.
2. Chỉ xác nhận mở CourseFlow khi bạn vừa yêu cầu đăng nhập. Giữ terminal mở trong lúc chờ, tối đa ba phút. Không chia sẻ URL trả về, ảnh thanh địa chỉ hoặc token.
3. PoC gọi `mod_assign_get_assignments` và `mod_assign_get_submission_status` cho một bài cá nhân. Chỉ khi cả hai kiểm tra thành công, PoC mới lưu khóa truy cập Moodle vào kho khóa của hệ điều hành.

Lần sau `--live` dùng lại khóa đã lưu. Khi Moodle trả về `invalidtoken`, ứng dụng thử đăng nhập qua trình duyệt một lần. Lỗi mạng và lỗi quyền truy cập không kích hoạt đăng nhập lại. Nếu không có bài cá nhân phù hợp hoặc trạng thái không rõ, PoC chưa xác minh được quyền và không lưu khóa mới.

- `--login` chủ động đăng nhập lại. Nếu thành công, khóa mới thay thế khóa CourseFlow trên máy.
- `--token` giữ cách nhập token thủ công cho một lần chạy, không lưu.
- `--demo` dùng dữ liệu giả lập, không cần mạng sau khi biên dịch.
- `cargo test --locked` chạy kiểm thử ngoại tuyến.
- `cargo test --locked live_read_only -- --ignored --nocapture` kiểm tra dữ liệu thực bằng phiên đã lưu và chỉ in số liệu tổng hợp.

## Tích hợp Linux

Lần đăng nhập qua trình duyệt đầu tiên tạo `io.courseflow.Login.desktop` trong thư mục ứng dụng của người dùng và đăng ký riêng `courseflow://`. Nếu ứng dụng khác đã đăng ký giao thức này, PoC dừng lại. Không thay đổi giao thức của Moodle. Chỉ tiến trình đang chờ đúng phiên mới nhận phản hồi qua D-Bus.

Luồng đăng nhập phụ thuộc vào cấu hình Moodle tại trường. Nếu Moodle chỉ cho phép ứng dụng chính thức, không chuyển tiếp liên kết thủ công và không đặt lại khóa của điện thoại. Liên hệ quản trị viên để hỏi về quyền Web Services cho ứng dụng riêng.

CourseFlow không đọc dữ liệu hồ sơ Brave. Moodle trả khóa qua URI nên trình duyệt và hệ thống mở liên kết có thể xử lý dữ liệu nhạy cảm. Ứng dụng không in URI, token hoặc nội dung bài tập. Yêu cầu REST chỉ gửi tới courses.fit.hcmus.edu.vn qua HTTPS và không theo chuyển hướng.
