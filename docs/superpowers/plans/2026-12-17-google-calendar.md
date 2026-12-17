# Google Calendar trên desktop và Android Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Đồng bộ hai chiều sự kiện cá nhân trong lịch Lumus và cài bản cập nhật lên vivo.

**Architecture:** Dùng Rust cho dữ liệu, so sánh và hàng đợi trên cả hai nền tảng. Iced và Compose quản lý kết nối, hiển thị và quyết định của người dùng. Mỗi nền tảng tự cấp quyền cho cùng dự án Google, không chuyển mã đăng nhập giữa thiết bị.

**Tech Stack:** Rust, serde, chrono, reqwest, Iced, UniFFI, Kotlin, Compose, WorkManager và Google Calendar.

**Spec:** [Đặc tả đã duyệt](../specs/2026-12-17-google-calendar-design.md)

## Global Constraints

- Giữ khoảng đồng bộ hiện hành từ hôm qua đến hết 35 ngày tới theo múi giờ địa phương.
- Chỉ đọc và ghi sự kiện trong lịch Lumus đã liên kết. Không ghi mã truy cập, liên kết riêng hoặc nội dung lịch vào log.
- Không đồng bộ thông tin đăng nhập Courses, tài liệu, trạng thái đọc hay hồ sơ học tập.
- Không đưa thông tin bí mật của desktop vào APK. Không xoá lịch trên Google.
- Không gỡ ứng dụng hay xoá dữ liệu. Không dùng lịch thật để thử xoá.
- Không đổi nhánh hoặc commit. Bảo toàn các thay đổi đã có trong workspace.

## Review Focus

1. Máy thứ hai thiếu Portal hoặc Courses không được xoá lịch của máy đầu.
2. Hai lịch trùng tên hoặc đổi tài khoản không được trộn sự kiện.
3. Mất mạng sau khi Google nhận yêu cầu tạo không được tạo bản sao khi thử lại.
4. Huỷ một lần trong chuỗi không được huỷ cả chuỗi. Sự kiện cả ngày không trượt ngày khi đổi múi giờ.
5. Thay đổi đồng thời hoặc thu hồi quyền giữ bản sửa cục bộ và không ghi đè thay đổi từ xa.

---

## Phạm vi tệp và kiểm thử

Từ gốc repo, D là apps/desktop/src, R là apps/android/core/src, K là apps/android/app/src/main/java/io/lumus/android, T là apps/android/app/src/test/java/io/lumus/android. D/gcal.rs giữ kết nối desktop. D/gcal/sync.rs mới chứa logic độc lập với Iced, dùng lại qua R/ui.rs. D/gcal/remote.rs mới xử lý giao tiếp với Google. R/book/google.rs nối UniFFI với Kotlin. Các bước dùng cùng một bộ kiểm thử Rust cho hai nền tảng.

Chạy từ gốc repo sau mỗi bước có thay đổi tương ứng. Kiểm tra ca mới thất bại đúng lý do trước khi sửa, sau đó phải chạy được và đạt. Chỉ dùng dữ liệu giả ở các bài kiểm thử tự động.

```bash
desktop_tests() { (cd apps/desktop && cargo test -q gcal); }
core_tests() { (cd apps/android/core && cargo test -q); }
android_tests() { (cd apps/android && JAVA_HOME=/opt/android-studio/jbr ./gradlew -q testDebugUnitTest); }
```

### 1. Nhận diện nguồn và chuyển dữ liệu cũ

Sửa D/gcal.rs, tạo D/gcal/sync.rs và nối R/ui.rs. Kiểm thử ngay trong mô-đun Rust.

- [ ] Thêm kiểm thử cho dữ liệu cũ, hai lịch cùng tên và tài khoản thay đổi. Chạy desktop_tests. Dùng định danh bền vững cho tài khoản, lịch, sự kiện và lần lặp. Không lấy tên lịch hoặc email hiển thị làm khoá.
- [ ] Bổ sung trạng thái có mặc định tương thích trong State. Lưu phiên bản gốc, phiên bản Google, hàng đợi và các mục chờ xử lý theo từng tài khoản. Phân biệt trạng thái chưa kết nối với lỗi đọc tệp. Đọc cả dấu lumus và courseflow. Nếu thiếu danh tính, giữ cấu hình xuất cũ và yêu cầu xác minh trước khi nhập hoặc đổi đích.
- [ ] Dùng quy tắc dưới đây trước mọi thao tác ghi. Không tự chọn lịch trùng tên hoặc ghi vào lịch khác.

