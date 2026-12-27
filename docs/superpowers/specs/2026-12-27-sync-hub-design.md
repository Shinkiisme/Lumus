# Thiết kế khu vực Đồng bộ gọn trong Cài đặt (Desktop và Android)

## Mục tiêu và phạm vi

Thay vì bày rời rạc từng thẻ **Courses**, **Google Classroom**, **Google Calendar** và **Portal HCMUS** ngay trên trang chính **Cài đặt** (chật chội và khó mở rộng khi thêm nguồn mới), gom cả 4 nguồn vào **một thẻ `Đồng bộ` duy nhất** theo hướng **ưu tiên nguồn đang dùng + hộp thoại / Bottom Sheet thêm nguồn**.

- Không dùng trang con riêng trong **Cài đặt**.
- Desktop dùng hộp thoại nổi mờ nền (`self.layer`) sẵn có; Android dùng `ModalBottomSheet` (`ChoiceSheet`) sẵn có. Không xếp chồng hai modal hoặc hai sheet lên nhau.
- Không thay đổi logic đồng bộ, lưu trữ thông tin đăng nhập, nhắc hạn hay phân loại lớp Classroom hiện có.

## Trải nghiệm trên trang chính Cài đặt

### Bố cục

- **Desktop:** cột trái gồm `Thông tin học tập`, thẻ `Đồng bộ`, chân trang `Lumus`. Cột phải gồm `Cập nhật` và `Ứng dụng` (`Cỡ chữ`, `Thông báo`, `Kết nối AI (MCP)`, `Tài khoản và dữ liệu`, `Quyền riêng tư và dữ liệu`, `Góp ý và báo lỗi`, `Hướng dẫn sử dụng`).
- **Android:** thứ tự từ trên xuống gồm `Cập nhật` (nếu có), `Hồ sơ học tập`, thẻ `Đồng bộ`, `Tuỳ chọn` và các mục còn lại.

### Nội dung thẻ `Đồng bộ`

1. **Tiêu đề nhóm:** `Đồng bộ` kèm thời điểm cập nhật gần nhất ở bên phải (ví dụ `Cập nhật 20:44`). Nếu đang đồng bộ nền hoặc có nguồn lỗi, hiện ngắn gọn trạng thái đó ngay tại đây.
2. **Danh sách nguồn đang hoạt động:** chỉ hiển thị các nguồn đã kết nối, đang bật hoặc đang trong tiến trình đăng nhập/lấy dữ liệu:
   - **Courses:** hiện khi có ít nhất một trang trong `self.sites()` đã đăng nhập, đang bật hoặc đang kết nối. Tóm tắt tên trang hoạt động và số bài (ví dụ `FIT · 12 bài`), chấm xanh khi bình thường hoặc chấm cảnh báo kèm nhãn ngắn (`Phiên hết hạn`, `Đang đăng nhập…`, `Chưa đồng bộ`) khi có vấn đề.
   - **Google Classroom:** hiện khi `connected()` (đã có tài khoản) hoặc đang đăng nhập. Tóm tắt email và số lớp đang theo dõi (ví dụ `sinh.vien@gmail.com · 1 lớp`), hiện trạng thái cảnh báo nếu dữ liệu cũ/lỗi hoặc cần kết nối lại.
   - **Google Calendar:** hiện khi đã kết nối tài khoản Google hoặc đang đồng bộ/chờ xác thực. Tóm tắt số nhóm sự kiện đang bật và số sự kiện (ví dụ `2 nhóm · 42 sự kiện`), cảnh báo nếu lỗi hoặc cần kết nối lại.
   - **Portal HCMUS:** hiện khi đã có dữ liệu thời khoá biểu/lịch thi (`fetched > 0`), đang lấy từ Portal, hoặc CTĐA có PDF TKB đang dùng. Tóm tắt kỳ và số buổi học/ca thi (ví dụ `HK 26-27/1 · 14 buổi học, 4 ca thi`).
