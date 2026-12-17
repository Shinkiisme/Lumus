# Lumus Android đợt 1 và 2 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Hoàn thiện thao tác hằng ngày và lịch tổng hợp trên Android, giữ lựa chọn của người dùng khi có tin mới.

**Architecture:** Mở rộng lõi Rust hiện có qua UniFFI. LumusModel đọc dữ liệu trên luồng IO và cấp trạng thái cho năm tab Compose. Hai đợt có thể kiểm thử độc lập bằng cách chạy bước 9 sau mỗi đợt.

**Tech Stack:** Rust, UniFFI, Kotlin, Compose, WorkManager, Gradle, JUnit.

**Spec:** [Đặc tả đã duyệt](../specs/2026-12-17-lumus-android-design.md)

## Global Constraints

- Giữ năm tab hiện có, giao diện sáng và tối, cỡ chữ hệ thống và cách nhập ngày giờ hiện tại.
- Không dùng dấu chấm giữa để ngăn cách thông tin.
- Mỗi đợt phải dùng được với dữ liệu đã lưu của bản Android trước. Không yêu cầu đăng nhập lại.
- Hai nền tảng dùng chung quy tắc Rust, mỗi thiết bị lưu dữ liệu riêng.
- Không ghi đè dữ liệu đang có nếu đọc tệp thất bại. Không ghi thông tin đăng nhập vào log.
- Không thêm tab, không chuyển giao diện Iced sang Android, không thêm dịch vụ máy chủ.
- Không commit, đổi nhánh, xoá dữ liệu hoặc cài lên điện thoại trong kế hoạch này.

## Review Focus

1. Môn trùng tên ở hai nguồn và chữ Việt dạng tổ hợp vẫn tìm đúng, nhóm riêng.
2. Hai thông báo cùng giây giữ trạng thái riêng sau khi mở lại.
3. Đổi môn trong lúc tải không làm tiến độ hoặc tệp xuất hiện ở môn khác.
4. Chuyển tháng nhanh qua năm nhuận không để kết quả cũ thay khoảng mới.
5. Sau khi người dùng sửa hạn bằng tay, hoàn tác cũ không thể ghi đè hạn mới.

---

## Đường dẫn và cách chạy

Từ gốc repo, dùng các thư mục sau trong mọi bước. Tên tệp sau dấu / trong kế hoạch tính từ biến tương ứng.

```bash
export JAVA_HOME=/opt/android-studio/jbr
A=apps/android
K=$A/app/src/main/java/io/lumus/android
T=$A/app/src/test/java/io/lumus/android
R=$A/core/src
D=apps/desktop/src
kt() { (cd "$A" && ./gradlew -q testDebugUnitTest "$@"); }
core() { (cd "$A/core" && cargo test -q "$@"); }
desk() { (cd apps/desktop && cargo test -q "$@"); }
```

Mỗi bước chạy kiểm thử trước khi thêm hàm phải thất bại đúng vì hàm chưa có hoặc hành vi hiện tại chưa đáp ứng. Sau khi sửa, chạy lại cùng lệnh, yêu cầu có ca được thực thi và không có lỗi. Đọc diff tại từng mốc để giữ thay đổi có sẵn. Không sửa mã Kotlin do UniFFI sinh. Dùng import org.junit.Assert.* trong các lớp test và java.time.* cho CalendarTest.

## Đợt 1

### 1. Tìm kiếm và nhóm Deadline

Sửa K/Agenda.kt, K/Tabs.kt, K/Subjects.kt, K/Screens.kt, T/AgendaTest.kt. Dùng SearchField của K/Parts.kt và sections(items, now, zone) hiện có.

- [ ] Thêm vào AgendaTest và chạy `kt --tests '*AgendaTest*'`.

```kotlin
@Test fun searchAndGrouping() {
    assertEquals("do an", searchKey("Đồ Án"))
    val due = at(18, 12)
    val rows = listOf(item(1, due), item(2, due, site = "hcmus"), item(3, due, site = PERSONAL))
    assertEquals(3, byCourse(rows).size)
    assertTrue(sections(rows, due, zone).isEmpty())
}
```

- [ ] Thêm các hàm thuần, giữ thứ tự hạn gần trước.