```rust
#[derive(Debug, PartialEq, Eq)]
struct Target { account: String, calendar: String }
fn writable(verified: Option<&Target>, target: &Target) -> bool {
    !target.account.is_empty() && !target.calendar.is_empty() && verified == Some(target)
}
#[test]
fn only_verified_destination() {
    let target = |a: &str, c: &str| Target { account: a.into(), calendar: c.into() };
    let a = target("a", "one");
    assert!(writable(Some(&a), &a));
    assert!(!writable(Some(&a), &target("b", "one")));
    assert!(!writable(Some(&a), &target("a", "two")));
    assert!(!writable(None, &a));
}
```

- [ ] Chạy desktop_tests và core_tests. Mở lại mẫu google-calendar.json trước nâng cấp và xác nhận giữ calendar, subject_colors và thời điểm đồng bộ.

### 2. Đọc lịch và chuẩn hoá thời gian

Tạo D/gcal/remote.rs. Chuyển phần phân trang của existing và cơ chế gọi HTTP từ D/gcal.rs sang phần dùng chung. Kiểm thử bằng phản hồi giả trong remote.rs.

- [ ] Mô phỏng danh sách lịch nhiều trang, trang sự kiện thứ hai lỗi, bộ đệm cũ chứa sự kiện ngoài, sự kiện chuyển ra khỏi khoảng và quyền bị thu hồi. Giữ bản lưu cũ nếu không hoàn tất mọi trang.
- [ ] Chỉ tải sự kiện trong lịch Lumus đã chọn. Tải cả sự kiện tạo bằng tay. Giữ ID gốc, ID chuỗi, giờ gốc của lần lặp, trạng thái, phiên bản, thời lượng, tên, nơi, liên kết, ngày bắt đầu và ngày kết thúc không bao gồm. Lịch theo giờ được chuyển sang giờ địa phương khi hiển thị. Sự kiện cả ngày giữ ngày nguyên bản.
- [ ] Kiểm tra khoảng giao nhau theo quy tắc dưới đây. Tách lần lặp bị huỷ khỏi khoá của chuỗi. Không suy ra xoá chỉ vì bỏ lọt một lần lặp.

```rust
fn overlaps<T: Ord>(start: T, end: T, from: T, until: T) -> bool {
    start < until && end > from
}
#[test]
fn exclusive_calendar_end() {
    assert!(overlaps(4, 6, 5, 7));
    assert!(!overlaps(4, 5, 5, 7));
    assert!(!overlaps(7, 8, 5, 7));
}
```

- [ ] Chạy desktop_tests và core_tests với mẫu qua nửa đêm, ngày nhuận, chuyển giờ mùa hè, ngày cuối của sự kiện cả ngày và một lần lặp được dời riêng.

### 3. Hợp nhất và ghi an toàn

Sửa D/gcal.rs, D/gcal/sync.rs, D/gcal/remote.rs, D/personal.rs, R/book/personal.rs. Kiểm thử bằng máy chủ giả trên loopback hoặc hàm truyền phản hồi giả, không dùng Google thật.

- [ ] Thay vòng xoá các mục còn thừa trong push bằng so sánh ba phiên bản. Tách lý do gỡ do nộp bài, kết thúc môn, xoá có chủ đích và dữ liệu chưa tải. Đối chiếu nội dung thực thay vì chỉ dùng hash đã ghi lên Google.
- [ ] Dùng logic sau khi đã xác minh đích. Missing chỉ là chưa có dữ liệu. Chỉ đánh dấu Deleted khi có xác nhận xoá theo đúng ID và phiên bản. Khi hai phía giống nhau, chỉ cập nhật mốc.

