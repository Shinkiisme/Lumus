<p align="center">
  <img src="apps/desktop/assets/logo.svg" width="96" height="96" alt="Logo CourseFlow">
</p>

<h1 align="center">CourseFlow</h1>

<p align="center">
  Theo dõi deadline, lịch thi và tin trường HCMUS trong một cửa sổ.<br>
  Chọn thời điểm nhắc hạn nộp bài, ca thi và những chủ đề bạn muốn theo dõi.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Linux-systemd-1d5fbf" alt="Linux, systemd">
  <img src="https://img.shields.io/badge/Windows-x64-1d5fbf" alt="Windows x64">
  <img src="https://img.shields.io/badge/Rust-2024-1d5fbf?logo=rust&logoColor=white" alt="Rust 2024">
  <img src="https://img.shields.io/badge/GUI-Iced-1d5fbf" alt="Iced">
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/home-light.png">
    <img src="docs/home-dark.png" alt="Danh sách bài sắp đến hạn xếp theo ngày, lịch tháng và hai công tắc đồng bộ (dữ liệu mẫu)">
  </picture>
</p>

CourseFlow tổng hợp bài tập từ [FIT](https://courses.fit.hcmus.edu.vn), [HCMUS](https://courses.hcmus.edu.vn) và [CTĐA](https://courses.ctda.hcmus.edu.vn). Ảnh trong trang này dùng dữ liệu mẫu.

## Tính năng

| | |
|---|---|
| 🗓️ **Deadline** | Xếp bài theo ngày hoặc theo môn, giữ bài đã nộp đến khi hết hạn, lọc theo lịch tháng, tìm không dấu. |
| **Nộp bài** | Chọn tệp, nhập văn bản, xem lại và xác nhận gửi lên Courses. Hỗ trợ lưu nháp khi bài cho phép. |
| **Kết nối AI** | Cho trợ lý đọc các bài còn hạn hoặc chuẩn bị nội dung qua MCP. Bạn duyệt trong CourseFlow. Mặc định tắt. |
| 📅 **Lịch thi** | Xem lịch giữa kỳ và cuối kỳ theo môn đã đăng ký, chọn lại lớp hoặc tự nhập giờ thi riêng. Ẩn từng kỳ thi và khôi phục từ mục **Đã ẩn**. |
| 📰 **Tin trường** | Đọc tin từ HCMUS, lọc theo chủ đề, tìm không dấu và mở bài gốc trong trình duyệt. |
| 🔔 **Nhắc hạn** | Chọn nhiều mốc nhắc trước hạn nộp và giờ thi. Nhận tin khi có bài mới, đổi hạn hoặc đổi lịch thi. |
| 💬 **Diễn đàn** | Báo chủ đề mới của các môn. |
| 🌙 **Hạn lúc nửa đêm** | Ghi rõ thuộc đêm nào, ví dụ 00:00 Thứ Hai là “tức 24:00 Chủ nhật”. |
| 🎛️ **Theo khoa** | Chọn khoa, ngành và chương trình học trong **Cài đặt**. |
| 🎨 **Sáng và tối** | Đổi giao diện với vòng tròn lan ra từ nút bấm. |

<table>
  <tr>
    <td width="37%" valign="top"><img src="docs/faculty.png" alt="Danh sách chọn khoa"></td>
    <td width="63%" valign="top"><img src="docs/detail.png" alt="Chi tiết một bài có hạn lúc 00:00, ghi rõ là 24:00 hôm trước"></td>
  </tr>
  <tr>
    <td align="center">Chọn khoa trong Cài đặt</td>
    <td align="center">Hạn nửa đêm được giải thích rõ</td>
  </tr>
</table>

## Cài đặt

**Windows 64-bit** — Tải [CourseFlow-Setup.exe](https://github.com/Shinkiisme/courseflow/releases/latest/download/CourseFlow-Setup.exe) rồi chạy. Bộ cài chưa được ký số, nếu SmartScreen chặn thì chọn **More info → Run anyway**.

**Linux x86_64** — Tải [bản phát hành mới nhất](https://github.com/Shinkiisme/courseflow/releases/latest/download/CourseFlow-Linux-x86_64.tar.gz) rồi cài ứng dụng, lối tắt và tác vụ nhắc hạn. Cần glibc 2.39 trở lên.

```sh
tar -xzf CourseFlow-Linux-x86_64.tar.gz
./CourseFlow-Linux-x86_64/install.sh
```

Hoặc build từ mã nguồn, cần thêm Rust stable và thư viện OpenSSL, GIO. Thiếu gì thì script báo lệnh cần cài:

```sh
git clone https://github.com/Shinkiisme/courseflow
cd courseflow
./install.sh
```

Cần: Linux dùng systemd 254 trở lên, `notify-send` 0.8 trở lên và một kho khóa hỗ trợ Secret Service.

> [!NOTE]
> Bản build từ mã nguồn được tối ưu riêng cho CPU của máy đang cài, nên đừng chép nó sang máy khác. Bản tải từ Releases thì dùng được trên máy khác.

**Cập nhật:** tải bản mới rồi cài đè. Với bản build từ mã nguồn, `git pull` rồi chạy lại `./install.sh`.

Để gỡ ứng dụng, vào **Cài đặt → Gỡ CourseFlow…** rồi xác nhận **Gỡ CourseFlow**. Thao tác này cũng xoá tác vụ nhắc hạn, thông tin đăng nhập Courses, cài đặt và dữ liệu đã lưu trên máy. Chế độ xem trước không xoá gì.

## Nộp bài và kết nối AI

Trong **Deadline**, mở bài → **Nộp bài**. Chọn tệp hoặc nhập nội dung theo yêu cầu. Kiểm tra môn, hạn, tệp và nội dung cũ trước khi xác nhận. Với bài nhóm có ghi đè, bạn phải xác nhận riêng cả hai thay đổi. Nếu chưa xác minh được kết quả, mở Courses để kiểm tra trước khi thử lại.

Với bài FIT cần chọn cá nhân hoặc nhóm, **Nộp bài** mở thẳng [biểu mẫu trong trình duyệt](apps/desktop/README.md#biểu-mẫu-fit).

Muốn dùng trợ lý AI, xem [cách bật MCP và giới hạn quyền](apps/desktop/README.md#kết-nối-ai-mcp). Dữ liệu bạn cho phép đọc có thể được gửi tới nhà cung cấp AI.

## Quyền riêng tư và dữ liệu

Mở **Cài đặt → Quyền riêng tư và dữ liệu** để xem CourseFlow lưu gì trên máy và cách xoá dữ liệu.

- **Đăng nhập** qua trình duyệt. CourseFlow lưu mã truy cập do Courses cấp trong kho bảo mật của hệ điều hành. Đừng chia sẻ đường dẫn trả về sau khi đăng nhập.
- **Trên máy**, ứng dụng lưu thông tin bài tập, lịch thi, tin trường, cài đặt và 5 thông báo gần nhất. Người dùng chung tài khoản máy tính có thể đọc các tệp này.
- **Tắt đồng bộ** vẫn giữ mã đăng nhập. Dùng **Cài đặt → Gỡ CourseFlow…** để gỡ ứng dụng và xoá dữ liệu đã lưu trên máy. Bài đã nộp trên Courses vẫn còn.

## Bắt đầu

Lần đầu mở CourseFlow, bạn có thể xem sáu bước giới thiệu hoặc chọn **Thử dữ liệu mẫu** để khám phá ứng dụng mà không cần đăng nhập. Chọn **Bỏ qua** để vào phần thiết lập ngay.

1. **Chọn khoa**. Nếu học khoa Công nghệ Thông tin, chọn thêm **chương trình học** để bắt đầu đồng bộ.
2. Chọn **Kết nối** bên cạnh tên trang Courses rồi đăng nhập trên trình duyệt. Bạn có thể bật hoặc tắt từng trang trong **Cài đặt → Đồng bộ**.
3. Mở **Cài đặt → Thông báo** để chọn chế độ **Tối giản**, **Cân bằng** (mặc định) hoặc **Đầy đủ**. Bấm tên nguồn có mũi tên để chỉnh chi tiết. Các lựa chọn được lưu tự động.

Vào **Cài đặt → Hướng dẫn sử dụng** để tra cứu theo chủ đề hoặc chọn **Xem lại giới thiệu**.

| Hướng dẫn sử dụng | Tuỳ chỉnh thông báo |
| --- | --- |
| ![Tám mục hướng dẫn theo ba nhóm](docs/guide.png) | ![Bốn nguồn thông báo và giờ yên lặng](docs/notifications.png) |

Trên Linux, khi máy đang bật và bạn đã đăng nhập, CourseFlow kiểm tra Courses mỗi 5 phút.

Mở **Cài đặt** (biểu tượng bánh răng) để đổi khoa, chọn ngành (không bắt buộc) và chương trình học. Mọi khoa đều dùng HCMUS. Khoa Công nghệ Thông tin dùng thêm FIT cho Chính quy đại trà và Cử nhân tài năng, hoặc CTĐA cho các chương trình còn lại.

Dùng **Ctrl+1** để mở Deadline, **Ctrl+2** để xem Lịch thi và **Ctrl+3** để đọc Tin trường. Bấm chuông để xem lại thông báo. Trong [**Tuỳ chỉnh**](apps/desktop/README.md#tuỳ-chỉnh-thông-báo), chọn mốc nhắc deadline và lịch thi, chủ đề tin trường, từ khoá và giờ yên lặng.

Trong **Lịch thi**, bấm vào môn cần chỉnh rồi chọn **Ẩn thi giữa kỳ** hoặc **Ẩn thi cuối kỳ**. Muốn xem lại, mở **Đã ẩn** ở cuối danh sách và bấm **Hiện lại** bên cạnh môn. Nếu đang lọc theo ngày hoặc tìm kiếm, số trong ngoặc chỉ tính các mục khớp bộ lọc.

Trong **Tin trường**, chuyển từ **Dành cho bạn** sang **Tất cả** để xem cả các tin ngoài nhóm gợi ý. Chọn chủ đề hoặc nhập từ khóa để thu hẹp danh sách.

<details>
<summary><b>Chi tiết về đồng bộ và thông báo</b></summary>

- Trang đã tắt bằng công tắc không được tải, không hiện bài và không nhắc hạn. Khi bật lại, các bài và chủ đề mới đăng trong lúc tắt được báo gộp.
- Lần chạy đầu trên mỗi trang chỉ ghi nhận các bài đang có.
- Nút chuông xem lại 5 thông báo gần nhất.

</details>

Xem thử bằng dữ liệu mẫu, không cài đặt: trong `apps/desktop` chạy `cargo run --locked -- --preview`.

Về đăng nhập, dữ liệu và giới hạn: [apps/desktop/README.md](apps/desktop/README.md).

## Giấy phép

[Apache 2.0](LICENSE). Phông Geist đi kèm dùng giấy phép [OFL](apps/desktop/assets/OFL.txt).