```kotlin
fun searchKey(value: String): String =
    java.text.Normalizer.normalize(value.trim().lowercase(), java.text.Normalizer.Form.NFD)
        .replace(Regex("\\p{M}+"), "").replace('đ', 'd')

fun byCourse(items: List<Deadline>): Map<Pair<String, String>, List<Deadline>> =
    items.sortedBy { it.due }.groupBy { it.site to if (it.site == PERSONAL) "Việc riêng" else it.course }
```

- [ ] Mở SearchField từ nút tìm của từng tab. Lọc sau bộ lọc học kỳ, trạng thái hoặc ngày, trước khi nhóm. Dùng `searchKey(text).contains(searchKey(query))` với title/course, name/short/listCode hoặc name/class/place/options.details. Dùng cả mã môn khi dữ liệu có sẵn. Xoá truy vấn khi đóng tìm kiếm, hiện “Không tìm thấy kết quả” khi lọc rỗng.
- [ ] Dùng `byCourse(sections(items, now).flatMap { it.items })` khi chọn Theo môn. Mặc định Theo ngày. Giữ thao tác mở bài, hiện ngày giờ trên mỗi dòng theo môn và tên nguồn cho môn trùng tên.
- [ ] Chạy lại kt, thử gõ “he dieu hanh”, xoá truy vấn và kiểm tra bàn phím không che hàng cuối.

### 2. Nhớ tab

Sửa K/LumusApp.kt, K/LumusModel.kt, K/MainActivity.kt và T/AgendaTest.kt.

- [ ] Chạy kt với ca sau.

```kotlin
@Test fun restoreTabSafely() {
    assertEquals(Tab.TODAY, restoredTab("removed"))
    assertEquals(Tab.TODAY, restoredTab(null))
    assertEquals(Tab.EXAMS, restoredTab("EXAMS"))
}
```

- [ ] Thêm `fun restoredTab(name: String?): Tab = Tab.entries.firstOrNull { it.name == name } ?: Tab.TODAY`. Dùng preferences hiện tại của LumusApp với `preferences.edit().putString("lastTab", tab.name).apply()` khi người dùng chọn tab.
- [ ] Khởi động theo thứ tự thiết lập bắt buộc, đích thông báo đang chờ, rồi `selectTab(restoredTab(savedName))`. Không để tải bất đồng bộ tự chuyển tab sau khi người dùng đã chạm.
- [ ] Chạy kt, mở lại từng tab sau khi đóng app và thử mở thông báo khi tab lưu là Môn học.

### 3. Kết thúc và mở lại môn

Sửa D/subjects.rs và R/book/subjects.rs, K/Subjects.kt, K/LumusModel.kt. Kiểm thử trong D/subjects.rs. Dùng Ended::load, contains, toggle và hidden. R/book/portal.rs đã lọc bằng Ended.

- [ ] Thêm ca dưới đây, chạy `desk ended_scope`. Kiểm tra riêng trên Android rằng SubjectInfo hiện chưa trả trạng thái.

```rust
#[test]
fn ended_scope() {
    let day = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
    let mut ended = Ended::default();
    ended.toggle("26-27/1".into(), "CSC", day, true).unwrap();
    assert!(ended.hidden("26-27/1", "CSC", day));
    assert!(!ended.hidden("26-27/2", "CSC", day));
    assert!(!ended.hidden("26-27/1", "CSC", day.pred_opt().unwrap()));
    ended.toggle("26-27/1".into(), "CSC", day, true).unwrap();
    assert!(!ended.hidden("26-27/1", "CSC", day));
}
```

- [ ] Thêm `ended: bool` vào SubjectInfo và export `subject_set_ended(id: String, ended: bool) -> std::result::Result<(), LumusError>`. Tra id trong danh mục hiện tại và lấy `let (term, code) = subject.end_key();` để dùng khoá của desktop. Không dùng chuỗi trống để ẩn lịch. Dưới khoá ghi, chỉ gọi toggle khi trạng thái cần thay đổi.

```rust
let mut saved = Ended::load()?;
if saved.contains(&term, code) != ended {
    saved.toggle(term, code, Local::now().date_naive(), false)?;
}
```

