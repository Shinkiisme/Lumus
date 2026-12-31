# Lumus cho Android

Ứng dụng Compose (`app/`) trên lõi Rust (`core/`, UniFFI) dùng chung mã với bản desktop.

## Cài đặt

Tải [APK của dự án](../../README.md#tải-về) cho Android 8.0 trở lên. Đa số máy dùng `arm64-v8a`. Chọn `x86_64` nếu thiết bị hoặc trình giả lập dùng kiến trúc đó. Bản cài chưa có trên Google Play. Đối chiếu SHA-256 với `SHA256SUMS` của bản phát hành trước khi mở. Chỉ cấp quyền cài từ nguồn này cho ứng dụng bạn dùng để mở APK, rồi tắt lại sau khi cài. Nếu máy báo có mã độc, dừng cài đặt.

Khi cập nhật, cài đè bản cùng chữ ký để giữ dữ liệu. Bản debug thường có chữ ký khác bản phát hành. Gỡ bản cũ sẽ xoá dữ liệu trên máy.

Khi có bản mới, mở **Cài đặt → Cập nhật ngay**. Lumus tải đúng APK, kiểm tra SHA-256 rồi mở trình cài đặt để bạn xác nhận. Bản 0.11.1 trở về trước không tải được tệp trên 50 MB, nên lần này chạm **Mở trang tải** và cài đè. Muốn kiểm tra thủ công, chạm số phiên bản ở cuối trang **Cài đặt**.

## Lần đầu mở ứng dụng

Chọn khoa (khoa Công nghệ Thông tin chọn thêm chương trình học), rồi **Đăng nhập Courses** hoặc **Để sau**. **Xem thử trước** ở màn hình đầu cho xem ứng dụng mà không đăng nhập. Khi đã có deadline, **Hôm nay** hỏi “Nhắc bạn trước hạn một ngày?” Hộp xin quyền thông báo của Android chỉ hiện sau khi bạn chạm **Bật nhắc**. Ngành được hỏi khi mở **Chương trình đào tạo** lần đầu.

**Cài đặt** nằm gọn trong một màn hình: **Courses**, **Khoa**, **Google và Portal**, **Nhắc nhở và thông báo**, **Nền tối**, **Cỡ chữ**, **Đóm**, **Hướng dẫn sử dụng**, **Góp ý và báo lỗi**. Cuối trang có **Quyền riêng tư**, **Dữ liệu trên máy** (kèm **Thử dữ liệu mẫu**) và số phiên bản. Chuông và bánh răng có ở cả năm mục.

## Hôm nay, thông báo và cập nhật

| Thông báo | Cài đặt |
| --- | --- |
| ![Loại tin, tiêu đề và giờ nhận](../../docs/android-inbox.png) | ![Cài đặt trong một màn hình](../../docs/android-settings.png) |

- Năm mục ở thanh dưới cùng là **Hôm nay**, **Deadline**, **Lịch**, **Môn học** và **Tin trường**. Lịch thi nằm trong **Lịch → Xem tất cả ca thi**.
- Chạm vòng tròn bên trái bài trong **Hôm nay** hoặc **Deadline** để đánh dấu hoàn thành trên máy. Trong **Đã xong**, chạm mũi tên để hoàn tác. Bài đã nộp trên Courses chỉ hiện trạng thái. [Xem Đã xong](../../docs/android-done.png).
- Chạm chuông để xem **Nhắc hạn nộp**, **Diễn đàn** và các loại tin khác. Chạm từng tin để đọc nội dung.

| Hôm nay | Tuần | Deadline |
| --- | --- | --- |
| ![Phòng E202 và hạn nộp](../../docs/android-today.png) | ![Các tiết trong ngày được chọn](../../docs/android-week.png) | ![Bài gần nhất và danh sách theo ngày](../../docs/android-deadline.png) |

- **Đóm** đứng trên vạch thời gian. Chạm để chọc, kéo để ném, giữ rồi thả để đổi nền. Kéo vạch giờ xuống để làm mới. Tắt Đóm trong **Cài đặt**.
- Mỗi học kỳ, mở **Cài đặt → Google và Portal** để lấy thời khoá biểu. Mở [buổi đổi phòng](../../docs/android-change.png) để xem nguồn. Với lịch học cần xác nhận, chọn **Thêm vào lịch** hoặc **Bỏ qua**. Thông báo chung của trường gộp các buổi bị ảnh hưởng vào [một thẻ](../../docs/school-notices.md). Có thể hoàn tác thay đổi đã áp dụng. Buổi đã báo nghỉ được ẩn, chạm **Hiện buổi nghỉ** trong **Lịch** để xem lại. Xem [lịch tháng](../../docs/android-calendar.png), [nền tối](../../docs/android-calendar-dark.png) và [lịch thi](../../docs/android-exams.png).
- Mở [chi tiết deadline](../../docs/android-detail.png), chọn **Nộp bài**, nhập nội dung và chọn tệp. Kiểm tra lại trước khi xác nhận lưu nháp hoặc gửi. Bài FIT chọn nhóm hoặc có cam kết có thể cần đăng nhập thêm trong WebView. Gặp biểu mẫu chưa hỗ trợ, dùng **Mở trên Courses**.
- Hạn tìm trong bài đăng chỉ là gợi ý. Kiểm tra ngày giờ và đoạn trích trước khi chọn **Thêm hạn** hoặc **Xác nhận hạn**. Với tin trường, chọn **Nhắc tôi** để kiểm tra cả PDF nếu có, sau đó xác nhận lưu việc.
- Mở **Cài đặt → Nhắc nhở và thông báo** để chọn mốc nhắc, **Giờ yên lặng** và **Tài liệu và liên kết mới**. Android có thể làm trễ tác vụ nền. Báo thức chính xác dành cho các mốc đã biết. Việc kiểm tra tài liệu và liên kết chạy định kỳ khoảng 30 phút một lần. Lần đầu chỉ ghi nhận. Chạm [Tài liệu mới](../../docs/android-materials.png) → **Mở môn học** để xem các mục mới hoặc đã cập nhật trong [môn đang học](../../docs/android-subjects.png).

## Hỏi Lumus và Quét

Ở năm mục chính, chạm biểu tượng Đóm phía dưới bên phải để mở **Hỏi Lumus**. Nút ẩn khi bạn cuộn xuống và hiện lại khi cuộn lên. Nhắn tiếp ngay trong ô nhập hoặc chọn **Chat mới** để đổi chủ đề.

Chạm micro trong ô tìm kiếm hoặc **Hỏi Lumus** để đọc thay vì gõ. Sau lần tải bộ nghe tiếng Việt (37 MB), Lumus chép lời ngay trên máy và lọc kết quả khi bạn nói. Trong cuộc trò chuyện, câu được gửi ngay khi bạn nói xong. Âm thanh không được lưu hay gửi đi. Nhấn giữ biểu tượng Lumus ngoài màn hình chính để mở thẳng Hỏi Lumus hoặc nói ngay.

**Nhờ Lumus đổi lịch:** nhắn hoặc nói “dời Kỹ năng mềm sang thứ sáu 1 giờ chiều”, “thêm việc mua sách tối mai 8h”. Lumus đưa ra một thẻ với **Đồng ý**, **Sửa** và **Thôi**, nhắn tiếp để chỉnh thẻ. Khi có nhiều cách hiểu, chọn một cách rồi xem lại trước khi đồng ý. Mỗi lần lưu đều có **Hoàn tác**. Mở Hỏi Lumus từ trang chi tiết của một buổi học, ca thi hoặc bài thì “buổi này” là mục đó. Bộ đọc nằm sẵn trong APK (khoảng 118 MB cho ARM64, 129,5 MB cho x86_64) nên chạy được khi không có mạng. Xem [số đo và giới hạn](../../docs/command-reader.md). **Xem thử trước** chỉ minh hoạ giao diện và chặn thao tác sửa lịch.

**Sửa bằng tay:** mở một buổi học, ca thi hoặc bài rồi chạm **Sửa** để đổi ngày, giờ, phòng, cho nghỉ một buổi hoặc đặt lời nhắc. Với bài của môn, bạn đặt mốc của riêng mình, hạn thật vẫn giữ nguyên. **Về giờ của trường** đưa lại giờ ban đầu. Thay đổi chỉ lưu trên máy này.

| Nhờ bằng một câu | Sửa bằng tay | Thông báo của trường |
| --- | --- | --- |
| ![Thẻ dời buổi học chờ đồng ý](../../docs/android-command.png) | ![Khung sửa buổi học](../../docs/android-edit.png) | ![Một thẻ cho các buổi nghỉ theo thông báo của trường](../../docs/android-notice.png) |

**Hỏi Lumus** dùng dữ liệu đã lưu trên máy. Thử hỏi “Có tin học phí tuần này?” rồi nhắn tiếp “Còn tuần trước?”. Để giới hạn nguồn, hỏi “Thông báo có tin học phí nào?”. Lumus tìm thông báo, không xác nhận số tiền còn nợ hay trạng thái thanh toán.

Chọn **Quét** ở đầu cuộc trò chuyện, chọn ảnh, chụp ảnh hoặc dán văn bản. Kiểm tra môn học, ngày đăng và hạn trước khi lưu. Bạn cũng có thể chia sẻ ảnh từ ứng dụng khác sang Lumus.

Trong **Tin trường**, mở bài rồi chạm **Nhắc tôi** để xem hạn đọc được trước khi lưu. Khi nộp bài, **Kiểm tra bài nộp** so tệp bạn chọn với yêu cầu trong đề.

| Tin trường | Quét | Kiểm tra bài nộp |
| --- | --- | --- |
| ![Bài đăng ký học phần với nút Nhắc tôi](../../docs/android-news-open.png) | ![Kết quả quét có ngày và giờ](../../docs/android-scan-result.png) | ![Còn thiếu báo cáo PDF](../../docs/android-submit-check.png) |

## Google Classroom

Sau khi chọn khoa và chương trình, mở **Cài đặt → Google và Portal → Google Classroom**, kết nối tài khoản học viên và cấp quyền xem lớp cùng bài tập. Quyền xem tài liệu và bài đăng của lớp là tuỳ chọn. Nếu chưa cấp, chọn **Cấp thêm quyền** trong cùng mục. Bạn có thể dùng Classroom độc lập với Courses và Google Calendar. Mỗi máy kết nối một tài khoản.

- Trong **Quản lý lớp**, chọn **Tự động** để Lumus xét mã học kỳ, ngày tạo lớp, ngày đăng bài và hạn sắp tới. **Theo dõi** giữ lớp đang hoạt động qua các kỳ. **Tắt** ẩn lớp và dừng nhắc trên máy này. Các lớp lưu trữ trên Google không được nhắc. Lớp cũ ở chế độ tự động vẫn được kiểm tra để phát hiện bài mới.
- Mở **Môn học** để xem cả bài chưa đặt hạn. Chọn bài để mở trên Classroom và nộp tại đó. Bài có hạn xuất hiện theo bộ lọc của **Hôm nay**, **Deadline** và lịch trong Lumus. Lumus không xuất bài Classroom sang Google Calendar.
- Tài liệu, bài đăng và tệp đính kèm của lớp đang theo dõi nằm trong mục liên kết của môn, mở trong trình duyệt. Xem [tài liệu Classroom](../../docs/android-subject-classroom.png) và [cách cấp thêm quyền](../../docs/android-classroom-missing.png).
- Lumus kiểm tra định kỳ khi tác vụ nền được phép chạy. Sau lần đồng bộ thành công, bài đã nộp hoặc đã trả không còn được nhắc. Huỷ nộp trước hạn sẽ mở lại các mốc nhắc còn lại. Khi gặp lỗi, xem thời gian cập nhật gần nhất và kiểm tra trực tiếp trên Classroom.
- **Ngắt kết nối** xoá dữ liệu, lựa chọn lớp và nhắc Classroom trên máy này. Nếu cần, bạn có thể [thu hồi quyền của Lumus tại Google](https://myaccount.google.com/connections). Thao tác thu hồi trên Google có thể ảnh hưởng đến cả Calendar.

Khi tự dựng ứng dụng, bật [Google Classroom API](https://console.cloud.google.com/apis/library/classroom.googleapis.com) trong dự án Google Cloud và khai báo `openid`, `email`, `classroom.courses.readonly`, `classroom.coursework.me.readonly`, `classroom.courseworkmaterials.readonly` và `classroom.announcements.readonly` (hai quyền cuối là tuỳ chọn với học viên). Google có thể mô tả quyền đọc bài tập bao gồm cả điểm. Lumus chỉ yêu cầu mã bài và trạng thái khi đọc bài nộp. Dùng Google Play Services với OAuth client Android khớp tên gói và SHA-1 của khoá ký bản đang chạy. Đăng ký riêng chứng thư debug khi cần thử bản debug. Tác vụ nền chỉ dùng quyền đã cấp. Khi cần cấp lại quyền, mở Cài đặt để kết nối lại.

## Google Calendar

Mở **Cài đặt → Google và Portal → Google Calendar**. Chọn ít nhất một mục trước khi bấm **Kết nối**. Trên Android, bật các công tắc cần dùng ở **Mục đồng bộ**. Có bốn nhóm gồm **Lịch học**, **Lịch thi**, **Hạn nộp** và **Việc riêng**. Nếu **Kết nối** bị mờ, kiểm tra xem có mục nào đang bật. Chọn cùng tài khoản và lịch Lumus trên các thiết bị.

| Hỏi Lumus | Tin trường |
| --- | --- |
| ![Hỏi lịch học](../../docs/android-chat.png) | ![Tin trường mẫu](../../docs/android-news.png) |

Trong **Cài đặt → Hướng dẫn sử dụng**, có một bài ngắn cho mỗi mục ở thanh dưới cùng, kèm nguồn dữ liệu, thông báo và cách xử lý lỗi thường gặp. Xem thêm giao diện tối của [cuộc trò chuyện](../../docs/android-chat-dark.png).

Xem hướng dẫn [Hỏi Lumus và Quét](../../docs/android-guide-chat.png) và [nguồn dữ liệu](../../docs/android-guide-google.png).

## Xoá dữ liệu

Trong **Cài đặt → Dữ liệu trên máy**, **Đăng xuất tất cả** giữ lại tài liệu, việc cá nhân và tin đã lưu. **Đăng xuất và xoá dữ liệu trên máy** xoá cả các mục này, PDF trường, nội dung đã nhận dạng, thông báo và thiết lập. Gỡ ứng dụng trong cài đặt Android cũng xoá dữ liệu riêng và dừng nhắc. Bài trên Courses và lịch trên Google vẫn còn.

## Dựng và kiểm tra

Từ `apps/android`, dùng JDK 21, Android SDK 37.1, Build Tools 36.0.0, NDK 30.0.16248370, Rust stable và `cargo-ndk`. Đặt `ANDROID_HOME` trỏ đến SDK. Xem [cấu hình CI](../../.github/workflows/android.yml).

```sh
rustup target add aarch64-linux-android x86_64-linux-android
python3 ../../scripts/command/runtime.py --host --out core/target/ort
export LUMUS_TEST_ORT_DIR="$PWD/core/target/ort"
(cd core && cargo fmt --check && cargo test --locked)
(cd core && cargo clippy --locked --all-targets -- -D warnings)
./gradlew :app:testDebugUnitTest :app:assembleDebug
```

Gradle dùng Python 3 để lấy AAR đã khoá mã băm trên máy dựng và chỉ trích thư viện cho hai ABI được hỗ trợ. Để thử lệnh qua UniFFI, dùng máy ảo riêng đã bật chế độ máy bay và chạy `./gradlew :app:connectedDebugAndroidTest`. Bài kiểm tra tạo thẻ và huỷ, giữ nguyên lịch.

Gradle tạo thư viện cho cả hai kiến trúc và mã Kotlin của UniFFI. Bản debug nằm trong `app/build/outputs/apk/debug/`. Để chụp ảnh trên trình giả lập riêng, đặt ngày 28/12/2026 và múi giờ Việt Nam trước khi chọn **Xem thử trước**. Khi đang xem dữ liệu mẫu, có thể chọn cảnh bằng `adb shell am start -n io.lumus.android/.MainActivity --activity-single-top --es capture today`, rồi `adb exec-out screencap -p > today.png`. Các cảnh khác nằm trong `prepareCapture` của [LumusModel.kt](app/src/main/java/io/lumus/android/LumusModel.kt).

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

Không đặt biến này thì bản release không ký (tệp `-unsigned.apk`). Bản debug không bị ảnh hưởng.
Kết quả ở `app/build/outputs/apk/release/`: `lumus-android-<phiên bản>-arm64-v8a.apk` và `-x86_64.apk`
(versionCode = gốc × 10 + 1 hoặc 2). Kiểm tra bằng `apksigner verify`.

Đăng tải hai tệp này lên GitHub Release. Ứng dụng nhận ra bản Android qua tên tệp
`lumus-android-<phiên bản>-arm64-v8a.apk` khi kiểm tra bản mới. Khi tạo bản phát hành Android
riêng (tag `android-v…`), truyền `--latest=false` (ví dụ `gh release create android-v0.1.0 --latest=false …`)
để `/releases/latest` vẫn trỏ tới bản phát hành đầy đủ cho `install.sh` và `install-macos.sh`.

Đăng nhập Google (Lịch) cần SHA-1 của khoá phát hành (`keytool -list -v -keystore …`)
được đăng ký thành OAuth client loại Android trong Google Cloud, cùng package `io.lumus.android`.

Bản release bật R8 (`app/proguard-rules.pro` giữ JNA, UniFFI và Tesseract).
