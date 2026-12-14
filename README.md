# CourseFlow

Ứng dụng Linux gom hạn nộp Assignment từ Courses HCMUS vào một danh sách và nhắc deadline bằng thông báo hệ thống. Viết bằng Rust và [Iced](https://iced.rs).

![Lịch nộp với dữ liệu mẫu](docs/screenshot.png)

## Tính năng

- Bài sắp đến hạn xếp theo ngày, ẩn bài đã nộp, lọc theo lịch tháng và tìm không dấu.
- Thông báo khi có bài mới, khi đổi hạn nộp và khi còn 24 giờ, kể cả khi đã đóng ứng dụng.
- Thông báo khi diễn đàn môn học có chủ đề mới.
- Nút chuông xem lại 5 thông báo gần nhất.
- Giao diện tối và sáng.

## Cài đặt

Cần Linux dùng systemd 254 trở lên, `notify-send` 0.8 trở lên, Rust stable, OpenSSL, GIO và một kho khóa hỗ trợ Secret Service.

```sh
git clone https://github.com/Shinkiisme/courseflow
cd courseflow
./install.sh
```

Script build ứng dụng, chép vào `~/.local/bin`, tạo biểu tượng trong menu, mở trình duyệt để đăng nhập Courses lần đầu và bật nhắc deadline. Thiếu thư viện nào thì script báo lệnh cần cài. Cài xong có thể xóa thư mục vừa clone.

Cập nhật: `git pull` rồi chạy lại `./install.sh`.

Hệ thống kiểm tra Courses mỗi 5 phút khi máy đang bật và bạn đã đăng nhập Linux. Lần chạy đầu chỉ ghi nhận các bài đang có.

Xem thử bằng dữ liệu mẫu, không cài đặt: trong `apps/desktop` chạy `cargo run --locked -- --preview`.

Chi tiết về đăng nhập, dữ liệu và giới hạn: [apps/desktop/README.md](apps/desktop/README.md).