- [ ] Sau xác nhận trong chi tiết môn, gọi `subjectSetEnded(info.id, !info.ended)` qua io, tải lại danh mục cục bộ và buổi học đang hiển thị. Giữ nguyên màn chi tiết và báo lỗi nếu không lưu được.
- [ ] Chạy desk ended_scope, core và kt. Trên dữ liệu thử kiểm tra cả học bù, môn thiếu mã, mở lại và không đổi lịch thi hoặc tài liệu.

### 4. Tiến độ và hai PDF của trường

Sửa R/book/subjects.rs, R/platform.rs, D/school.rs, K/AndroidHost.kt, K/LumusModel.kt, K/Subjects.kt, K/Tabs.kt và T/AgendaTest.kt. Trong A/app/src/main/res/xml/files.xml giữ materials và thêm `<files-path name="school" path="data/school/" />`. Chỉ cấp quyền đọc URI của PDF được chọn.

- [ ] Chạy kt với ca sau và `desk only_complete_authorized_files` để giữ bảo vệ tệp cũ.

```kotlin
@Test fun progressBelongsToOneFile() {
    assertNull(progressFor("b", "a", 5uL, 10uL))
    assertNull(progressFor("a", "a", 0uL, 0uL))
    assertEquals(0.5f, progressFor("a", "a", 5uL, 10uL))
}
```

- [ ] Thêm callback Host `download_progress(subject: String, index: u32, bytes: u64, total: u64)` cho AndroidHost và mọi Host giả. Thay `download(&item, |_| {})` bằng callback chuyển số byte và item.doc.bytes. Giữ kiểm tra kích thước, phiên đăng nhập và tệp tạm trong D/subjects.rs.
- [ ] Chỉ hiển thị cho dòng đang tải theo khoá môn và chỉ số. Xoá trạng thái trong finally, bỏ qua kết quả nếu đã chuyển môn. Với dòng đang tải chưa biết dung lượng, dùng thanh vô định.

```kotlin
fun progressFor(active: String, key: String, bytes: ULong, total: ULong): Float? =
    if (active != key || total == 0uL) null else (bytes.toFloat() / total.toFloat()).coerceIn(0f, 1f)
```

- [ ] Trong D/school.rs thêm export chỉ cho mobile `school_pdf(curriculum: bool) -> std::result::Result<String, crate::api::LumusError>`. Dùng năm tuyển sinh từ dữ liệu tin trường như desktop. Không suy đoán năm hiện tại. Khi thiếu ngành hoặc khoá, trả thông báo của document.

```rust
let kind = if curriculum { Kind::Curriculum } else { Kind::Plan };
let doc = kind.document(&Studies::saved(), year)?;
let dir = folder();
let path = doc.path(&dir);
if let Err(error) = doc.refresh(&dir, true) {
    if !path.is_file() { return Err(error.into()); }
}
Ok(path.to_string_lossy().into_owned())
```

- [ ] Thêm “Kế hoạch năm học” tại Lịch thi và “Chương trình đào tạo” tại Môn học. Gọi schoolPdf trên IO khi chạm rồi dùng cơ chế mở PDF hiện có. Kiểm tra đúng hồ sơ, mất mạng có và không có bản lưu, đổi môn khi tải, thử lại sau lỗi. Chạy kt, core và desk school.

### 5. Hộp thông báo

Tạo K/Inbox.kt cho định danh, trạng thái và sắp xếp. Sửa K/Screens.kt, K/Tabs.kt, K/LumusModel.kt, K/MainActivity.kt và T/AgendaTest.kt. Dùng NoticeInfo từ R/api.rs. Giữ lịch sử nguồn cho bộ nhận diện ở đợt 2.

- [ ] Chạy kt với hai thông báo trùng giây.

```kotlin
@Test fun noticesKeepIndependentState() {
    val a = uniffi.lumus_core.NoticeInfo(9L, "Tin", "A", "https://x/a", "")
    val b = a.copy(link = "https://x/b")
    assertNotEquals(noticeKey(a), noticeKey(b))
    assertEquals(noticeKey(a), noticeKey(a.copy()))
}
```

