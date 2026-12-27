# Google Classroom trên Lumus desktop và Android — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Sinh viên đã chọn khoa kết nối Classroom, quản lý lớp và nhận nhắc hạn trên cả hai nền tảng, kể cả khi chưa đăng nhập Courses.

**Architecture:** Hai ứng dụng biên dịch cùng mô-đun Rust cho dữ liệu, học kỳ và nhắc hạn. Desktop quản lý PKCE và kho khoá, Android cấp quyền qua Google Play Services rồi gọi Rust bằng UniFFI. Mỗi máy có một bản dữ liệu Classroom riêng, chỉ ghép vào danh sách đang hiển thị.

**Tech Stack:** Rust 2024, reqwest blocking, serde, chrono, Iced, UniFFI, Kotlin, Compose, Google Play Services và WorkManager hiện có.

**Spec:** [Thiết kế đã duyệt ở 9a78fd6](../specs/2026-12-27-google-classroom-design.md)

## Global Constraints

- Giữ bước chọn khoa và chương trình hiện tại. Không yêu cầu đăng nhập Courses hay bật Google Calendar.
- Một tài khoản Classroom trên mỗi máy. Desktop và Android lưu lựa chọn riêng trên từng máy.
- Không gửi dữ liệu Classroom sang Google Calendar trong lần tích hợp này.
- Bài không có hạn vẫn xuất hiện trong môn, không tự gán ngày.
- Không tải điểm, không ghi thông tin xác thực hay nội dung bài vào log. Không mở trình duyệt hay hộp thoại cấp quyền từ nền.
- Không tự phát hành. Không đưa tệp OAuth, dữ liệu thực, bản build hay thay đổi Intelligence vào commit.

## Review Focus

1. Hai lớp trùng tên và mã bài nhưng khác ID lớp phải giữ hai bài riêng, kể cả khi tải lại theo thứ tự đảo ngược (3).
2. Một trang trống còn mã trang tiếp phải đọc tiếp. Lỗi ở trang cuối không được làm mất dữ liệu cũ (1, 3).
3. Bài đăng sát nửa đêm UTC có thể thuộc kỳ khác theo giờ địa phương. Xét ngày địa phương theo đúng chương trình (2).
4. API trả dữ liệu sau khi đổi tài khoản hoặc vừa tắt lớp không được khôi phục lựa chọn cũ hay phát nhắc nhầm (3, 5).
5. Huỷ nộp sau khi đã qua một mốc nhắc chỉ được mở lại mốc phù hợp, kể cả khi hai tác vụ nền chạy sát nhau (5).

---

## Bản đồ tệp và cách chạy

Từ gốc kho `repo`, các đường dẫn trong từng việc dùng tiền tố dưới đây. Các lệnh shell dùng cùng phiên.

```bash
D=apps/desktop/src
A=apps/android/core/src
K=apps/android/app/src/main/java/io/lumus/android
T=apps/android/app/src/test/java/io/lumus/android
desktop_tests() { cargo test --locked --manifest-path apps/desktop/Cargo.toml --bin lumus "$@"; }
android_core_tests() { cargo test --locked --manifest-path apps/android/core/Cargo.toml --lib "$@"; }
android_gradle() { (cd apps/android && ./gradlew "$@"); }
git status --short
git diff -- "$D/gcal.rs" "$D/ui.rs" apps/desktop/README.md
```

Kiểm tra cả `$D/gcal/classroom.rs` chưa được Git theo dõi. Đó là bản thử có kiểm thử HTTP, không nằm trong commit thiết kế. Giữ các kiểm thử và phần đăng nhập hữu ích của bản thử. Không dùng lệnh đưa toàn bộ thư mục vào Git. Chỉ commit các phần đã kiểm tra trong từng việc.

- Tạo `$D/classroom.rs`, `$D/classroom/{api,term,store}.rs` dùng chung từ `$D/main.rs` và `$A/lib.rs`. Chia lần lượt cho hợp đồng dữ liệu, HTTP, quyết định kỳ và lưu trạng thái.
- `$D/agenda.rs` và `$D/reminders.rs` nối dữ liệu vào ứng dụng. Tách khâu lưu, nhắc và hiển thị để không làm thay đổi danh sách máy chủ Moodle.
- `$D/gcal/classroom.rs` chỉ giữ phần desktop. Tạo `$A/classroom_api.rs` và `$K/Classroom.kt` cho cầu nối Android. Các tệp giao diện, quản lý tài khoản và lịch nền được nêu ở từng việc.
- Thứ tự phụ thuộc là 1 → 2 → 3 → 4 → 5, sau đó 6–7 cho desktop, 8–9 cho Android và 10 kiểm tra chung. Mỗi lần chạy kiểm thử đỏ phải xác nhận đúng lý do thất bại trước khi sửa.

