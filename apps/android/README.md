# Lumus cho Android

Ứng dụng Compose (`app/`) trên lõi Rust (`core/`, UniFFI) dùng chung mã với bản desktop.

## Lần đầu mở ứng dụng

Chọn khoa (khoa Công nghệ Thông tin chọn thêm chương trình học), rồi **Đăng nhập Courses** hoặc **Để sau**. **Xem thử với dữ liệu mẫu** ở màn hình đầu cho xem ứng dụng mà không đăng nhập. Khi đã có deadline, **Hôm nay** hỏi “Nhắc bạn trước hạn một ngày?”; hộp xin quyền thông báo của Android chỉ hiện sau khi bạn chạm **Bật nhắc**. Ngành được hỏi khi mở **Chương trình đào tạo** lần đầu.

**Cài đặt** có ba nhóm: **Nguồn dữ liệu** (từng nguồn và trạng thái), **Của bạn** (Hồ sơ học tập, Thông báo, Giao diện, Cỡ chữ) và **Khác** (Dữ liệu trên máy, hướng dẫn, quyền riêng tư, góp ý, dữ liệu mẫu, Nâng cao).

## Hôm nay, thông báo và cập nhật

| Đã xong | Thông báo | Cài đặt |
| --- | --- | --- |
| ![Các mục đã hoàn thành theo ngày](../../docs/android-done.png) | ![Loại tin, tiêu đề và giờ nhận](../../docs/android-inbox.png) | ![Cài đặt và các mục đồng bộ](../../docs/android-settings.png) |