```rust
#[derive(Debug, PartialEq)]
enum Decision { Wait, Keep, Import, Export, Ask }
fn decide(complete: bool, school: bool, local: bool, remote: bool, equal: bool) -> Decision {
    match (complete, school, local, remote, equal) {
        (false, ..) => Decision::Wait,
        (_, _, _, _, true) => Decision::Keep,
        (_, true, _, true, _) | (_, _, true, true, _) => Decision::Ask,
        (_, _, _, true, _) => Decision::Import,
        (_, _, true, _, _) => Decision::Export,
        _ => Decision::Keep,
    }
}
#[test]
fn never_overwrite_uncertain_changes() {
    assert_eq!(decide(false,false,true,false,false), Decision::Wait);
    assert_eq!(decide(true,true,false,true,false), Decision::Ask);
    assert_eq!(decide(true,false,true,true,false), Decision::Ask);
    assert_eq!(decide(true,false,false,true,false), Decision::Import);
    assert_eq!(decide(true,false,true,false,false), Decision::Export);
}
```

- [ ] Lưu ý định ghi bằng reminders::save trước khi gửi. Dùng event_id ổn định. Nếu kết quả tạo không rõ, đọc lại theo ID và so nội dung trước khi thử tiếp. Thay PUT toàn bộ bằng sửa các trường thuộc Lumus có kiểm tra phiên bản. Xung đột yêu cầu đọc lại và đưa ra lựa chọn. Không gửi yêu cầu ghi nào tới lịch ngoài.
- [ ] Tách sự kiện có thời lượng khỏi việc riêng có hạn. Lưu liên kết ID việc với ID Google qua lần khởi động lại. Giữ trạng thái hoàn thành, ghi chú, chủ đề và nguồn tin khi sửa giờ. Giữ trường khách mời và họp trực tuyến. Lựa chọn chỉnh một lần hoặc cả chuỗi phải xác định đích cụ thể trước khi gửi.
- [ ] Chạy cả hai bộ Rust. Kiểm tra số lần tạo bằng 1 khi giả lập mất phản hồi, số lần ghi lịch khác bằng 0, hàng đợi vẫn còn sau lỗi ghi và thay đổi không bị xoá khi thiết bị thứ hai thiếu dữ liệu trường.

### 4. Kết nối, chọn lịch và quyền trên hai nền tảng

Sửa D/gcal.rs, D/ui.rs, R/ui.rs, R/platform.rs, R/api.rs, K/AndroidHost.kt, K/MainActivity.kt, K/LumusModel.kt, K/Screens.kt và apps/android/app/build.gradle.kts. Tạo R/book/google.rs, K/GoogleCalendar.kt và T/GoogleCalendarTest.kt. Kiểm tra cấu hình OAuth trước khi chọn phiên bản SDK. Không sửa tệp Kotlin sinh tự động.

- [ ] Kiểm tra gói io.lumus.android và chứng thư ký của APK với cấu hình Android đã được cấp trong dự án Google. Xác nhận cùng dự án với desktop bằng lịch thử. Chỉ kiểm tra sự hiện diện cấu hình, không hiển thị mã bí mật. Nếu chưa có cấu hình thì kiểm tra đường lỗi trên máy và tiếp tục build.
- [ ] Giữ luồng đăng nhập desktop. Android dùng trình cấp quyền Google trên thiết bị. Mọi yêu cầu cần giao diện đều do người dùng khởi tạo. Không mở màn đăng nhập từ Worker. Đọc danh sách lịch để nhận diện lịch Lumus. Chỉ yêu cầu quyền sự kiện trong phạm vi lịch do ứng dụng tạo.
- [ ] Nối giao diện chọn lịch Lumus đã liên kết, đồng bộ ngay, thời điểm thành công, lỗi và ngắt kết nối. Không dùng lại hành vi xoá lịch khi ngắt kết nối. Kiểm tra bộ lọc ID bên Rust và phía hiển thị.

Kiểm thử nâng cấp với hai lịch trùng tên và trùng mã sự kiện. Chỉ giữ sự kiện của lịch đã liên kết khi đọc bộ đệm cũ.

- [ ] Chạy desktop_tests, core_tests, android_tests. Kiểm tra huỷ hộp thoại quyền, đổi tài khoản, mất quyền và lịch trùng tên. Không chuyển tài khoản khi chỉ đổi địa chỉ hiển thị.