3. **Trạng thái trống:** nếu chưa có nguồn nào hoạt động, hiện một dòng gọn `Chưa kết nối nguồn nào. Bấm “Thêm nguồn” để bắt đầu.`
4. **Hàng chân thẻ:**
   - Bên trái: `Tự làm mới mỗi X phút` (nếu có nguồn đồng bộ tự động đang bật).
   - Bên phải: nút `+ Thêm nguồn` (kèm số nguồn chưa kết nối nếu > 0, ví dụ `+ Thêm nguồn (2)`).
   - Khi người dùng bấm vào bất kỳ dòng nguồn nào hoặc `+ Thêm nguồn`, mở hộp thoại nổi (Desktop) hoặc `ChoiceSheet` (Android).

> Nguồn có lỗi, hết hạn phiên hoặc đang chờ trình duyệt **luôn giữ hiển thị** trong thẻ `Đồng bộ` với dấu hiệu rõ ràng, không bao giờ bị giấu sau modal.

## Hộp thoại / Bottom Sheet `Thêm nguồn` và cấu hình từng nguồn

Cả danh mục nguồn lẫn cấu hình chi tiết của từng nguồn đều hiển thị **trong cùng một khung** (chuyển nội dung tại chỗ, có nút `←` quay lại danh mục và nút `×` / chạm nền mờ / phím `Esc` để đóng).

### Màn 1 — Danh mục `Thêm nguồn đồng bộ`

Nhóm theo danh mục để dễ mở rộng thêm nguồn mới sau này (mỗi nguồn chỉ là một mục khai báo trong danh mục, không sửa bố cục Cài đặt chính):

- **Học tập:**
  - `Courses HCMUS` — bài tập, môn học, tài liệu và tin diễn đàn.
  - `Google Classroom` — lớp học, bài tập (kể cả không hạn) và trạng thái nộp, chỉ đọc.
- **Lịch & Trường:**
  - `Google Calendar` — đồng bộ hai chiều lịch học, lịch thi, hạn nộp và việc riêng.
  - `Portal HCMUS` — thời khoá biểu chính thức và lịch thi theo kỳ.

Mỗi dòng hiển thị biểu tượng, tên nguồn, mô tả 1 dòng và trạng thái bên phải (`Đã kết nối` + `›` hoặc nút `Kết nối`). Nguồn đã ẩn trên bản build thiếu cấu hình OAuth (ví dụ khi Desktop build không có `LUMUS_GOOGLE_CLIENT_ID`) hiện thông báo cấu hình tương ứng hoặc không cho bấm kết nối nhầm.

### Màn 2 — Chi tiết từng nguồn (trong cùng hộp thoại/sheet)

- **Courses HCMUS:** công tắc bật/tắt từng trang (`FIT`, `HCMUS`, `CTĐA` tuỳ hồ sơ học tập), nút `Đăng nhập` / `Đăng xuất` (trên Android hoặc khi cần kết nối lại), trạng thái từng trang, và bộ chọn chu kỳ `Tự làm mới` (`5 / 10 / 15 / 30 / 60 phút`).
- **Google Classroom:** giữ nguyên toàn bộ chức năng hiện có (kết nối, làm mới, kết nối lại, ngắt kết nối kèm xác nhận, hiển thị email/giờ cập nhật/lỗi, và `Quản lý lớp` với 3 chế độ `Tự động / Theo dõi / Tắt`, thu gọn nhóm `Có thể đã kết thúc`). Trên Android, khi bấm `Quản lý lớp`, đổi nội dung ngay trong cùng sheet với nút `← Google Classroom` thay vì mở sheet thứ hai chồng lên.
- **Google Calendar:** chọn 4 nhóm (`Lịch học`, `Lịch thi`, `Hạn nộp`, `Việc riêng`) ngay trong khung (bỏ sheet lồng `kindsOpen` trên Android), chọn lịch đích/tạo lịch mới, nút kết nối/làm mới/ngắt kết nối và hiển thị lỗi.
- **Portal HCMUS:** nút `Lấy từ Portal` / `Lấy lại`, nút mở/tải `TKB (PDF)` đối với CTĐA, tóm tắt dữ liệu đã lấy, và trạng thái đang tải.

### Xử lý huỷ và đóng an toàn