- [ ] Băm định danh từ dữ liệu gốc trước khi trình bày. Lưu các tập khoá read, pinned, deleted trong SharedPreferences riêng tư, sao chép tập trước khi sửa. Giữ bản ghi đã ghim trong bộ nhớ riêng của ứng dụng khi lịch sử nguồn bị giới hạn. Đọc lỗi phải giữ bản cũ.

```kotlin
fun noticeKey(n: NoticeInfo): String {
    val data = listOf(n.at.toString(), n.kind, n.link, n.body, n.content)
        .joinToString("") { "${it.length}:$it" }
    return java.security.MessageDigest.getInstance("SHA-256")
        .digest(data.toByteArray()).joinToString("") { "%02x".format(it) }
}
```

- [ ] Hợp nhất bản ghim và notices() bằng `distinctBy(::noticeKey)`. Loại khoá deleted, sắp bằng `compareByDescending<NoticeInfo> { noticeKey(it) in pinned }.thenByDescending { it.at }`. Hôm nay chỉ lấy khoá chưa đọc. Đánh dấu tất cả theo danh sách hiện tại để tin đến sau vẫn chưa đọc.
- [ ] Mở chi tiết từ chuông hoặc thông báo đẩy, đánh dấu đã đọc, hiện content hoặc body và mở nguồn qua xử lý liên kết hiện có. Hỗ trợ đổi trạng thái đọc, ghim, bỏ ghim và xác nhận xoá khỏi hộp thư. Không xoá dữ liệu chống gửi trùng trong reminders.
- [ ] Chạy kt và bước 9. Trên máy ảo ghim A, xoá B, mở lại app, kiểm tra A vẫn ghim và B không hiện lại sau đồng bộ.

## Đợt 2

### 6. Tuần, tháng và danh sách sự kiện

Tạo K/Calendar.kt và T/CalendarTest.kt. Sửa K/Timetable.kt, K/Tabs.kt, K/LumusModel.kt và K/Screens.kt. Dùng lessons(from: String, days: UInt), LessonDay, ExamBook.rows, Deadline và asDeadline của K/Agenda.kt.

- [ ] Trong CalendarTest chạy `kt --tests '*CalendarTest*'` với các ca sau.

```kotlin
@Test fun calendarEdges() {
    val leap = LocalDate.of(2024, 2, 29)
    assertEquals(LocalDate.of(2024, 1, 29), visibleDays(leap, true).first())
    assertEquals(LocalDate.of(2024, 3, 3), visibleDays(leap, true).last())
    assertEquals(LocalDate.of(2024, 12, 30), visibleDays(LocalDate.of(2025, 1, 1), false).first())
    assertEquals(42, visibleDays(LocalDate.of(2026, 3, 1), true).size)
}
@Test fun simultaneousEventsWithoutPortal() {
    val events = listOf(CalendarItem(100L, "exam", "a"), CalendarItem(100L, "deadline", "b"))
    assertEquals(2, eventsByDay(events, ZoneOffset.UTC).values.single().size)
}
```

- [ ] Thêm các hàm thuần sau. Mỗi key tham chiếu đúng bản ghi gốc, không dùng thời điểm làm khoá duy nhất.

```kotlin
data class CalendarItem(val at: Long, val kind: String, val key: String)
fun visibleDays(day: LocalDate, month: Boolean): List<LocalDate> {
    val first = if (month) day.withDayOfMonth(1) else day
    val start = first.minusDays(first.dayOfWeek.value - 1L)
    val last = if (month) day.withDayOfMonth(day.lengthOfMonth()) else day
    val end = last.plusDays(7L - last.dayOfWeek.value)
    return List(java.time.temporal.ChronoUnit.DAYS.between(start, end).toInt() + 1) {
        start.plusDays(it.toLong())
    }
}
fun eventsByDay(items: List<CalendarItem>, zone: ZoneId): Map<LocalDate, List<CalendarItem>> =
    items.sortedBy { it.at }.groupBy { Instant.ofEpochSecond(it.at).atZone(zone).toLocalDate() }
```