- Năm mục ở thanh dưới cùng là **Hôm nay**, **Deadline**, **Lịch**, **Môn học** và **Tin trường**. Lịch thi nằm trong **Lịch → Xem tất cả ca thi**.
- Chạm vòng tròn bên phải bài trong **Hôm nay** hoặc **Deadline** để đánh dấu hoàn thành trên máy. Trong **Đã xong**, chạm mũi tên để hoàn tác. Bài đã nộp trên Courses chỉ hiện trạng thái. [Phân biệt các trạng thái](../../README.md#đã-xong).
- Chạm chuông để xem **Nhắc hạn nộp**, **Diễn đàn** và các loại tin khác. Chạm từng tin để đọc nội dung.
- Chấm xanh trên bánh răng báo có bản mới. Khi có bản mới, **Cài đặt** hiện dòng **Cập nhật ngay** ở đầu trang. Muốn kiểm tra thủ công, mở **Cài đặt → Nâng cao**. [Cách cài bản mới](../../README.md#cập-nhật-lumus).

## Hỏi Lumus và Quét

Trên thanh tiêu đề **Hôm nay**, chạm biểu tượng tìm kiếm. Nhắn tiếp ngay trong ô nhập hoặc chọn **Chat mới** để đổi chủ đề.

**Hỏi Lumus** dùng dữ liệu đã lưu trên máy. Thử hỏi “Có tin học phí tuần này?” rồi nhắn tiếp “Còn tuần trước?”. Để giới hạn nguồn, hỏi “Hộp thư có tin học phí nào?”. Lumus tìm thông báo, không xác nhận số tiền còn nợ hay trạng thái thanh toán.

Chọn **Quét** ở đầu cuộc trò chuyện, thêm ảnh hoặc dán văn bản rồi chọn **Phân tích**. Kiểm tra môn học, ngày đăng và hạn trước khi lưu. Bạn cũng có thể chia sẻ ảnh từ ứng dụng khác sang Lumus.

## Google Classroom

Sau khi chọn khoa và chương trình, mở **Cài đặt → Nguồn dữ liệu → Google Classroom**, kết nối tài khoản học viên và cấp quyền xem lớp cùng bài tập. Bạn có thể dùng Classroom độc lập với Courses và Google Calendar. Mỗi máy kết nối một tài khoản.

- Trong **Quản lý lớp**, chọn **Tự động** để Lumus xét mã học kỳ, ngày tạo lớp, ngày đăng bài và hạn sắp tới. **Theo dõi** giữ lớp đang hoạt động qua các kỳ. **Tắt** ẩn lớp và dừng nhắc trên máy này. Các lớp lưu trữ trên Google không được nhắc. Lớp cũ ở chế độ tự động vẫn được kiểm tra để phát hiện bài mới.
- Mở **Môn học** để xem cả bài chưa đặt hạn. Chọn bài để mở trên Classroom và nộp tại đó. Bài có hạn xuất hiện theo bộ lọc của **Hôm nay**, **Deadline** và lịch trong Lumus. Lumus không xuất bài Classroom sang Google Calendar.
- Lumus kiểm tra định kỳ khi tác vụ nền được phép chạy. Sau lần đồng bộ thành công, bài đã nộp hoặc đã trả không còn được nhắc. Huỷ nộp trước hạn sẽ mở lại các mốc nhắc còn lại. Khi gặp lỗi, xem thời gian cập nhật gần nhất và kiểm tra trực tiếp trên Classroom.
- **Ngắt kết nối** xoá dữ liệu, lựa chọn lớp và nhắc Classroom trên máy này. Nếu cần, bạn có thể [thu hồi quyền của Lumus tại Google](https://myaccount.google.com/connections). Thao tác thu hồi trên Google có thể ảnh hưởng đến cả Calendar.

Bật [Google Classroom API](https://console.cloud.google.com/apis/library/classroom.googleapis.com) trong dự án Google Cloud và khai báo `openid`, `email`, `classroom.courses.readonly` và `classroom.coursework.me.readonly`. Google có thể mô tả quyền đọc bài tập bao gồm cả điểm. Lumus chỉ yêu cầu mã bài và trạng thái khi đọc bài nộp. Dùng Google Play Services với OAuth client Android khớp tên gói và SHA-1 của khoá ký bản đang chạy. Đăng ký riêng chứng thư debug khi cần thử bản debug. Tác vụ nền chỉ dùng quyền đã cấp. Khi cần cấp lại quyền, mở Cài đặt để kết nối lại.

## Google Calendar

Mở **Cài đặt → Google Calendar**. Chọn ít nhất một mục trước khi bấm **Kết nối**. Trên Android, chạm **Mục đồng bộ**, bật các công tắc cần dùng rồi đóng bảng chọn. Có bốn nhóm gồm **Lịch học**, **Lịch thi**, **Hạn nộp** và **Việc riêng**. Nếu **Kết nối** bị mờ, kiểm tra xem có mục nào đang bật. Chọn cùng tài khoản và lịch Lumus trên các thiết bị.

| Hỏi Lumus | Mục đồng bộ | Tin trường |
| --- | --- | --- |
| ![Hỏi lịch học](../../docs/android-chat.png) | ![Bốn công tắc](../../docs/android-calendar.png) | ![Tin trường mẫu](../../docs/android-news.png) |

Trong **Cài đặt → Hướng dẫn sử dụng**, có một bài ngắn cho mỗi mục ở thanh dưới cùng, kèm nguồn dữ liệu, thông báo và cách xử lý lỗi thường gặp. Xem thêm giao diện tối của [cuộc trò chuyện](../../docs/android-chat-dark.png) và [bảng chọn](../../docs/android-calendar-dark.png).

## Bản phát hành tự động qua GitHub Actions

Đẩy tag `android-v<phiên bản>` (hoặc chạy `./release-android.sh [X.Y.Z]` từ nhánh `main`) sẽ kích hoạt workflow `.github/workflows/release-android.yml` để:

- Kiểm tra `versionName` trong `app/build.gradle.kts` khớp với tag.
- Giải mã khoá ký từ GitHub Secrets, build và ký cả hai APK (`arm64-v8a`, `x86_64`), kiểm tra lại bằng `apksigner verify`.
- Tạo GitHub Release với `--latest=false` kèm `SHA256SUMS` để `/releases/latest` vẫn trỏ tới bản phát hành đầy đủ cho `install.sh` và `install-macos.sh`.

Cần khai báo 4 GitHub Secrets trên repo:
- `ANDROID_KEYSTORE_BASE64`: nội dung base64 của tệp keystore `.jks`.
- `ANDROID_KEYSTORE_PASSWORD`: mật khẩu khoá (`storePassword`).
- `ANDROID_KEY_ALIAS`: bí danh khoá (`keyAlias`).
- `ANDROID_KEY_PASSWORD`: mật khẩu của alias (`keyPassword`).

## Bản phát hành có chữ ký (build thủ công)

Tạo tệp properties ngoài repo với `storeFile`, `storePassword`, `keyAlias`, `keyPassword`, rồi:

```sh
export JAVA_HOME=/opt/android-studio/jbr
LUMUS_KEYSTORE_PROPERTIES=/đường/dẫn/keystore.properties ./gradlew assembleRelease
```

Không đặt biến này thì bản release không ký (tệp `-unsigned.apk`); bản debug không bị ảnh hưởng.
Kết quả ở `app/build/outputs/apk/release/`: `lumus-android-<phiên bản>-arm64-v8a.apk` và `-x86_64.apk`
(versionCode = gốc × 10 + 1 hoặc 2). Kiểm tra bằng `apksigner verify`.

Đăng tải hai tệp này lên GitHub Release. Ứng dụng nhận ra bản Android qua tên tệp
`lumus-android-<phiên bản>-arm64-v8a.apk` khi kiểm tra bản mới. Khi tạo bản phát hành Android
riêng (tag `android-v…`), truyền `--latest=false` (ví dụ `gh release create android-v0.1.0 --latest=false …`)
để `/releases/latest` vẫn trỏ tới bản phát hành đầy đủ cho `install.sh` và `install-macos.sh`.

Đăng nhập Google (Lịch) cần SHA-1 của khoá phát hành (`keytool -list -v -keystore …`)
được đăng ký thành OAuth client loại Android trong Google Cloud, cùng package `io.lumus.android`.

Bản release bật R8 (`app/proguard-rules.pro` giữ JNA, UniFFI và Tesseract).