- Đóng hộp thoại/sheet bằng `Esc`, nút `×` hoặc chạm nền mờ khi không đang xác nhận xoá sẽ quay về **Cài đặt** bình thường.
- Nếu người dùng đóng hộp thoại trong lúc đang chờ đăng nhập trình duyệt (Courses/Classroom/Calendar) hoặc đang tải Portal, tiến trình nền vẫn chạy an toàn và dòng nguồn tương ứng trên thẻ `Đồng bộ` tiếp tục hiện trạng thái `Đang đăng nhập…` / `Đang tải…` để bấm vào theo dõi hoặc huỷ.
- Trên Desktop, `sync_modal` được đưa vào xử lý `Esc`/`Close`/`External` và `chat_available` tương tự `self.ai.open` và `self.feedback.open`. Khi ngắt Classroom, chuyển về màn danh mục `Thêm nguồn` (nếu modal đang mở ở Classroom) và đóng chi tiết bài cũ.

## Hướng dẫn lần đầu (Tour)

- **Desktop ([guide.rs](../../../apps/desktop/src/guide.rs)):** giữ nguyên thứ tự các bước 1–6 và cơ chế tự tiến bước khi hoàn tất kết nối. Khi ở bước 2 (`Courses`), 3 (`Portal`) hoặc 4 (`Google Calendar`), tự mở hộp thoại đồng bộ tới đúng nguồn đó (trừ bước 4 bị bỏ qua khi build thiếu cấu hình Google); khi rời khỏi bước 2–4 thì tự đóng hộp thoại. Nút `Bỏ qua` và `Esc` đóng cả hộp thoại lẫn hướng dẫn.
- **Android ([Tour.kt](../../../apps/android/app/src/main/java/io/lumus/android/Tour.kt)):** thay 3 điểm rời (`COURSES`, `GOOGLE`, `PORTAL`) bằng một điểm duy nhất `SYNC` trỏ vào thẻ `Đồng bộ`, với hướng dẫn ngắn: “Chạm từng nguồn hoặc + Thêm nguồn để kết nối Courses, Classroom, Google Calendar và Portal.” Cập nhật kiểm thử `TourTest.kt` tương ứng.

## Kiến trúc và kiểm thử

- **Desktop:** tách kiểu `SyncSource` và trạng thái `SyncModal` (`Catalog` | `Source(SyncSource)`) trong [ui.rs](../../../apps/desktop/src/ui.rs) (hoặc mô-đun nhỏ `sync_ui.rs` nếu `ui.rs` quá dài), tái sử dụng trực tiếp `self.sync_panel`, `self.classroom.view`, `self.google_section`, `self.portal_section` trong thân modal `self.layer(...)`. Giữ `Msg::Classroom`, `Msg::Google`, `Msg::Sync`, `Msg::Connect` nguyên vẹn.
- **Android:** tạo tệp nhỏ `SyncHub.kt` chứa `SyncSettingsCard` và `SyncHubSheet` dùng `ChoiceSheet` duy nhất với biến trạng thái `SyncView` (`Catalog` | `Courses` | `Classroom` | `ClassroomClasses` | `Google` | `Portal`), tái sử dụng logic từ `LumusModel`, `Classroom.kt`, `GoogleCalendar.kt`.
- **Kiểm thử bắt buộc:**
  - Desktop:
    - Cài đặt chính chỉ hiện nguồn đang kết nối/hoạt động; nguồn chưa kết nối nằm trong `Thêm nguồn`.
    - Nguồn lỗi hoặc hết hạn vẫn hiển thị cảnh báo trong thẻ `Đồng bộ`.
    - Chuyển giữa danh mục và chi tiết từng nguồn; `Esc`/`Close` đóng đúng modal mà không thoát màn Cài đặt.
    - Ngắt Classroom từ trong modal quay về danh mục gọn gàng và xoá trạng thái lỗi cũ.
    - Tour bước 2–4 mở đúng nguồn và tự đóng khi rời bước; bước 4 vẫn bị bỏ qua khi thiếu cấu hình Google.
    - Chụp kiểm tra trực quan ở 1000×600 và kích thước hẹp.
  - Android:
    - Unit test kiểm tra hàm tính danh sách nguồn đang hiển thị, số nguồn chưa kết nối (`+ Thêm nguồn (N)`) và trạng thái lỗi/đang đồng bộ.
    - `TourTest` khớp bộ điểm `TOUR` mới (`TourSpot.SYNC`).
    - Không có sheet lồng sheet khi mở `Mục đồng bộ` (Google Calendar) hay `Quản lý lớp` (Classroom).
    - `:app:testDebugUnitTest` và `:app:assembleDebug` đều đạt.