### 1. Giữ đầy đủ lớp và bài từ Classroom

**Tệp** — Tạo `$D/classroom.rs` và `$D/classroom/api.rs`. Sửa `$D/main.rs`, `$A/lib.rs`, chuyển phần đọc HTTP và kiểm thử từ `$D/gcal/classroom.rs`. Rà các thay đổi sẵn có của `$D/gcal.rs`, `$D/ui.rs` để bản thử vẫn build sau khi chuyển.

**Giao diện** — Dùng `crate::client()` và `crate::Result<T>`. Xuất `fetch(http: &Client, access: &str, cancelled: &AtomicBool) -> Result<Vec<Class>>`. Giữ biến thể nhận endpoint riêng cho máy chủ giả lập. Dùng chuỗi ID gốc và giây UTC, không ép ID Google thành số.

- [ ] Mở rộng máy chủ giả lập trong `classroom_reads_only_own_work_across_pages`. Cho trang đầu trả `{"nextPageToken":"more"}`, trang sau trả một lớp và bốn bài không hạn, thêm một trường hợp HTTP 503 ở trang cuối. Kiểm tra yêu cầu chỉ đọc `studentId=me` và `userId=me`.

```rust
assert_eq!(classes.len(), 1);
assert_eq!(classes[0].work.len(), 4);
assert!(classes[0].work.iter().all(|w| w.due.is_none()));
assert!(pages("courses", |p| if p.is_empty() {
    Ok(serde_json::json!({"nextPageToken":"last"}))
} else { Err("offline") }).is_err());
```

- [ ] Chạy `desktop_tests classroom`. Bản thử bỏ qua bài không hạn và chưa trả về lớp.
- [ ] Khai báo `mod classroom;` trên desktop và `#[path = "../../../desktop/src/classroom.rs"] mod classroom;` trên Android. Khai báo đường dẫn tường minh cho các mô-đun con nếu cần khi dùng `#[path]`. Đặt kiểu sau tại mô-đun cha và mở quyền truy cập pub(crate) cho những trường cần dùng ở giao diện. Không in dữ liệu thật.

```rust
#[derive(Clone, serde::Serialize, serde::Deserialize, PartialEq)]
struct Class { id: String, name: String, section: String, created: Option<i64>,
               archived: bool, work: Vec<Work> }
#[derive(Clone, serde::Serialize, serde::Deserialize, PartialEq)]
struct Work { id: String, title: String, created: Option<i64>, due: Option<i64>,
              state: String, link: Option<String> }
```

- [ ] Đọc cả ACTIVE và ARCHIVED qua tham số lặp `courseStates`, chỉ tải chi tiết lớp đang hoạt động. Lấy `id,name,section,creationTime,courseState` của lớp và `id,title,creationTime,dueDate,dueTime,alternateLink` của bài. Ghép `courseWorkId,state` theo từng lớp. Không hỏi điểm. Giữ trang tiếp theo khi mảng trống, từ chối mã trang lặp và dữ liệu ngày hỏng. Dùng `due(&work)?.map(|d| d.timestamp())`, bỏ câu lệnh bỏ qua bài không hạn. Giữ kiểm tra URL HTTPS của Classroom. Bản thử tạm lọc bài có hạn ở giao diện cũ.
- [ ] Chạy `desktop_tests classroom && android_core_tests classroom`. Kiểm tra cả ngày có giờ mặc định và mã trạng thái lạ. Commit riêng phần tích hợp bản thử và lõi đọc với thông điệp `Read Classroom courses and retain undated coursework`.

### 2. Phân loại học kỳ và lựa chọn thủ công

**Tệp** — Tạo `$D/classroom/term.rs`, khai báo trong `$D/classroom.rs`. Dùng `Studies::term(NaiveDate) -> (i32,u8)` và `parse_course_term(&str) -> Option<(i32,u8)>` ở `$D/shared.rs`.

**Giao diện** — `classify(c: &Class, studies: &Studies, now: DateTime<Local>, mode: Mode) -> Decision`. `Decision` mang `group: Group`, `follow: bool` và `reason: &'static str`.

- [ ] Viết kiểm thử cho quy tắc ưu tiên và đổi ngày. Thêm bảng với tên `CQ2627HK1_CSC10007`, phân lớp `HK2_25-26`, lớp không có mã kỳ, lớp mở lại và chương trình dùng lịch riêng.

```rust
assert_eq!(group(false, false, true, true, false), Group::Review);
assert_eq!(group(false, false, false, false, true), Group::Old);
assert_eq!(group(true, true, false, true, false), Group::Archived);
assert!(!following(Group::Current, Mode::Off));
assert!(following(Group::Old, Mode::Follow));
let vn = chrono::FixedOffset::east_opt(7 * 3600).unwrap();
let t = chrono::DateTime::parse_from_rfc3339("2026-12-31T18:00:00Z").unwrap();
assert_eq!(t.with_timezone(&vn).date_naive().to_string(), "2027-01-01");
```