### 5. Lịch, Hôm nay, chỉnh sửa và xử lý xung đột

Sửa D/planner.rs, D/ui.rs, D/personal.rs, K/Calendar.kt, K/Timetable.kt, K/Tabs.kt, K/Forms.kt, K/LumusModel.kt và T/CalendarTest.kt.

- [ ] Hợp nhất danh sách theo ID liên kết, giữ sự kiện trùng giờ khác ID và chỉ hiện một lần cho việc Lumus đã xuất. Dùng ký hiệu Việc riêng và hiển thị tên lịch nguồn. Sắp sự kiện cả ngày trước các sự kiện theo giờ. Hiển thị trên mọi ngày giao nhau. Không thêm sự kiện ngoài vào Deadline hoặc gửi nhắc trùng.
- [ ] Cho tạo, sửa, xoá có xác nhận với sự kiện cá nhân trong lịch Lumus. Sự kiện trường chỉ cho chọn bản gốc hoặc ngoại lệ cá nhân, không ghi vào trường. Khi xung đột, hiển thị hai phiên bản và giữ bản chưa chọn cho tới khi lưu thành công.
- [ ] Thử hai sự kiện cùng giờ trong lịch Lumus. Giữ cả hai khi mã sự kiện khác nhau.

- [ ] Chạy android_tests và desktop_tests. Thử lịch tuần, tháng, Hôm nay, sáng tối, màn hẹp, bàn phím và quay về đúng ngày sau chỉnh sửa.

### 6. Đồng bộ nền, tài liệu và cài vivo

Sửa D/reminders.rs, D/gcal.rs, K/ReminderWorker.kt, K/LumusModel.kt, README.md, apps/desktop/README.md và nội dung quyền lịch liên quan trong site/privacy/index.html nếu đang mô tả quyền cũ.

- [ ] Dùng khoá đồng bộ chung giữa đồng bộ thủ công và nền. Không bỏ qua lượt đọc vì digest cục bộ không đổi. Không tăng mốc thành công khi lỗi. Kiểm tra bộ lập lịch không hỏi quyền trong nền và tải lại dữ liệu khi quay về app.
- [ ] Cập nhật hướng dẫn kết nối hai thiết bị, quyền được cấp, độ trễ, xung đột và tác dụng ngắt kết nối. Ghi rõ các giới hạn đã xác minh. Kiểm tra build sạch lỗi và đếm kết quả thực tế.

```bash
(cd apps/desktop && cargo test -q && cargo clippy -q --all-targets -- -D warnings && cargo build -q)
(cd apps/android/core && cargo test -q && cargo clippy -q --all-targets -- -D warnings)
(cd apps/android && JAVA_HOME=/opt/android-studio/jbr ./gradlew -q testDebugUnitTest assembleDebug)
git diff --check
```

- [ ] Sau kiểm thử máy ảo, báo người dùng mở khoá vivo. So thời điểm cài đầu trước và sau cài đè. Nếu bị từ chối, không gỡ app. Chỉ mở Lumus sau khi cài thành công.

```bash
phone() { /mnt/data/Android/platform-tools/adb -s 10CFCN0CQ9004JZ "$@"; }
phone shell dumpsys package io.lumus.android | grep -E 'firstInstallTime|lastUpdateTime'
phone install -r apps/android/app/build/outputs/apk/debug/app-debug.apk &&
phone shell am start -W -n io.lumus.android/.MainActivity
phone shell dumpsys package io.lumus.android | grep -E 'firstInstallTime|lastUpdateTime'
```

- [ ] Kiểm tra crash từ thời điểm cập nhật, sự hiện diện tệp đăng nhập và Portal. Chỉ sau khi người dùng cấp quyền, thử hai chiều bằng lịch thử và sự kiện thử. Đối chiếu số bản ghi, phục hồi sau ngoại tuyến, phạm vi lịch được đồng bộ và xác nhận ngừng đồng bộ khi ngắt kết nối. Báo riêng trạng thái cài đặt và các đường đồng bộ chưa kiểm chứng.
