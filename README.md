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

Cần Linux, Rust stable, OpenSSL, GIO, một kho khóa hỗ trợ Secret Service kèm `/usr/bin/secret-tool`, và `/usr/bin/notify-send`.

```sh
git clone https://github.com/Shinkiisme/courseflow
cd courseflow/apps/desktop
cargo build --release --locked
./target/release/courseflow-poc --live   # đăng nhập Courses lần đầu
./target/release/courseflow-poc          # mở ứng dụng
```

Xem thử bằng dữ liệu mẫu, không cần đăng nhập: `cargo run --locked -- --preview`.

## Bật nhắc deadline

Chạy trong `apps/desktop` sau khi đã đăng nhập:

```sh
mkdir -p ~/.config/systemd/user
cp systemd/courseflow-reminders.timer ~/.config/systemd/user/
# ghi đúng đường dẫn bạn đã clone vào file service
sed "s|%h/orca/courseflow/apps/desktop|$PWD|" systemd/courseflow-reminders.service \
  > ~/.config/systemd/user/courseflow-reminders.service
systemctl --user daemon-reload
systemctl --user enable --now courseflow-reminders.timer
```

Hệ thống kiểm tra Courses mỗi 5 phút khi máy đang bật và bạn đã đăng nhập Linux. Lần chạy đầu chỉ ghi nhận các bài đang có. Nếu chuyển thư mục source sang chỗ khác, chạy lại các lệnh trên.

Chi tiết về đăng nhập, dữ liệu và giới hạn: [apps/desktop/README.md](apps/desktop/README.md).