- [ ] Chạy `desktop_tests classroom::term`. Xác nhận các kiểu và hàm mới chưa tồn tại.
- [ ] Tính kỳ theo ngày địa phương của `creationTime`, dùng `now.timestamp()` so hạn. Mã khác kỳ và có hoạt động mới, mã tên khác mã phân lớp hoặc lớp cũ vừa hoạt động trở lại đều cần xem xét. Một lớp chỉ có ngày tạo cũ cùng bài mới trong kỳ vẫn được theo dõi. Không dùng ngày sửa tên lớp làm hoạt động. Truyền cờ xung đột vào hàm dưới.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Mode { Auto, Follow, Off }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group { Archived, Review, Current, Likely, Old, Unknown }
fn group(archived: bool, current: bool, conflict: bool, posted: bool, old: bool) -> Group {
    if archived { Group::Archived } else if conflict { Group::Review }
    else if current { Group::Current } else if posted { Group::Likely }
    else if old { Group::Old } else { Group::Unknown }
}
fn following(g: Group, mode: Mode) -> bool {
    match (g, mode) {
        (Group::Archived, _) | (_, Mode::Off) => false,
        (_, Mode::Follow) => true,
        (g, Mode::Auto) => !matches!(g, Group::Old),
    }
}
```

- [ ] `current` nghĩa là có mã đúng kỳ hoặc có hạn phía trước. `old` cần bằng chứng kỳ cũ và không có hoạt động trong kỳ. Với dữ liệu thiếu, giữ `Unknown`. Trả lý do tiếng Việt theo dấu hiệu cụ thể, ví dụ “Có bài đăng trong kỳ này”. Tính lại khi mở dữ liệu đã lưu và sau đồng bộ, kể cả lớp tự động thu gọn. Tắt thủ công không hiện gợi ý.
- [ ] Chạy `desktop_tests classroom::term && android_core_tests classroom::term`. Kiểm tra chuyển kỳ với cùng một lớp ở hai thời điểm. Commit `Classify Classroom courses by study term and respect overrides`.

### 3. Lưu dữ liệu độc lập và chống ghi đè khi đổi tài khoản

**Tệp** — Tạo `$D/classroom/store.rs`, sửa `$D/classroom.rs`. Dùng cơ chế lưu tệp của `$D/reminders.rs` và cách khoá tệp của `$D/gcal.rs` với tên khoá riêng.

**Giao diện** — `Store::new(dir: PathBuf) -> Store`, `begin(&self) -> Result<Ticket>`, `publish(&self, ticket: &Ticket, classes: Vec<Class>, at: i64) -> Result<bool>`, `load(&self) -> Result<Snapshot>`, `set_mode(&self, id: &str, mode: Mode) -> Result<()>`, `clear(&self) -> Result<()>`. `Store::connect(&self, subject: &str) -> Result<()>` chỉ chạy sau khi xác minh danh tính.

- [ ] Dùng thư mục tạm theo mẫu trong kiểm thử accounts, khai báo `let store = Store::new(dir);` trong hàm trả `Result<()>`. Trong thư mục thử riêng, kiểm tra hai ID lớp khác nhau có bài cùng tên, cùng mã, đổi thứ tự và tải lại. Thử ngắt khi đang nhận dữ liệu.

```rust
store.connect("a")?;
let ticket = store.begin()?;
store.set_mode("9", Mode::Off)?;
store.publish(&ticket, vec![], 10)?;
assert_eq!(store.load()?.modes.get("9"), Some(&Mode::Off));
store.clear()?;
store.connect("b")?;
assert!(!store.publish(&ticket, vec![], 20)?);
assert!(store.load()?.modes.is_empty());
```

- [ ] Chạy `desktop_tests classroom::store`. Xác nhận thiếu kho riêng.
- [ ] Định nghĩa `Ticket { session: String, sequence: u64 }` và `Snapshot` có cùng hai trường, thêm `subject: String`, `synced_at: i64`, `classes: Vec<Class>`, `modes: BTreeMap<String, Mode>`, `ids: BTreeMap<String, BTreeMap<String, u64>>` theo lớp rồi bài. Lưu `classroom.json` gồm phiên bản, mã chủ tài khoản Google, mã phiên ngẫu nhiên, số thứ tự yêu cầu, lần thành công, lớp, lựa chọn và ánh xạ ID. Không lưu token vào JSON. Dùng `classroom.lock` để các tiến trình cùng đọc và ghi ngắn hạn. Không giữ khoá trong khi gọi mạng. Khi phiên hiện tại trống, tạo phiên mới chỉ từ kết nối tương tác đã xác minh. Dùng một khoá chung cho thay đổi kết nối và xuất bản, đọc lại lựa chọn mới nhất trước khi ghi.

```rust
if current.session != ticket.session || current.sequence != ticket.sequence {
    return Ok(false);
}
current.classes = classes;
current.synced_at = at;
```

- [ ] Phân biệt tệp không tồn tại với tệp lỗi. Chỉ ghi sau khi lấy đủ trang. Bảo toàn bản trước nếu lỗi, kể cả lỗi ghi. Mỗi bài có khoá `(subject, class_id, work_id)` thuộc nguồn `classroom`. Ánh xạ ổn định sang `u64` riêng của nguồn, tránh bit cao dành cho quiz, không tái sử dụng ID cho bài khác. Đổi tài khoản tạo phiên mới và xoá dữ liệu cũ, kể cả nếu quay lại cùng Gmail.
- [ ] Chạy `desktop_tests classroom::store && android_core_tests classroom::store`. Thử hai lần tải hoàn tất ngược thứ tự, mạng lỗi sau trang 1 và ngắt rồi kết nối lại. Commit `Persist Classroom snapshots atomically per account`.

### 4. Ghép bài có hạn vào danh sách hiển thị

**Tệp** — `$D/classroom.rs`, `$D/agenda.rs` (Item, pack), `$D/gcal.rs` (wanted). Không thêm kho mới ngoài Store. Kiểm thử trong các mô-đun Rust vừa nêu.

**Giao diện** — `Snapshot::items(&self, studies: &Studies, now: DateTime<Local>) -> Vec<agenda::Item>` và `merge(items: &mut Vec<agenda::Item>, incoming: Vec<agenda::Item>)`. Dùng Class, Work và Decision. Giữ trạng thái gốc cho trang chi tiết.

- [ ] Dùng bài thử `app.items` trong kiểm thử desktop và bản sao cùng ID ở nguồn Classroom để kiểm tra việc ghép hai lần. Với dữ liệu đầu vào có một bài Courses và một bài Classroom:

```rust
merge(&mut items, vec![class_item.clone()]);
merge(&mut items, vec![class_item.clone()]);
assert_eq!(items.len(), 2);
assert!(!class_item.assignment() && !class_item.quiz());
let (_, saved) = agenda::unpack(&agenda::pack(class_item.due, &items)).unwrap();
assert!(saved.iter().all(|i| i.site != CLASSROOM));
```

- [ ] Chạy `desktop_tests classroom`. Xác nhận thiếu nguồn và bộ lọc.
- [ ] Định nghĩa `CLASSROOM` kiểu Site tại `$D/agenda.rs` với key `classroom`, tên Classroom, URL `https://classroom.google.com`, scheme rỗng. Không thêm vào SITES. Loại khỏi `Item::assignment`, `agenda::pack` và đầu vào xuất lịch của `gcal::wanted`. Giữ khoá hoàn thành riêng theo nguồn. Không gửi sang hàm tra trạng thái Moodle.

