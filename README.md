# CourseFlow

Ứng dụng Linux gom hạn nộp Assignment từ [FIT](https://courses.fit.hcmus.edu.vn) và [HCMUS](https://courses.hcmus.edu.vn) vào một danh sách và nhắc deadline bằng thông báo hệ thống. Viết bằng Rust và [Iced](https://iced.rs).

![Lịch nộp với dữ liệu mẫu](docs/screenshot.png)

## Tính năng

- Bài sắp đến hạn xếp theo ngày, ẩn bài đã nộp, lọc theo lịch tháng và tìm không dấu.
- Thông báo khi có bài mới, khi đổi hạn nộp và khi còn 24 giờ, kể cả khi đã đóng ứng dụng.
- Thông báo khi diễn đàn môn học có chủ đề mới.
- Nút chuông xem lại 5 thông báo gần nhất.
- Giao diện tối và sáng.

## Chọn khoa

Lần đầu mở ứng dụng, chọn khoa của bạn; chọn xong mới đồng bộ, và lựa chọn được nhớ cho các lần sau. Đổi khoa ở thanh trên cùng.

Công tắc **Đồng bộ FIT** và **Đồng bộ HCMUS** ở cột phải bật tắt từng trang. Trang đã tắt không được tải, không hiện bài và không nhắc hạn. Khi bật lại, các bài và chủ đề mới đăng trong lúc tắt sẽ được báo gộp. Khoa Công nghệ Thông tin dùng cả `courses.fit.hcmus.edu.vn` lẫn `courses.hcmus.edu.vn`; các khoa khác chỉ dùng `courses.hcmus.edu.vn`. Mỗi trang đăng nhập một lần.

## Cài đặt

Cần Linux dùng systemd 254 trở lên, `notify-send` 0.8 trở lên, Rust stable, OpenSSL, GIO và một kho khóa hỗ trợ Secret Service.

```sh
git clone https://github.com/Shinkiisme/courseflow
cd courseflow
./install.sh
```

Script build ứng dụng, chép vào `~/.local/bin`, tạo biểu tượng trong menu và bật nhắc deadline. Thiếu thư viện nào thì script báo lệnh cần cài. Cài xong có thể xóa thư mục vừa clone.

Nếu chưa lưu phiên nào, CourseFlow tự mở sau khi cài. Chọn **Kết nối FIT** hoặc **Kết nối HCMUS** để đăng nhập qua trình duyệt. Bạn có thể dùng một trang hoặc kết nối thêm trang kia dưới lịch tháng. Lịch nộp và thông báo sẽ gộp dữ liệu từ cả hai trang. Phiên FIT đã lưu vẫn dùng được sau khi cập nhật.

Cập nhật: `git pull` rồi chạy lại `./install.sh`.

Hệ thống kiểm tra Courses mỗi 5 phút khi máy đang bật và bạn đã đăng nhập Linux. Lần chạy đầu trên mỗi trang chỉ ghi nhận các bài đang có.

Xem thử bằng dữ liệu mẫu, không cài đặt: trong `apps/desktop` chạy `cargo run --locked -- --preview`.

Chi tiết về đăng nhập, dữ liệu và giới hạn: [apps/desktop/README.md](apps/desktop/README.md).