- [ ] Đưa ngày chọn và chế độ tháng vào UiState. Thay truy vấn cố định 7 ngày của showWeek bằng `lessons(days.first().toString(), days.size.toUInt())`. Chỉ nhận kết quả nếu khoảng đang xem còn trùng với days. Đọc lịch thi từ bộ nhớ cục bộ khi chưa vào tab. Không đòi Portal.
- [ ] Lập danh sách từ buổi học, ca có giờ trong rows, deadline và việc riêng đã chuyển đúng một lần. Không dùng sections vì lịch cần xem ngày đã qua. Mở chi tiết qua điều hướng sẵn có và lưu ngày khi quay lại.
- [ ] Từ Hôm nay luôn có nút Lịch. Cho đổi Tuần/Tháng, lùi, tiến, về hôm nay. Đánh dấu ngày có sự kiện kèm mô tả loại và số lượng cho TalkBack. Hiện giờ, tên và phòng theo ngày, có trạng thái ngày trống.
- [ ] Chạy kt. Trên máy ảo chuyển nhanh tháng 1 sang 2 rồi 3, quay lại ngày nhuận, chờ tải xong và kiểm tra tiêu đề, ngày chọn và danh sách cùng khoảng. Lặp lại khi thiếu Portal.

### 7. Nhận diện và lưu thay đổi

Sửa D/adjust.rs, D/personal.rs, R/book/personal.rs và R/book/exams.rs. Tạo R/book/adjust.rs nối từ D/adjust.rs theo mẫu R/book/portal.rs. Dùng các fixture sample, forum và ca gia hạn có sẵn trong D/adjust.rs.

- [ ] Chạy `desk adjust` với kiểm thử mới cho điều kiện ghi hạn. Bổ sung vào ca exams_set_in_the_forum_become_exams kiểm tra cùng nguồn quét hai lần chỉ cho một id, nhiều ca giữ Pending.

```rust
#[test]
fn edited_due_survives_undo() {
    assert!(!can_move("10:00 20/12/2026", "09:00 20/12/2026"));
    assert!(can_move("09:00 20/12/2026", "09:00 20/12/2026"));
}
```

- [ ] Tách phần xét cờ, lọc hết hạn và chống trùng trong App::scan_changes ra hàm dùng được khi lumus_mobile. Dùng detect, due_change, forum_exams, strict_load. Giữ take_proposals và hiệu ứng Iced ở desktop. Duyệt thông báo diễn đàn gốc và bài change_source trước khi lọc hộp thư. Không coi tin bị tắt là đã quét.

```rust
fn can_move(current: &str, expected: &str) -> bool { current == expected }
fn retain_new(existing: &[Adjust], fresh: &mut Vec<Adjust>) {
    let mut ids: BTreeSet<String> = existing.iter().map(|a| a.id.clone()).collect();
    fresh.retain(|a| ids.insert(a.id.clone()));
}
```

- [ ] Khoá chung khi ghi việc và thay đổi trên Android. Đọc lại trước khi ghi, kiểm tra id, trạng thái và hạn hiện tại. Chỉ xử lý việc có nguồn tin khớp. So với before khi áp dụng và due() khi hoàn tác. Không đổi lựa chọn thi thủ công. Dùng hàm ghi trả Result thay vì dựa vào adjust::save đang trả (). Khi ghi hai tệp, lưu ý định kèm cặp hạn cũ/mới trước, phục hồi theo giá trị thực tế khi mở lại, không phát thành công nếu một bước lỗi.
- [ ] Thêm kiểm thử bằng thư mục thử cho tệp cũ thiếu trường tuỳ chọn, JSON hỏng, lỗi ghi giữa hai bước, tin đã bỏ qua và lặp lại. So sánh `assert_eq!(fs::read(&path).unwrap(), original)` khi đọc lỗi. Với tin bị bỏ qua dùng `retain_new(&[dismissed], &mut fresh); assert!(fresh.is_empty());` trên bản sao cùng id của fixture.
- [ ] Xuất `scan_changes() -> Result<Vec<ChangeInfo>, LumusError>` và `change_action(id: String, action: ChangeAction) -> Result<Vec<ChangeInfo>, LumusError>` với Result của std. ChangeInfo gồm id, summary, quote, link dạng String và applied dạng bool. ChangeAction gồm Accept, Dismiss, Undo. Nạp forum_exams vào State trước merge_portal khi mở hoặc làm mới lịch thi, vô hiệu hoá bộ nhớ cũ sau thao tác.
- [ ] Chạy desk adjust, desk personal, desk exams và core. Kiểm tra cảnh báo sai thứ, nghỉ và bù trong một tin, đổi phòng dài hạn, một ca và nhiều ca, sửa hạn tay và chạy lại sau mất điện bằng mô phỏng lỗi ghi.