```rust
fn merge(items: &mut Vec<agenda::Item>, incoming: Vec<agenda::Item>) {
    items.retain(|i| i.site != agenda::CLASSROOM);
    items.extend(incoming);
    items.sort_by_key(agenda::Item::cursor);
}
```

- [ ] Chỉ tạo Item cho lớp đang theo dõi có ngày hợp lệ. Chuyển giây UTC qua `DateTime::from_timestamp(due, 0)` rồi `with_timezone(&Local)`. Ánh xạ TURNED_IN và RETURNED sang Submitted cho tính nhắc, NEW, CREATED và RECLAIMED_BY_STUDENT sang Open, còn lại Unknown. Giữ nhãn khác nhau ở cả danh sách và chi tiết qua trạng thái gốc. Thiếu liên kết thì bỏ nút mở. Không tạo hạn thay thế.
- [ ] Chạy `desktop_tests classroom && android_core_tests classroom && desktop_tests gcal`. Kiểm tra cùng tên nhưng khác ID vẫn có hai bài, danh sách rỗng xoá bài cũ khi bỏ hạn và lịch Google không thay đổi. Commit `Project Classroom deadlines without changing Courses or calendar exports`.

### 5. Dùng chung mốc nhắc và giờ yên lặng

**Tệp** — `$D/reminders.rs` (run_with, plan, remind, Pending), `$D/classroom/store.rs` và `$A/book/personal.rs` (next_reminder_at). Kiểm thử Rust cùng tệp.

**Giao diện** — `classroom_pass(snapshot: &Snapshot, prefs: &Preferences, quiet: bool, pending: &mut Pending) -> Result<()>` trong reminders. Dùng `Snapshot::items` và lịch sử riêng từng phiên. Đọc bản đã đồng bộ ngay trước khi xét nhắc.

- [ ] Dùng mốc 24 giờ và 1 giờ, đặt hạn sau 30 giờ, nộp trước 24 giờ rồi huỷ nộp lúc còn 2 giờ. Kiểm tra không phát bù mốc đã qua và chỉ phát một lần ở mốc 1 giờ.

```rust
let mut prefs = Preferences::default();
prefs.task_hours = std::collections::BTreeSet::from([24, 1]);
let due = 200_000;
assert!(plan(Some((due, 24)), due, due - 7200, &prefs).is_none());
assert!(plan(Some((due, 24)), due, due - 3500, &prefs).is_some());
assert!(plan(Some((due, 1)), due, due - 3400, &prefs).is_none());
```

- [ ] Thêm kiểm thử chuyển trạng thái thực trong `classroom_pass` với lịch sử đã nhắc, đổi hạn, bỏ hạn, RETURNED, trạng thái lạ, giờ yên lặng, lớp tắt, đồng bộ lặp. Chạy `desktop_tests classroom_reminder` để xác nhận chưa có xử lý nguồn mới.
- [ ] Tận dụng `plan` và `window` hiện có. Khi huỷ nộp, đặt mốc đã qua theo thời gian còn lại. Không ghi mốc đang giữ vì giờ yên lặng nếu vẫn còn hạn. Lưu lịch sử riêng theo khoá bài và hạn, không gọi `undated` cho Classroom. Chỉ báo mới hoặc đổi hạn từ lần đồng bộ thành công. Nhắc đã biết khi mất mạng theo quy tắc hiện hành.

```rust
if was_submitted && !is_submitted && due > now {
    history.insert(id, (due, window(due - now, &prefs.task_hours)));
}
```

- [ ] Thực hiện dưới khoá nhắc hiện có, kiểm tra lại phiên và lớp trước khi xếp hàng. Không đưa Classroom vào phép tính chỉ số SITES. Xoá nhắc chờ, lịch sử hết hiệu lực và thông báo liên quan khi ngắt. Kiểm thử `next_reminder_at` với dữ liệu đã ghép từ cached_deadlines. Việc nối dữ liệu Android hoàn tất ở bước 8, chỉ kiểm thử hàm chọn mốc ở bước này. Không giữ khoá nhắc khi chờ mạng Classroom. Tách lịch sử theo phiên và loại thông báo qua trường liên kết Classroom đã kiểm tra trong Notice, kể cả thông báo ghim khi ngắt.
- [ ] Chạy `desktop_tests reminders && android_core_tests reminders && android_core_tests next_mark`. Kiểm tra thêm hai lượt cùng mốc và trường hợp không có tài khoản Moodle. Commit `Schedule Classroom reminders with independent history`.

### 6. Kết nối bền vững trên desktop

**Tệp** — `$D/classroom/api.rs`, `$D/gcal.rs` (authorize, renew), `$D/gcal/classroom.rs`, `$D/main.rs`, `$D/accounts.rs` (purge_inner), `$D/reminders.rs`. Kiểm thử trong mô-đun Classroom desktop.

**Giao diện** — `sync_desktop(interactive: bool, cancelled: &AtomicBool) -> Result<()>` và `disconnect_desktop() -> Result<()>`. Tách phần xác minh Google sub và email thành hàm dùng chung `identity(http: &Client, token: &str) -> Result<(String, String)>` trong `$D/classroom/api.rs` gọi `https://openidconnect.googleapis.com/v1/userinfo`. Dùng Store, fetch, kho khoá platform và PKCE hiện có. Kết nối tương tác chạy khi người dùng bấm nút.

- [ ] Giữ kiểm thử alias quyền và callback sai state. Thêm kiểm thử việc mất quyền ở nền và lựa chọn tài khoản riêng cho Calendar.

```rust
assert_ne!(CLASSROOM_ACCOUNT.url, super::ACCOUNT.url);
assert!(!has_permissions("https://www.googleapis.com/auth/classroom.courses.readonly"));
assert!(has_permissions(&SCOPES.replace("coursework.me", "student-submissions.me")));
```

- [ ] Chạy `desktop_tests classroom`. Xác nhận chưa có mục kho khoá mới.
- [ ] Tạo Site `CLASSROOM_ACCOUNT` với URL Classroom và key riêng. Dùng client desktop đã nhúng khi build, loại việc chọn JSON khỏi giao diện phát hành. Chỉ đọc tệp thử trong kiểm thử tương tác được đánh dấu ignore. Xin thêm `openid email` để nhận diện tài khoản bằng `sub` và hiện email. Tra danh tính qua Google với bearer token, từ chối khi tài khoản không khớp. Không tin email do UI truyền để thay thế ID.