### 8. Đề xuất trên Hôm nay và chạy nền

Sửa K/Forms.kt, K/Tabs.kt, K/LumusModel.kt, K/ReminderWorker.kt, R/settings.rs và R/api.rs. Kiểm tra luồng nhắc trong D/reminders.rs. Dùng ChangeInfo và ChangeAction ở bước 7.

- [ ] Thêm ca vào T/AgendaTest.kt và chạy kt. Kiểm tra cờ tự động không vượt qua công tắc nhóm.

```kotlin
@Test fun disabledGroupWins() {
    assertFalse(movesEnabled(listOf("Moves", "MovesAuto")))
    assertTrue(movesEnabled(listOf("Lessons", "Moves")))
}
```

- [ ] Trong Forms.kt dùng `fun movesEnabled(flags: List<String>) = "Lessons" in flags && "Moves" in flags`. Dùng đúng cờ Lessons, LessonsAuto, Moves, MovesAuto của AlertSettings, giữ cờ khác khi lưu. Rust vẫn kiểm tra cờ độc lập.
- [ ] Sau khi lưu tin trường hoặc diễn đàn, quét trên IO cả khi app mở và khi Worker chạy. Đọc lại thay đổi khi quay về ứng dụng. Tránh gọi lặp từ chính thao tác tải lại. Đảm bảo bộ nhắc dùng hạn và lịch thi sau hợp nhất, không gửi lại thông báo cũ.
- [ ] Hiện nguồn, trích đoạn và thời gian ở Hôm nay. Chỉ cho thao tác hợp lệ theo trạng thái. Vô hiệu hoá nút trong lúc ghi. Sau thành công cập nhật thay đổi, việc riêng, ca thi, buổi học gần nhất và khoảng lịch đang xem. Khi lỗi, đọc lại trạng thái và báo lỗi thay vì thay đổi lạc quan.

```kotlin
val actions = if (change.applied) listOf(ChangeAction.UNDO)
              else listOf(ChangeAction.ACCEPT, ChangeAction.DISMISS)
```

- [ ] Chạy kt và core. Trên máy ảo dùng tin thử để kiểm tra Áp dụng, Bỏ qua, Hoàn tác, đồng bộ lặp, thay đổi khi app đóng và tắt từng công tắc. Không sửa dữ liệu thật.

### 9. Kiểm chứng và hướng dẫn

Sửa README.md trong phần Android theo từng đợt đã chạy thành công. Phân biệt lịch thi công khai, khớp lớp Courses và buổi học Portal. Ghi cách tìm kiếm, kết thúc môn, mở PDF, quản lý hộp thư, đổi lịch, kiểm tra nguồn và hoàn tác.

- [ ] Từ gốc repo chạy các lệnh sau, yêu cầu mã thoát 0. Đối chiếu số ca đã chạy và ca bị bỏ qua.

```bash
(cd apps/desktop && cargo test -q && cargo clippy --all-targets -- -D warnings)
(cd apps/android/core && cargo test -q && cargo clippy --all-targets -- -D warnings)
(cd apps/android && JAVA_HOME=/opt/android-studio/jbr ./gradlew -q testDebugUnitTest assembleDebug)
git diff --check
```

- [ ] Trên máy ảo cài đè APK debug, giữ dữ liệu thử, kiểm tra không cần đăng nhập lại. Thử sáng, tối, cỡ chữ lớn, màn hình hẹp, bàn phím, mở app từ thông báo và mất mạng. Dùng đúng serial máy ảo.

```bash
/mnt/data/Android/platform-tools/adb -s emulator-5554 install -r apps/android/app/build/outputs/apk/debug/app-debug.apk
/mnt/data/Android/platform-tools/adb -s emulator-5554 shell am start -W -n io.lumus.android/.MainActivity
```

- [ ] Kiểm tra diff từng tệp so với hiện trạng lúc bắt đầu. Báo tệp đổi, kết quả kiểm thử, đường dẫn APK và phần chưa xác minh trên thiết bị thật.