```rust
let scopes = format!("openid email {SCOPES}");
let value = desktop::authorize(waiting, &scopes, (id, secret))?;
if !has_permissions(value["scope"].as_str().ok_or(DENIED)?) { return Err(DENIED); }
```

- [ ] Chỉ lưu refresh token trong kho hệ điều hành sau khi kiểm tra cấp quyền, danh tính và lượt đọc đầu. Khi khởi động hoặc chạy `--remind`, chỉ dùng renew với đúng mục kho khoá. Nếu lưu lỗi thì không công bố phiên mới. Khi đang ngắt, vô hiệu hoá phiên trước khi bỏ thông tin xác thực. Xoá khi người dùng xoá toàn bộ tài khoản, không xoá khi họ chỉ đăng xuất một trang Courses. Không thu hồi chung quyền của Calendar.
- [ ] Chạy `desktop_tests classroom && desktop_tests accounts && desktop_tests gcal`. Xác nhận đăng nhập bị huỷ không thay tài khoản, ứng dụng mở lại không đòi cấp quyền và chạy nền không mở trình duyệt bằng bộ giả lập kho khoá. Commit `Persist desktop Classroom authorization separately from Calendar`.

### 7. Giao diện và làm mới desktop

**Tệp** — `$D/gcal/classroom.rs` (Panel), `$D/ui.rs` (khởi tạo, tải lại, visible, settings, chi tiết), `$D/subjects.rs` (subjects_view), `$D/today.rs` và `$D/submission_ui.rs`. Kiểm thử trong ui.rs và classroom.rs.

**Giao diện** — `Panel::load() -> Panel`, `Panel::update(&mut self, action: Action) -> Task<Msg>` và `App::refresh_classroom_items(&mut self)`. Dùng các tác vụ nền desktop của bước 6, không giữ token trong Msg.

- [ ] Dùng ứng dụng mẫu với lớp theo dõi và Courses trống. Tạo một bài có hạn hợp lệ hôm nay và bốn bài không hạn. Kiểm tra `app.visible(&class_item)`, đủ năm liên kết trong Môn học và chỉ một bài vào lịch. Kiểm tra trường hợp người dùng chưa chọn khoa.

```rust
assert!(app.visible(&class_item));
assert!(!class_item.assignment());
assert_eq!(app.items.iter().filter(|i| i.site == agenda::CLASSROOM).count(), 1);
```

- [ ] Chạy `desktop_tests classroom`. Xác nhận `App::uses` hiện loại Classroom.
- [ ] Bỏ `LUMUS_CLASSROOM_PREVIEW`. Chỉ mở quản lý tài khoản sau khi ready, không truy cập Google trong chế độ mẫu. Nếu thiếu client khi build, hiện giải thích thay vì mở hộp chọn JSON. Giữ thao tác đăng nhập, huỷ, làm mới, kết nối lại và ngắt riêng. Hiện tài khoản, giờ đồng bộ thành công, lỗi, nhóm lớp, lý do và ba chế độ. Thu gọn nhóm cũ.
- [ ] Làm mới theo cài đặt hiện tại, thay bộ đếm cố định 900 giây của bản thử. Sau mỗi lần khởi động, thay đổi lựa chọn, cập nhật Courses hoặc Classroom, ghép lại từ bản lưu mới nhất. Tách huỷ tác vụ khỏi ngắt kết nối. Dùng công thức sau cho bộ lọc trong đó `self.items` chỉ chứa các lớp đã theo dõi.

```rust
(i.site == agenda::PERSONAL || i.site == agenda::CLASSROOM || self.uses(i.site))
    && today::keep(i, self.now)
```

- [ ] Hiện nhóm Classroom trong Môn học dù danh mục Courses rỗng. Dùng `Msg::Open` cho bài, giữ nhãn đã trả và đã huỷ nộp. Chặn nộp, tải tài liệu và tra trạng thái Moodle cho nguồn này. Khi ngắt đóng chi tiết cũ. Chạy `desktop_tests && cargo build --locked --manifest-path apps/desktop/Cargo.toml --bin lumus`. Commit `Show Classroom subjects and deadlines in desktop Lumus`.

### 8. Android nhận dữ liệu và làm mới đúng tài khoản

**Tệp** — Tạo `$A/classroom_api.rs`, `$K/Classroom.kt` và `$T/ClassroomTest.kt`. Sửa `$A/lib.rs`, `$A/api.rs` (deadlines, cached_deadlines, cached_deadline), `$A/account.rs` (wipe_local), `$K/ReminderWorker.kt` và `$K/ReminderAlarm.kt`. Xem cách GoogleCalendar.kt dùng AuthorizationClient, giữ yêu cầu quyền Calendar riêng.

**Giao diện** — Xuất qua UniFFI `classroom_data() -> Result<ClassroomData, LumusError>`, `classroom_sync(token: String, connect: bool) -> Result<ClassroomData, LumusError>`, `classroom_mode(id: String, mode: String) -> Result<ClassroomData, LumusError>` và `classroom_disconnect() -> Result<(), LumusError>`. Kotlin nhận tên camelCase. ClassroomData chứa email, thời điểm thành công, lỗi và danh sách lớp với ID, tên, nhóm, lý do, mode, trạng thái theo dõi và bài. Mỗi bài có ID, tên, nhãn trạng thái, URL và hạn giây UTC tuỳ chọn. Không trả token.

- [ ] Viết kiểm thử trong ClassroomTest.kt cho trường hợp worker gặp yêu cầu cấp quyền. Trong Rust kiểm tra mốc nhắc sớm nhất của hai nguồn và dữ liệu lớp vẫn xuất hiện khi `agenda.json` chưa tồn tại, đăng xuất Moodle giữ lớp và xoá tất cả tài khoản xoá cả lớp.

```kotlin
@Test fun backgroundNeverOpensConsent() {
    assertFalse(shouldLaunchConsent(interactive = false, hasResolution = true))
    assertTrue(shouldLaunchConsent(interactive = true, hasResolution = true))
    assertFalse(shouldLaunchConsent(interactive = true, hasResolution = false))
}
```

- [ ] Chạy `android_core_tests classroom` và `android_gradle :app:testDebugUnitTest --tests '*ClassroomTest'`. Xác nhận thiếu hàm và dữ liệu ghi đệm.
- [ ] Khai báo Record UniFFI trong mô-đun mới và xuất từ lib.rs. Dùng `crate::api::LumusError`, chuyển lỗi thành thông điệp tiếng Việt không kèm body. Xác minh Google sub trên mỗi token và so với phiên đã chọn. Không tự động đổi tài khoản từ worker. Đọc lại phiên khi ghi. Đóng gói dữ liệu sau khi xử lý lớp, dùng `merge` khi trả kết quả cho Kotlin, kể cả khi không có Courses. Không ghi kết quả ghép vào `agenda.json`. Tra liên kết thông báo ở cả hai nguồn.
- [ ] Trong Classroom.kt tạo yêu cầu bằng hai quyền chỉ đọc cùng openid và email. Khi làm mới, truyền tài khoản đã lưu vào `setAccount`. Chỉ truyền access token tạm thời vào Rust, không lưu vào preferences, tham số WorkManager hay UiState.

```kotlin
internal fun shouldLaunchConsent(interactive: Boolean, hasResolution: Boolean) =
    interactive && hasResolution
```

- [ ] Chạy đồng bộ định kỳ trước khi xét nhắc ở ReminderWorker, giới hạn theo chu kỳ và không chặn báo thức chính xác bằng lượt mạng dài. Khi Google cần tương tác, lưu trạng thái kết nối lại và tiếp tục nhắc các nguồn còn lại. Sau mỗi thay đổi gọi `ReminderAlarm.schedule(context)`. `next_reminder_at` đã dùng cached_deadlines, không ghép lớp lần hai.
- [ ] Chạy lại hai lệnh trên. Kiểm tra UniFFI sinh được binding, không chỉnh tệp sinh tự động. Commit `Connect Classroom through Android authorization and background sync`.

### 9. Giao diện Android và quản lý lớp

**Tệp** — `$K/Classroom.kt`, `$K/LumusModel.kt` (UiState, sessionGen, khởi động, làm mới, huỷ), `$K/Screens.kt` (Cài đặt và chi tiết), `$K/Subjects.kt`, `$K/Agenda.kt`, `$K/Submit.kt`, `$T/ClassroomTest.kt` và `$T/AgendaTest.kt`.

**Giao diện** — Dùng ClassroomData từ bước 8. Tạo `ClassroomSettings(ui: UiState, model: LumusModel)` và `ClassroomSubjects(ui: UiState, model: LumusModel)`. Luồng kết nối gọi `classroomSync(token, true)` khi được cấp quyền. Sau thao tác cập nhật cả UiState và danh sách có hạn từ cache.

- [ ] Viết kiểm thử hồi quy cho nút nộp, lọc tra trạng thái và kết quả cũ về muộn khi xoá tài khoản. Chạy `android_gradle :app:testDebugUnitTest --tests '*ClassroomTest'` để xác nhận thiếu điều kiện.

```kotlin
@Test fun onlyCoursesAssignmentsCanSubmit() {
    assertFalse(canSubmit("classroom", false))
    assertFalse(canSubmit(PERSONAL, false))
    assertFalse(canSubmit("fit", true))
    assertTrue(canSubmit("fit", false))
}
```

- [ ] Trong Agenda.kt khai báo hàm dưới, dùng chung trong Submit.kt và Screens.kt. Loại Classroom khỏi `unchecked` và mọi thao tác nộp qua Moodle. Không thay đổi nút mở đường dẫn.

```kotlin
internal fun canSubmit(site: String, quiz: Boolean) =
    !quiz && site != PERSONAL && site != "classroom"
```

- [ ] Gắn ClassroomSettings cạnh GoogleSettings sau khi chọn khoa. Chạy kết nối Google từ giao diện, theo dõi tài khoản, thời gian, lỗi, trạng thái đang tải và ba lựa chọn từng lớp như desktop. Khi ngắt, huỷ job, bỏ kết quả cũ theo sessionGen và phiên Classroom, xoá chi tiết đang mở, tính lại báo thức. Không thay đổi tài khoản Calendar.
- [ ] Thêm ClassroomSubjects trước trạng thái trống của Courses. Kiểm tra một lớp bốn bài không hạn, lớp ẩn tự xuất hiện lại khi có bài mới, lớp tắt không xuất hiện, bài đã trả có nhãn khác đã nộp, bài có hạn mở từ Hôm nay, Deadline và lịch tuần. Kiểm tra mất mạng hiển thị ngày cập nhật cũ và không xoá bài.
- [ ] Chạy `android_gradle :app:testDebugUnitTest :app:assembleDebug`. Xác nhận thiết bị dùng đúng OAuth Android theo tên gói và chứng thư trước khi ghi nhận kết quả đăng nhập thật. Commit `Add Classroom settings and coursework to Android screens`.

### 10. Kiểm tra cả hai nền tảng và cập nhật quyền riêng tư

**Tệp** — `apps/desktop/README.md`, `apps/android/README.md`, `site/privacy/index.html` (tiếng Việt và tiếng Anh). Đối chiếu PRODUCT.md và hướng dẫn hiện hành. Không thay phiên bản hay đường dẫn phát hành.

**Giao diện** — Kiểm tra ứng dụng từ cài đặt mới và từ hồ sơ đã dùng Calendar. Ghi kết quả theo nền tảng, loại dữ liệu và bài kiểm thử. Không lưu danh tính người học.

- [ ] Tìm `LUMUS_CLASSROOM_PREVIEW` và nội dung chỉ giữ một phiên trong hướng dẫn desktop. Thay bằng hướng dẫn chọn khoa, kết nối, quản lý lớp, tắt lớp, ngắt, mở bài trong Classroom và cách nhận biết lần cập nhật lỗi. Ghi chính xác quyền Classroom, mục đích thông tin nhận diện, lưu trữ từng nền tảng, cách xoá dữ liệu máy và thu hồi quyền Google. Cập nhật cả hai ngôn ngữ, phân biệt với xuất Google Calendar.
- [ ] Kiểm tra các tệp thay đổi, không thêm tệp từ Downloads. Dùng JDK và SDK theo cấu hình máy. Chạy từ gốc kho:

```bash
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo fmt --manifest-path apps/android/core/Cargo.toml --all -- --check
desktop_tests
android_core_tests
cargo build --locked --manifest-path apps/desktop/Cargo.toml --bin lumus
android_gradle :app:testDebugUnitTest :app:assembleDebug
git diff --check
git status --short
```

- [ ] Xác nhận các lệnh trả mã 0 và ghi số test bỏ qua. Tách thử nghiệm Gmail thật khỏi suite mặc định. Khi có cấu hình và người dùng đang sẵn sàng cấp quyền, chạy `desktop_tests classroom_live_read -- --ignored --nocapture` với tệp thử cục bộ. Không in đường dẫn bí mật. Trên Android dùng máy đã đăng ký phù hợp. Nếu không có máy hay thiếu OAuth, ghi rõ chưa xác minh phần đó.
- [ ] Đối chiếu tình huống một lớp bốn bài không hạn với dữ liệu giả lập trên cả hai ứng dụng. Mô phỏng thêm một hạn qua nửa đêm, sửa rồi bỏ hạn, tắt lớp, chạy lại nền hai lần, chuyển tài khoản và mở lại sau khi thoát. Kỳ vọng không tạo bản sao, không nhắc bài bị tắt, không mở OAuth từ nền, không mất Courses hoặc thay sự kiện Calendar. Không sửa lớp hay nộp bài thật để tạo dữ liệu.
- [ ] Commit `Document Classroom permissions and local data controls` sau khi đối chiếu hướng dẫn với giao diện. Báo tệp đã đổi, kết quả tự động, giới hạn kiểm thử thực tế và rủi ro còn lại. Dừng trước phát hành.
