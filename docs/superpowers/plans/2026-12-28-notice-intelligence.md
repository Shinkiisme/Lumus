# Lumus Notice Intelligence Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Mỗi thiết bị hiển thị và báo một lần cho cùng sự kiện, tự quản lý hạn có đủ bằng chứng và đưa trường hợp chưa chắc chắn cho người dùng duyệt theo phương án B.

**Architecture:** Lõi Rust dùng chung đối chiếu bằng chứng trước khi tổng hợp thông báo và cung cấp cùng kết quả cho giao diện. Giữ nguyên dữ liệu nguồn, thêm chỉ mục nhóm cục bộ và đánh dấu việc tự tạo trong chính bản ghi việc riêng. Desktop và Android chỉ chuyển thao tác, trình bày và duy trì trạng thái giao diện hiện có.

**Tech Stack:** Rust, chrono, serde_json, sha2, Lumus Intelligence ngoại tuyến, Iced, UniFFI, Kotlin, Compose. Dùng phụ thuộc hiện có.

**Spec:** [Đặc tả đã duyệt](../specs/2026-12-28-notice-intelligence-design.md) (`fc78e54`). Đọc cả hai tài liệu trước khi thực hiện.

## Global Constraints

- “Xử lý tại máy trên desktop và Android bằng lõi Rust dùng chung.” Không thêm Gmail, Outlook, huấn luyện mới, phân hạng cá nhân, tóm tắt hoặc gửi nội dung lên dịch vụ AI.
- “Hai nơi nộp độc lập vẫn có hai nghĩa vụ, kể cả khi môn đã gộp hoặc trùng giờ.” Giữ nguyên mã bài, bài gốc, trạng thái nộp, danh sách từng nguồn, luồng lịch học và lịch thi. Portal chỉ cung cấp ngữ cảnh.
- “Tin mới, thay đổi thực sự và từng mốc nhắc đã cấu hình là các sự kiện khác nhau.” Giữ bộ lọc, giờ yên lặng, lần cài đặt đầu, tắt AI, lựa chọn nguồn và ranh giới tài khoản.
- “Không mặc định 23h59.” Không tự động sửa việc đã sửa tay, hoàn tất hay bị xoá. Không tự xuất hạn suy ra chưa duyệt sang Google Calendar.
- Không sửa trực tiếp binding sinh tự động. Chỉ dùng fixture giả, thư mục thử riêng, không chạm hồ sơ thật. Không đổi nhánh, thêm tệp ngoài phạm vi, chạy huấn luyện, phát hành hoặc push.
- Mỗi bước commit chỉ stage tệp và hunk của nhiệm vụ. Dừng nếu kiểm thử đỏ vì nguyên nhân khác hoặc dữ liệu cũ không còn đọc được.

## Review Focus

1. Hai liên kết cùng đường dẫn Moodle nhưng khác tham số `id` hoặc `d` vẫn là hai đối tượng. Kiểm thử ở bước 1.
2. Tin bị cắt ngay sau câu có hạn, bỏ mất câu huỷ phía sau. Không tự thêm việc. Kiểm thử ở bước 2.
3. Máy dừng sau khi lưu việc nhưng chưa lưu chỉ mục. Khởi động lại không sinh việc thứ hai. Kiểm thử ở bước 4.
4. Bản sao được ghim đã rơi khỏi lịch sử gần đây. Mở từ thông báo cũ vẫn đến đúng nhóm và bỏ ghim không mất bản gốc còn lại. Kiểm thử ở bước 7 và 8.
5. Android nhận kết quả đọc chậm sau khi đổi tài khoản. Không trả lại câu trích, thẻ hay nút hành động của phiên cũ. Kiểm thử ở bước 8.

---

## Bản đồ thay đổi và cách chạy

Các đường dẫn dưới đây tính từ gốc `repo`. Dùng tên rút gọn của thư mục trong toàn bộ kế hoạch. Các số dòng đối chiếu với `fc78e54`, ưu tiên tìm theo tên hàm khi số dòng dịch chuyển.

```bash
D=apps/desktop/src
A=apps/android/core/src
K=apps/android/app/src/main/java/io/lumus/android
T=apps/android/app/src/test/java/io/lumus/android
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export JAVA_HOME=/opt/android-studio/jbr ANDROID_NDK_HOME=/mnt/data/Android/ndk/30.0.16248370
check_notice_core() {
  cargo test --locked --manifest-path apps/desktop/Cargo.toml --bin lumus "$1" &&
  cargo test --locked --manifest-path apps/android/core/Cargo.toml --lib "$1"
}
```

| Vị trí | Trách nhiệm |
|---|---|
| Tạo `$D/reminders/grouping.rs` và `$D/reminders/grouping/store.rs` | So khớp, quyết định, lịch sử nhóm và phiên bản. Gắn module trong `$D/reminders.rs` vốn được `$A/lib.rs` biên dịch lại. |
| `$D/news.rs`, `$D/news_sources.rs`, `$D/reminders.rs` | Cung cấp bằng chứng trước khi định dạng, nhận sửa đổi, lập lô gửi. |
| `$D/personal.rs`, `$D/adjust.rs`, `$D/gcal.rs`, `$D/gcal/sync.rs`, `$A/book/{personal,adjust}.rs` | Vòng đời việc, duyệt và ngăn xuất ngoài ý muốn. |
| `$D/accounts.rs`, `$D/classroom.rs`, `$A/{account,api}.rs` | Thu hồi dữ liệu theo nguồn và phiên. |
| `$D/{ui,pins,notification_settings,preview}.rs`, `$A/api.rs`, `$K/{Inbox,LumusModel,Screens,Tabs}.kt` | Hộp thư, liên kết cũ, bộ đếm, chi tiết và thao tác. |

Thứ tự phụ thuộc là 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9. Các bước 1–4 kiểm thử hàm thuần và ghi trong thư mục thử. Chỉ kích hoạt tự tạo khi đường duyệt, gỡ nguồn và chặn xuất đã đầy đủ trên cả hai nền tảng ở bước 9. Không thêm cờ cấu hình phát hành. Đoạn mã trong từng bước mô tả hợp đồng và nhánh quyết định trọng yếu, đặt kiểm thử Rust cạnh hàm sở hữu bằng `#[cfg(test)]`. Chạy lệnh đỏ và xanh với cùng bộ lọc, kiểm tra số test thực chạy lớn hơn 0 trên đích liên quan.

### Task 1 — Phân biệt sự kiện, bản sao và nghĩa vụ nộp

**Tệp** · Sửa `$D/reminders.rs`, tạo `$D/reminders/grouping.rs` kèm test. Đọc `$D/agenda.rs`, `$D/classroom.rs` và `$D/intelligence.rs`.

**Giao diện** · Nhận dữ liệu đã lọc, dùng `crate::agenda::normalize` để so chữ. Xuất `relation(a: &Evidence, b: &Evidence) -> Relation` và `accepts(members: &[Evidence], next: &Evidence) -> bool`.

- [ ] 1. Viết test trước trong module mới, khai báo `#[path = "reminders/grouping.rs"] pub(crate) mod grouping;` trong `reminders.rs`. Dùng `Default` rỗng cho fixture thiếu dữ liệu.

```rust
#[test]
fn separate_targets_and_no_bridge() {
    let make = |id: &str| Evidence {
        scope: "hk2-2027/k24/csc10007".into(),
        action: "nop bai 3".into(),
        target: format!("https://courses.example/mod/assign/view.php?id={id}"),
        ..Default::default()
    };
    let a = make("12");
    let b = make("13");
    assert_eq!(relation(&a, &b), Relation::Separate);
    assert!(!accepts(&[a, b], &Evidence::default()));
}
```

- [ ] 2. Chạy `check_notice_core separate_targets_and_no_bridge`. Chờ lỗi thiếu kiểu hoặc hàm.
- [ ] 3. Tạo kiểu nội bộ. Các snippet rút gọn phạm vi trường, dùng `pub(crate)` cho trường cần truy cập từ module anh em, giữ các trường còn lại riêng tư. `owner` là định danh cục bộ có phạm vi nguồn, `scope` là tập thuộc tính chuẩn hoá có nhãn, `object` là định danh gốc kèm nguồn, `target` chỉ chứa định danh nơi phải nộp, `reference` là liên kết cụ thể được dẫn lại. `revision` chỉ dùng khi có thứ tự đáng tin từ nguồn. Không dùng thời điểm tải.

```rust
#[derive(Clone, Default, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Evidence {
    pub owner: String, pub scope: String, pub object: String, pub target: String,
    pub reference: String, pub action: String, pub text_hash: String,
    pub revision: Option<i64>, pub due: Option<i64>, pub complete: bool,
    pub correction: bool, pub cancelled: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Relation { Copy, Update, Cancel, Review, Related, Separate }
pub(crate) fn accepts(members: &[Evidence], next: &Evidence) -> bool {
    !members.is_empty() && members.iter().all(|m| relation(m, next) == Relation::Copy)
}
```

- [ ] 4. Trong `relation`, xét hai giá trị có thật trước khi so. Giới hạn so khớp trong tập chủ tài khoản đang kết nối trên cùng hồ sơ. So từng nhãn kỳ, năm, khoá, lớp, nhóm, môn, đợt, số bài và đối tượng. Giữ số và tham số phân biệt đối tượng kể cả fragment bài forum. Không dùng trang chủ, biểu mẫu tái sử dụng, URL lớp hay hai chuỗi rỗng làm chứng cứ.

```rust
let same = |x: &str, y: &str| !x.is_empty() && x == y;
if !a.target.is_empty() && !b.target.is_empty() && a.target != b.target {
    return Relation::Separate;
}
let linked = same(&a.object, &b.object) || same(&a.reference, &b.object)
    || same(&b.reference, &a.object) || same(&a.reference, &b.reference);
let exact = a.complete && b.complete && same(&a.scope, &b.scope)
    && same(&a.action, &b.action) && same(&a.text_hash, &b.text_hash);
```

- [ ] 5. Sau kiểm tra xung đột phạm vi, ưu tiên bản cũ đã biết, huỷ, đính chính, khác hạn và thay đổi nội dung trên cùng đối tượng trước `linked || exact`. Chỉ trả `Update` khi cùng nguồn và đích, có câu thay đổi, phiên bản mới hơn. Bản cùng URL mới bổ sung nội dung phải phân tích lại. Với hai văn bản đầy đủ khác nhau cùng URL mà chưa xác định được là sửa hay đăng lại, trả `Review`. Trường hợp chưa rõ trả `Review`, khác hành động cùng chủ đề trả `Related`. Sắp theo định danh ổn định trước khi nhóm, nếu khớp nhiều nhóm không tương thích thì giữ riêng và đề xuất. Không nối các nhóm qua tin thiếu mã.
- [ ] 6. Thêm test cho cùng nội dung nhưng khác HK1/HK2, K24/K25, nhóm, đợt, bài 1/10, hai URL `?d=1` và `?d=2`, cùng liên kết cụ thể từ hai nguồn, đảo thứ tự và tin trung gian không có mã. Chạy `check_notice_core grouping::`, kỳ vọng chỉ các bản xác định cùng sự kiện được gộp.
- [ ] 7. `git add "$D/reminders.rs" "$D/reminders/grouping.rs" && git commit -m "Distinguish duplicated announcements from separate submission targets"`.

### Task 2 — Trích hạn có bằng chứng và phân luồng duyệt

**Tệp** · `$D/reminders/grouping.rs`, `$D/news.rs` (Post, pack/unpack, change_source), `$D/news_sources.rs` (make_post, enrich_one, hydrate_from_cache), `$D/personal.rs` (cầu nối trích ngày), `$A/book/news.rs` nếu có literal Post. Test ngay tại module. Đọc `$D/news_deadlines.rs`, `$D/news_pdf.rs`, `$D/intelligence.rs` và `$A/ui.rs`.

**Giao diện** · Nhận `crate::intelligence::analyze(text, posted)`, `crate::ui::personal::deadlines(title, body, now)`. Xuất `decide(f: &Facts) -> Decision`. Vì Hint chỉ hiện trong `crate::ui`, thêm `pub(crate) fn deadline_candidates(title: &str, body: &str, now: chrono::NaiveDateTime) -> Vec<(String, String, String, bool)>` ở `ui::personal` với thân hàm `deadlines(title, body, now).into_iter().map(|h| (h.date, h.time, h.quote, h.expired)).collect()`. Gọi hàm này từ grouping. Không xuất cấu trúc nội bộ của AI qua UniFFI.

- [ ] 1. Viết test và chạy `check_notice_core clipped_notice_never_creates`, chờ thiếu `Facts` hoặc `decide`.

```rust
#[test]
fn clipped_notice_never_creates() {
    let mut f = Facts { explicit: true, relevant: true, ai_ready: true,
        candidates: 1, future: true, ..Default::default() };
    assert_eq!(decide(&f), Decision::Review);
    f.complete = true;
    assert_eq!(decide(&f), Decision::Create);
    f.candidates = 2;
    assert_eq!(decide(&f), Decision::Review);
}
```

- [ ] 2. Giữ nguồn nguyên văn, ngày đăng, câu dẫn và cờ đủ nội dung phân biệt bản xem trước, HTML lấy thành công và bản cắt tại `BODY_LIMIT`. Theo vết `clean_source`, `article_words` và các chỗ `take(BODY_LIMIT)` từ trước khi cắt. Mặc định thiếu bằng chứng là false. Thêm cột cuối trong `pack`, dùng `row.get(9).is_some_and(|s| s == "1")` trong `unpack`. Dùng `rg -n 'Post \{' "$D" "$A"` sửa mọi literal và fixture. Không lấy `fetched` làm bằng chứng đủ nội dung.
- [ ] 3. Tách hành động và câu trước khi gọi bộ trích ngày vì `news_deadlines::merge` có thể gộp hai việc cùng giờ. Chỉ tính hạn tương lai có ngày tháng năm và giờ gắn trực tiếp với hành động. Không lấy giờ kế thừa, ngày đăng hoặc thời gian mở đăng ký. Dùng `Finding.quote` kiểm lại trong nguồn, phân biệt câu phủ định với câu huỷ, dùng ngữ cảnh từ lớp đang theo dõi và khoá/kỳ khi có. Nếu bài nêu đối tượng chưa biết, không đặt `relevant`. PDF chỉ dùng kết quả quét sẵn thuộc đúng bài, thiếu toàn văn thì duyệt.
- [ ] 4. Thêm hàm quyết định thuần. `official` chỉ đúng khi trỏ chính xác bài có thật. `excluded` gồm câu lịch học, lịch thi, công bố, quá hạn, phủ định và không áp dụng. `conflict` gồm cả yêu cầu huỷ và bản sửa chưa rõ nguồn.

```rust
#[derive(Default)]
pub(crate) struct Facts {
    pub explicit: bool, pub relevant: bool, pub ai_ready: bool, pub complete: bool,
    pub candidates: usize, pub future: bool, pub official: bool, pub excluded: bool,
    pub conflict: bool, pub existing: bool, pub verified_change: bool,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision { Ignore, Link, Create, Move, Review }
pub(crate) fn decide(f: &Facts) -> Decision {
    if f.conflict { return Decision::Review; }
    if f.official { return Decision::Link; }
    if f.excluded || f.candidates == 0 { return Decision::Ignore; }
    if !(f.explicit && f.relevant && f.ai_ready && f.complete && f.future && f.candidates == 1) {
        return Decision::Review;
    }
    match (f.existing, f.verified_change) {
        (false, false) => Decision::Create,
        (true, true) => Decision::Move,
        _ => Decision::Review,
    }
}
```

- [ ] 5. Kiểm tra đầu vào thực tế với giờ cố định `08:00 01/01/2027`. Tin “Mở ngày 02/01/2027. Hạn đăng ký 17h ngày 05/01/2027. Công bố ngày 08/01/2027” chỉ gợi ý 17h ngày 05. Dùng `assert_eq!(decide(&Facts { official: true, ..Default::default() }), Decision::Link)` để bảo toàn bài chính thức khi tắt AI. Thử thiếu giờ, “48 giờ tới”, tài liệu bị cắt, hai việc cùng hạn, AI tắt, bản lưu 4/8/9 cột và nội dung PDF cũ đến sau khi đổi bài. Chạy `check_notice_core grouping:: && check_notice_core news::`, không có hạn tự tạo ở các ca mơ hồ.
- [ ] 6. Stage các tệp đã sửa trong mục này, chạy `git diff --cached --check && git commit -m "Gate inferred deadlines on complete local evidence"`.

### Task 3 — Chỉ mục nhóm, lựa chọn thủ công và lịch sử gửi

**Tệp** · Tạo `$D/reminders/grouping/store.rs` kèm test, sửa `$D/reminders/grouping.rs`. Khai báo `#[path = "grouping/store.rs"] pub(crate) mod store;` trong `grouping.rs`. Dùng `crate::read_optional`, `crate::reminders::save` và `crate::Result`.

**Giao diện** · `Index::load(dir: &Path) -> crate::Result<Self>`, `Index::save(&self, dir: &Path) -> crate::Result<()>`, `Index::classify(&mut self, row: Evidence, alias: String) -> String` trả mã nhóm, `Index::prune(&mut self, owner: &str) -> Vec<String>` trả nhóm mất nguồn cuối. `alias` là dấu nhận dạng bản Notice gốc, tách khỏi mã nhóm.

- [ ] 1. Thêm test dưới đây và chạy `check_notice_core delivery_key_keeps_windows`, chờ thiếu `Delivery`.

```rust
#[test]
fn delivery_key_keeps_windows() {
    let mut seen = std::collections::BTreeSet::new();
    let event = |window| Delivery::Due(7, 2000, window);
    assert!(seen.insert(event(24)));
    assert!(!seen.insert(event(24)));
    assert!(seen.insert(event(1)));
    assert!(seen.insert(Delivery::Due(7, 2200, 1)));
    assert!(seen.insert(Delivery::Changed("rev2".into())));
}
```

- [ ] 2. Dùng `notice-groups.json` cạnh `notices.json`. Lưu một phiên bản định dạng, nhóm theo mã ổn định, mỗi nhóm giữ nguồn đang hoạt động và tập lần báo. Không lưu token, HTML, bản sao toàn văn hay nội dung tài khoản vào khóa. Dạng lõi của một nhóm như sau, thêm dẫn chứng ngắn khi cần duyệt.

```rust
use std::collections::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub(crate) enum Delivery { New, Changed(String), Due(u64, i64, i64) }
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Group {
    pub members: BTreeMap<String, super::Evidence>,
    pub sent: BTreeSet<Delivery>,
    pub version: String,
    pub dismissed: BTreeSet<String>,
    pub task: Option<u64>,
    #[serde(default)] pub review: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub(crate) struct Index {
    pub schema: u8,
    pub groups: BTreeMap<String, Group>,
    pub splits: BTreeSet<(String, String)>,
}
```

- [ ] 3. Lấy dấu nhận dạng bằng `format!("{:x}", Sha256::digest(serde_json::to_vec(notice).map_err(|_| STATE_ERROR)?))` trên tuple gốc. Mã nhóm lấy từ định danh phạm vi và đối tượng đầu tiên đã sắp ổn định. Giữ mã đã cấp khi thêm nguồn. Dùng alias cũ để mở chi tiết sau khi bản mới hơn thay thế. Khoá sửa đổi lấy từ nội dung có ý nghĩa và hạn chuẩn, bỏ thời gian tải, thứ tự nguồn và dấu câu trình bày. Lưu các phiên bản đã xử lý để bản cũ đến muộn không đảo hạn.
- [ ] 4. Ghi `splits` theo cặp định danh đối tượng có thứ tự, chặn mọi đường gộp lại kể cả qua nguồn thứ ba. Duyệt gộp chỉ áp dụng cho cặp đã chọn, vẫn giữ nghĩa vụ độc lập. Chép trạng thái đã gửi phù hợp khi tách. Giới hạn lịch sử theo bản gần đây, ghim, việc còn liên kết và nguồn còn hiệu lực. Không dọn theo một lần thiếu mạng. Không khởi tạo lại khi JSON hỏng hoặc schema lạ.

```rust
let path = dir.join("notice-groups.json");
match crate::read_optional::<Index>(path)? {
    Some(i) if i.schema == 1 => Ok(i),
    Some(_) => Err("Không đọc được phiên bản dữ liệu nhóm thông báo."),
    None => Ok(Index { schema: 1, groups: BTreeMap::new(), splits: BTreeSet::new() }),
}
```

- [ ] 5. Test round-trip bằng `serde_json::to_vec` và `serde_json::from_slice::<Index>`. Ghi JSON hỏng trong thư mục thử mới rồi `assert!(Index::load(&dir).is_err()); assert_eq!(std::fs::read(dir.join("notice-groups.json")).unwrap(), b"{");`. Thử tách một nguồn trong nhóm ba, đóng mở lại, sao chép đến muộn, nguồn cuối bị gỡ. Chạy `check_notice_core grouping::`.
- [ ] 6. `git add "$D/reminders/grouping.rs" "$D/reminders/grouping/store.rs" && git commit -m "Persist scoped notice groups and distinct reminder windows"`.

### Task 4 — Việc suy ra, thay đổi hạn và bảo vệ Google Calendar

**Tệp** · `$D/personal.rs` (Entry, load, update_task, personal_action, remind, google_update), `$D/adjust.rs` (due_change, discover), `$D/gcal.rs` (danh sách sự kiện), `$D/gcal/sync.rs` (reconcile), `$A/book/personal.rs` (personal_save, personal_done, personal_delete, next_reminder_at), `$A/book/adjust.rs` (update, finish). Test cùng module.

**Giao diện** · Nhận `Decision`, `Group.version`, mã việc và hạn trước khi sửa. Xuất `personal::apply_inferred(group: &str, version: &str, title: &str, source: &str, expected: Option<&str>, due: &str) -> crate::Result<u64>` và `personal::calendar_items() -> crate::Result<Vec<agenda::Item>>`. Hàm ghi được gọi dưới khoá nhóm của bước 6, tự lấy khoá personal.

- [ ] 1. Thêm test trong `personal.rs` và chạy `check_notice_core recovered_inference_keeps_id`, chờ lỗi thiếu trường.

```rust
#[test]
fn recovered_inference_keeps_id() {
    let e = Entry { id: 17, inferred: Some(Inferred {
        group: "g".into(), version: "v1".into(), confirmed: false, edited: false,
    }), ..Default::default() };
    let bytes = serde_json::to_vec(&[e]).unwrap();
    let entries: Vec<Entry> = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(inferred_id(&entries, "g"), Some(17));
    assert!(!entries[0].exportable());
    assert!(Entry::default().exportable());
}
```

- [ ] 2. Thêm vào Entry trường `#[serde(default, skip_serializing_if = "Option::is_none")] inferred: Option<Inferred>`. Kiểm tra `rg -n 'Entry \{' "$D/personal.rs" "$A/book/personal.rs"`. Giữ metadata khi cập nhật thay vì dựng lại bản ghi mất nguồn. Phân biệt sửa tay với nút xác nhận, chỉ xác nhận tường minh mới cho phép xuất.

```rust
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Inferred { group: String, version: String, confirmed: bool, edited: bool }
fn inferred_id(entries: &[Entry], group: &str) -> Option<u64> {
    entries.iter().find(|e| e.inferred.as_ref().is_some_and(|i| i.group == group)).map(|e| e.id)
}
impl Entry {
    fn exportable(&self) -> bool { self.inferred.as_ref().is_none_or(|i| i.confirmed) }
}
```

- [ ] 3. Dưới khoá, đọc lại việc bằng `load()?`. Tìm theo group trước khi cấp ID, kiểm tra cả việc thủ công có liên kết cùng hành động. Nếu đã áp dụng phiên bản thì trả ID cũ. Với cập nhật, so `expected == Some(entry.due.as_str())`, `!entry.done`, `!meta.edited`, phiên bản và ngày giờ mới hợp lệ theo `exams::typed`. Nếu khác, đưa về duyệt. Với tạo mới, chỉ nhận `expected.is_none()`, hạn tương lai, title hợp lệ, ID duy nhất. Lưu Entry cùng metadata bằng `reminders::save` trước khi chốt liên hệ trong Index. Khôi phục bằng `inferred_id` nếu ứng dụng dừng giữa hai lần ghi. Không dùng ngày hôm nay để thay năm thiếu.
- [ ] 4. Ghi quyết định bỏ qua theo nhóm và phiên bản trước khi xoá hoặc hoàn tác, giữ ID khi đổi giờ. Hoàn tác thay đổi trả lại giá trị cũ nếu giá trị hiện tại vẫn khớp. Khi có bài chính thức đến sau, ngừng nhắc và bỏ bản suy ra nếu liên kết đúng bài chưa sửa, giữ việc đã sửa để duyệt. Bảo vệ luồng `adjust::discover` bằng cách loại việc do nhóm quản lý khỏi `due_change` và gộp đề xuất cùng việc, cùng phiên bản. Giữ `Moves`, `MovesAuto`, luồng lịch học và nhật ký phục hồi Android. Tắt cập nhật tự động thì đưa về duyệt. Không dùng cách kế thừa giờ của `due_change` để tự đổi hạn thiếu giờ.
- [ ] 5. Lọc ở cả tạo sự kiện `gcal.rs` và kiểm tra lại trong `gcal/sync.rs`. Giữ nguyên nhắc cục bộ, không đánh dấu việc ẩn như việc đã xoá trên Calendar. Chặn `google_update` sửa/xoá bản chưa được phép xuất kể cả khi trùng ID.

```rust
pub(super) fn calendar_items() -> crate::Result<Vec<agenda::Item>> {
    load()?.iter().filter(|e| e.exportable()).map(|e| e.item().ok_or(ERROR)).collect()
}
```

- [ ] 6. Kiểm tra chuyển 17h → 19h cùng ngày, cũ đến muộn, huỷ, ghi lỗi, xoá rồi đồng bộ, đánh dấu xong, sửa tay khi còn mở đề xuất và xuất sau xác nhận. Kiểm tra `assert_eq!(inferred_id(&entries, "g"), Some(17))` sau hai lần chạy với chỉ mục bị mất liên hệ, `assert_eq!(entries.len(), 1)`. Chạy `check_notice_core personal:: && check_notice_core adjust:: && check_notice_core gcal::`. Nếu `items()` hết người dùng sau khi thay hai chỗ gọi, đổi tên hàm cũ ngay tại chỗ và giữ bài kiểm thử cũ.
- [ ] 7. `git add "$D/personal.rs" "$D/adjust.rs" "$D/gcal.rs" "$D/gcal/sync.rs" "$A/book/personal.rs" "$A/book/adjust.rs" && git commit -m "Keep inferred deadlines recoverable and local until confirmed"`.

### Task 5 — Nguồn, đồng bộ lại và một lần báo

**Tệp** · `$D/reminders.rs` (Pending, queue, merge, collect, run_with, forums, remind, classroom_pass), `$D/news.rs` (alerts, new_announcements), `$D/personal.rs` (alerts, remind), `$D/reminders/grouping.rs` và `store.rs`. Test trong `reminders.rs` và `news.rs`.

**Giao diện** · `Pending::queue_evidence(&mut self, notice: Notice, silent: bool, evidence: Evidence, event: Delivery)`, `select(sent: &BTreeSet<Delivery>, event: Delivery, quiet: bool) -> bool` cho một nhóm, `project(index: &Index, raw: &[Notice]) -> Vec<Card>`. `Card` giữ `group: String`, `version: String`, `head: Notice`, `members: Vec<Notice>`, `quote: String`, `before: String`, `after: String`, `actions: Vec<Action>`. Định nghĩa Action ở bước này.

- [ ] 1. Chạy test đỏ `check_notice_core copy_does_not_spend_due` với các khẳng định sau.

```rust
#[test]
fn copy_does_not_spend_due() {
    let sent = BTreeSet::from([Delivery::New]);
    assert!(!select(&sent, Delivery::New, false));
    assert!(select(&sent, Delivery::Changed("v2".into()), false));
    assert!(select(&sent, Delivery::Due(8, 1234, 1), false));
    assert!(!select(&sent, Delivery::Due(8, 1234, 1), true));
}
```

- [ ] 2. Bổ sung metadata cho Pending mà vẫn giữ các lô `notices` và `silent` gốc. Ghép bằng dấu nhận dạng tuple, tính lại alias khi `Pending::merge` thêm tên trang, chuyển tiếp cả ở `classroom_pass`, loại metadata tương ứng sau `drop_submitted_notices`. Bài không hạn, diễn đàn, tin khoa, Courses, Classroom và nhắc cá nhân giữ mã nguồn trước khi tạo chuỗi hiển thị. Các loại khác đi qua `queue` nguyên trạng.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action { Merge, Split, Confirm, Edit, Dismiss, Undo }
fn select(sent: &BTreeSet<Delivery>, event: Delivery, quiet: bool) -> bool {
    !quiet && !sent.contains(&event)
}
```

- [ ] 3. Với tin trường, dùng `post.change_source()` trước khi thay nội dung bằng “Mở bài gốc…”. So dấu nội dung mới với phiên bản đã lưu ngay cả khi URL nằm trong danh sách seen. Giữ lọc `wanted`, `ignored`, thời gian cài đặt, ngày tương lai, cursor, khoảng đồng bộ và không báo bù lần đầu. Không lấy bản cache cũ làm đính chính. Với bài tập, dùng `item.site`, định danh tài khoản, `item.id`, `due` và `mark`, URL sau kiểm tra. Tin chỉ dẫn bài không tạo nghĩa vụ thứ hai.
- [ ] 4. Trong `run_with` sau khi thu Classroom, kiểm lại phiên và `retain_since`, trước `summary`, phân nhóm cả lô im lặng lẫn lô báo. Chọn một đại diện đủ điều kiện cho mỗi cặp nhóm và lần báo, không để bản im lặng che bản được phép báo. Dùng bộ tạm để chống trùng trong cùng lô. Truyền đúng đại diện cho `platform::notice_id`, giữ cờ Classroom của nhóm trên Android. Lưu tất cả nguồn hợp lệ vào lịch sử gốc cho `adjust`, MCP và ghim. Chỉ chọn một đại diện cho mỗi thẻ khi đọc, ưu tiên phiên bản hợp lệ mới nhất. Giữ nguyên hàng cũ không có metadata.
- [ ] 5. Chốt `sent` sau `notify` hoặc `notify_batch` thành công. Lưu chỉ mục và lịch sử gốc trước các checkpoint nguồn, kiểm tra lỗi ghi, không dùng lịch sử rỗng khi đọc lỗi. Lỗi chỉ mục thì giữ đường báo gốc, ngừng tự thay đổi việc và không ghi đè tệp hỏng. Trường hợp hệ điều hành nhận thông báo rồi tiến trình dừng trước ghi đĩa có thể báo lại. Không hứa giao dịch nguyên tử giữa hệ điều hành và tệp.
- [ ] 6. Thử một lô đảo thứ tự, hai đợt và khởi động lại, bản cùng URL sửa giờ, lỗi gửi rồi thử lại, bài đã nộp/hủy nộp, im lặng, báo khẩn, cùng thông báo qua hai nguồn. Thêm test `let mut sent = BTreeSet::new(); assert!(select(&sent, Delivery::New, false)); sent.insert(Delivery::New); assert!(!select(&sent, Delivery::New, false));` và dùng bộ đếm gọi gửi giả kiểm tra hai bản gốc → một lần gửi → một thẻ. Chạy `check_notice_core reminders:: && check_notice_core news::`.
- [ ] 7. `git add "$D/reminders.rs" "$D/news.rs" "$D/personal.rs" "$D/reminders/grouping.rs" "$D/reminders/grouping/store.rs" && git commit -m "Group eligible notices before delivery and retain their original sources"`.

### Task 6 — Duyệt thay đổi và vòng đời tài khoản

**Tệp** · `$D/reminders/grouping.rs`, `$D/reminders/grouping/store.rs`, `$D/accounts.rs`, `$D/classroom.rs`, `$D/reminders.rs` (clear_classroom), `$D/personal.rs`, `$A/account.rs`, `$A/api.rs`. Test trong store và personal.

**Giao diện** · `act(group: &str, version: &str, action: Action, member: &str, due: &str) -> crate::Result<()>`, `prune_owner(owner: &str) -> crate::Result<()>`. Nhận mã nguồn hoặc nhóm đối ứng qua `member`, tra lại trong dữ liệu tại máy. Không tin tên, URL hay giờ do giao diện truyền vào.

- [ ] 1. Viết test đỏ rồi chạy `check_notice_core stale_action_is_rejected`.

```rust
#[test]
fn stale_action_is_rejected() {
    assert!(!current("v1", "v2", true));
    assert!(!current("v1", "v1", false));
    assert!(!current("", "", true));
    assert!(current("v2", "v2", true));
}
```

- [ ] 2. Dưới khoá đồng bộ đọc lại nhóm, phiên bản, nguồn còn quyền, công việc và lựa chọn hiện tại. Từ chối hành động ngoài `card.actions`. Với Edit kiểm tra lại giờ tương lai và ngày hợp lệ. Dùng cùng mã quyết định cho desktop và UniFFI, công bố lỗi để tải lại khi đã thay đổi.

```rust
fn current(expected: &str, actual: &str, authorized: bool) -> bool {
    authorized && !expected.is_empty() && expected == actual
}
```

- [ ] 3. Merge chỉ nhận ứng viên đã đề xuất, Split kiểm tra thành viên, Confirm và Edit ghi qua đường việc riêng, Dismiss chỉ bỏ phiên bản này, Undo kiểm tra phiên bản và giá trị trước khi phục hồi. Lưu đề xuất cùng mã đối tượng, tiêu đề, nguồn, trích dẫn ngắn, hạn cũ/mới và quyết định đang chờ trong Group bằng các trường `#[serde(default)]`. Khi xác nhận thao tác có rủi ro, ghi ý định trước ghi việc, hoàn tất khi hai tệp đã nhất quán. Khi khởi động lại, đối chiếu ID và giá trị dự kiến trước khi phát lại.
- [ ] 4. Lấy khoá ngoài `reminders::lock` đúng một lần. Tách nhánh đã giữ khóa để `run_with` và đăng xuất gọi trực tiếp. Giữ thứ tự lấy khoá hiện có của Classroom, `adjust::mobile::lock` rồi `personal::lock` khi cần cả hai khoá ghi việc. Không gọi lại hàm lấy khoá từ nhánh đang giữ nó. Không giữ khoá personal qua I/O mạng. Kiểm tra phiên trước lúc gửi và trước ghi.
- [ ] 5. Móc vào nơi `prune_site` và `prune_classroom` đang chạy. Mất một nguồn thì tính lại đại diện, xóa trích dẫn và URL trong cả note, source, topic, cache và đề xuất thuộc nguồn đó. Mất nguồn cuối thì dừng nhắc việc chưa duyệt, giữ phần người dùng tự sửa và việc đã xác nhận. Dọn chỉ mục khi xoá toàn bộ dữ liệu. Test `assert_eq!(index.prune("fit:7"), vec!["only-fit".to_owned()]); assert!(index.groups.contains_key("mixed"));` với nhóm only-fit một thành viên và mixed có thêm Classroom. Thử cả khi lỗi lưu lúc thu hồi, không hiển thị dữ liệu của phiên trước.
- [ ] 6. Chạy `check_notice_core grouping:: && check_notice_core personal:: && check_notice_core classroom::` và `cargo test --locked --manifest-path apps/android/core/Cargo.toml --lib account::`. Kiểm tra đăng xuất từng trang, ngắt Classroom, đổi tài khoản cùng trang, mất mạng tạm thời và xoá dữ liệu trong hồ sơ thử.
- [ ] 7. Stage các tệp đã sửa trong mục này, `git diff --cached --check && git commit -m "Validate notice decisions against current account and task state"`.

### Task 7 — Hộp thông báo desktop và liên kết cũ

**Tệp** · `$D/ui.rs` (notice_key, mark_read, notice_groups, reader, Msg::Forget, mở từ platform::notice_id), `$D/pins.rs`, `$D/notification_settings.rs`, `$D/preview.rs` và `$D/reminders/grouping.rs`. Kiểm thử trong ui.rs.

**Giao diện** · Nhận `project(&Index, &[Notice]) -> Vec<Card>` và `act`. Xuất `inbox_members(recent: &[Notice], pinned: &[Notice]) -> Vec<Notice>` dùng để dựng ánh xạ alias. Không đổi `reminders::recent()` cho khách đọc tin gốc.

- [ ] 1. Viết test đỏ và chạy `cargo test --locked --manifest-path apps/desktop/Cargo.toml --bin lumus pinned_source_outlives_recent`.

```rust
#[test]
fn pinned_source_outlives_recent() {
    let saved = crate::preview::notices();
    let all = inbox_members(&saved[1..], &saved[..1]);
    assert!(all.contains(&saved[0]));
    assert_eq!(inbox_members(&saved, &saved[..1]).len(), saved.len());
}
```

- [ ] 2. Dựng tập nguồn rồi chiếu thành thẻ. Đọc danh sách ghim riêng khi hiển thị tab ghim, chỉ tính các đại diện có thành viên đã ghim. Dùng khóa nhóm và phiên bản cho trạng thái mới, ánh xạ `notice_key` cũ khi chưa có trạng thái nhóm. Bản sao đến sau không làm mất dấu đã đọc, phiên bản thay đổi thực sự trở thành chưa đọc.

```rust
fn inbox_members(recent: &[Notice], pinned: &[Notice]) -> Vec<Notice> {
    let mut all = recent.to_vec();
    for n in pinned {
        if !all.contains(n) { all.push(n.clone()); }
    }
    all
}
```

- [ ] 3. Tìm mọi nơi gán `self.notices` kể cả khởi động, cài đặt thông báo, tải lại và trở về từ preview. Giữ dữ liệu raw cho phân tích. Lọc theo mọi nguồn trong nhóm, tính bộ đếm từ thẻ, truyền đúng chỉ số sau lọc và nhóm ngày. Khi nhận ID cũ, tìm trong `card.members.iter().any(|n| platform::notice_id(n) == link)` với link khác rỗng. Trường hợp nhiều ứng viên mở danh sách. Bỏ ghim cả nhóm không xoá tin gần đây. Xoá khỏi hộp chỉ ảnh hưởng nhóm đã chọn và không gây gửi lại.
- [ ] 4. Trong reader hiện từng nguồn, câu dẫn, hạn cũ và mới. Dùng `agenda::browser_url` trước khi mở. Chỉ hiển thị hành động hợp lệ, cho sửa giờ qua biểu mẫu sẵn có. Sau `act` tải lại thẻ và việc, đóng chi tiết khi mất quyền. Thêm fixture preview cho hai nguồn, bản sửa cùng ngày, không ghi dữ liệu thật. Kiểm tra bàn phím, tiêu đề dài và chế độ sáng/tối ở 1000×600.
- [ ] 5. Chạy `cargo test --locked --manifest-path apps/desktop/Cargo.toml --bin lumus notice && cargo test --locked --manifest-path apps/desktop/Cargo.toml --bin lumus pinned_source_outlives_recent`. Kiểm tra lọc, ghim, xoá, đọc tất cả và mở ID thành viên không phải đại diện. `git add "$D/ui.rs" "$D/pins.rs" "$D/notification_settings.rs" "$D/preview.rs" "$D/reminders/grouping.rs" && git commit -m "Show grouped notices and review deadline changes on desktop"`.

### Task 8 — UniFFI và hộp thông báo Android

**Tệp** · `$A/api.rs` (NoticeInfo, notices), `$K/Inbox.kt`, `$K/LumusModel.kt` (loadNotices, readNotice, nhánh mở từ link, sessionGen), `$K/Screens.kt` (NoticesScreen, Reader), `$K/Tabs.kt` (NoticeRow). Tạo `$T/InboxGroupTest.kt`. Đọc `$K/ReminderWorker.kt` và `$K/ReminderAlarm.kt`.

**Giao diện** · Thêm `#[uniffi::export] pub fn notice_groups(pinned: Vec<NoticeInfo>) -> Result<Vec<NoticeGroup>>` và `notice_decision(group: String, version: String, action: String, member: String, due: String) -> Result<()>` trong api.rs với Result của api. Giữ `notices()` và sáu trường NoticeInfo để đọc ghim cũ. Kotlin nhận `noticeGroups` và `noticeDecision`.

- [ ] 1. Tạo test JUnit, chạy `(cd apps/android && ./gradlew --max-workers=2 :app:testDebugUnitTest --tests 'io.lumus.android.InboxGroupTest')`. Chờ thiếu hàm Kotlin.

```kotlin
package io.lumus.android

import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.NoticeInfo

class InboxGroupTest {
    @Test fun pinnedAliasAndSessionChange() {
        val old = NoticeInfo(1L, "Tin trường", "Tin", "https://fit.hcmus.edu.vn/a", "", null)
        val head = old.copy(at = 2L, link = "https://hcmus.edu.vn/b")
        val members = listOf(head, old)
        assertTrue(members.hasLink(old.link))
        assertFalse(members.hasLink(""))
        assertNull(inboxForSession(3L, 4L, Inbox(members)))
        assertEquals(members, inboxForSession(4L, 4L, Inbox(members))?.items)
    }
}
```

- [ ] 2. Tái dùng chuyển đổi `content.mobile()` và `reminders::tidy` của notices. Ghim cũ trên Android đã chuẩn hoá nội dung khác Rust, nên ghép bằng tuple sau chuyển đổi hoặc alias Android lưu khi đã thấy bản gốc. Không tính hash Rust từ văn bản đã tidy. Không dùng link riêng làm khoá ghép. Đầu vào ghim cũ chỉ dùng hiển thị, không làm bằng chứng ghi việc. Kiểm tra quyền theo phiên. Chỉ ánh xạ các giá trị `merge, split, confirm, edit, dismiss, undo`, từ chối chuỗi lạ.

```rust
#[derive(uniffi::Record)]
pub struct NoticeGroup {
    pub group: String, pub version: String, pub head: NoticeInfo,
    pub members: Vec<NoticeInfo>, pub quote: String, pub before: String,
    pub after: String, pub actions: Vec<String>,
}
```

- [ ] 3. Giữ nguyên kiểu `Inbox.items` cho các caller, thêm bảng tra `Map<NoticeInfo, NoticeGroup>` mặc định rỗng. Trong InboxStore.update ghép ghim với lần đọc gần đây trước khi lọc deleted, giữ khóa cũ cho dữ liệu chưa nhóm. Đánh dấu theo nhóm và phiên bản, tìm link cũ trong thành viên. Dùng các hàm sau ở luồng thực và kiểm tra `sessionGen` trước khi phát kết quả, kể cả sau ngoại lệ.

```kotlin
internal fun List<NoticeInfo>.hasLink(link: String) =
    link.isNotBlank() && any { it.link == link }
internal fun inboxForSession(start: Long, current: Long, inbox: Inbox): Inbox? =
    inbox.takeIf { start == current }
```

- [ ] 4. Trong `loadNotices` chụp `sessionGen` trước khi chờ khoá, kiểm tra lại trước đọc và sau IO. Đổi tài khoản phải dọn bảng tra và đóng Reader cũ. Trong Reader dùng nút mở từng nguồn, câu gốc và thao tác duyệt như desktop. Tránh lồng sheet. Đưa quyết định qua IO, làm mới việc, agenda và bộ đếm, đặt lại `ReminderAlarm.schedule` sau khi đổi hạn. Không chạy phân loại lại trong Compose.
- [ ] 5. Chạy lại test JUnit và `(cd apps/android && ./gradlew --max-workers=2 :app:testDebugUnitTest :app:assembleDebug --console=plain)`. Yêu cầu test mới thực chạy, binding tái sinh và APK debug thành công. Thử ghim cũ, lọc, xoá, đọc, mở link, quay lại và mất nguồn khi Reader mở.
- [ ] 6. `git add "$A/api.rs" "$K/Inbox.kt" "$K/LumusModel.kt" "$K/Screens.kt" "$K/Tabs.kt" "$T/InboxGroupTest.kt" && git commit -m "Expose grouped notice review and protect Android inbox sessions"`.

### Task 9 — Bật phương án B và kiểm thử xuyên suốt

**Tệp** · `$D/reminders.rs`, `$D/reminders/grouping.rs`, `$D/news.rs` (news_action), `$A/book/news.rs` (news_inner), `$D/personal.rs`, `$A/book/personal.rs` (news_scan). Tạo `$D/reminders/grouping/replay.rs` cho các tình huống kiểm thử chung. Khai báo `#[cfg(test)] #[path = "grouping/replay.rs"] mod replay;` trong grouping.rs. Kiểm tra nơi dùng kết quả `news_pdf.rs` và `$K/ReminderWorker.kt`. Không dùng hồ sơ thật.

**Giao diện** · `reconcile_deadlines(index: &mut Index, rows: &[Evidence], now: chrono::NaiveDateTime) -> crate::Result<()>` nhận bằng chứng và tra câu dẫn, hành động, phiên bản đã phân tích từ nhóm. Gọi cùng hàm qua đường đang giữ khoá trong `run_with` hoặc lấy khoá một lần khi làm mới foreground. Dùng `apply_inferred` của bước 4 và lưu kết quả duyệt của bước 6.

- [ ] 1. Viết test trong replay với dữ liệu độc lập, cố định ngày giờ, tiêm thư mục thử và hàm gửi giả vào đoạn xử lý lô tách từ `run_with`. Chạy `check_notice_core grouping::replay` trước khi nối đường ghi. Ca tin đủ điều kiện phải đỏ do chưa tạo việc. Ghi số liệu thật từ lô, không gán kết quả bằng giá trị kỳ vọng. Tạo hàm test `#[test] fn replay_first_and_copy()` gọi `assert_first_and_copy` với hai lần chạy bên dưới, đếm thẻ và việc đang có, số lần gửi phát sinh riêng của từng lô và số thẻ đang chờ duyệt.

```rust
#[derive(Debug, Eq, PartialEq, Default)]
struct Counts { cards: usize, popups: usize, tasks: usize, reviews: usize }
fn assert_first_and_copy(first: Counts, copy: Counts) {
    assert_eq!(first, Counts { cards: 1, popups: 1, tasks: 1, reviews: 0 });
    assert_eq!(copy, Counts { cards: 1, popups: 0, tasks: 1, reviews: 0 });
}
```

- [ ] 2. Cho tin FIT ngày 01/01/2027 “Sinh viên K24 đăng ký HK2 đợt 1. Hạn đăng ký 17h ngày 05/01/2027” và một diễn đàn dẫn đúng bài với hồ sơ K24. Phát lại theo cả hai thứ tự, dùng `assert_first_and_copy` khi tin đầy đủ đến trước. Với bản chỉ có liên kết đến trước, lần đầu có một thẻ và chưa tạo việc, sau khi tải đủ nội dung mới tạo. Xác minh đọc lại từ tệp sau khi khởi động mới. Kiểm tra một bản đính chính cùng nguồn đến 19h, sau đó phát lại bản 17h. Chỉ có một lần báo đổi hạn, giữ ID và hạn 19h.
- [ ] 3. Nối xử lý sau khi đã thu đủ nguồn, trước khi phát và chốt lịch sử. Tách bước tính nhắc cá nhân khỏi vị trí cũ trước Classroom để hạn vừa thay không báo theo giờ cũ. Thay đổi việc chỉ khi đầu vào được phép theo cài đặt và không phải lô khởi tạo lịch sử. Trong foreground chỉ phân tích lại bài còn liên kết, không phát riêng hoặc tiêu thụ lần báo của worker. Kết quả quét PDF chỉ áp dụng nếu vẫn đúng phiên và người dùng chưa sửa bản nháp. Không ghi lại lịch sử chỉ vì đọc hộp thư.

```rust
match decide(&facts) {
    Decision::Create | Decision::Move => {
        let id = crate::ui::personal::apply_inferred(
            group_id, &group.version, title, source, expected, due,
        )?;
        group.task = Some(id);
    }
    Decision::Review => group.review = Some(group.version.clone()),
    Decision::Link | Decision::Ignore => group.review = None,
}
```

- [ ] 4. Kiểm tra `Decision::Link` qua bước thay thế việc ở mục 4 trước khi xoá trạng thái duyệt. Bảo đảm `expected` chỉ được truyền khi đổi hạn, nguồn văn bản mới không tự sửa bài chính thức. Khi lỗi ghi, giữ lại đề xuất, không làm mất lần báo. Tránh hai thông báo cho cùng việc mới trong cửa sổ nhắc hiện tại, giữ nguyên các mốc nhắc tiếp theo và giờ yên lặng.
- [ ] 5. Chạy ma trận dưới đây ở cả hai đích. Đếm riêng số gộp đúng, gộp nhầm, bỏ sót, tạo đúng hạn, tạo sai và sửa sai. Ghi số ca mỗi nhóm và mẫu lỗi trong báo cáo. Không dùng dữ liệu eval để chỉnh ngưỡng, không suy ra độ chính xác sản phẩm từ fixture.

| Tình huống | Điều phải quan sát | Bước |
|---|---|---|
| Cùng liên kết, cùng nội dung, hai đợt, thứ tự đảo, nguồn im lặng | Một thẻ, đầy đủ nguồn, một lần báo khi đủ điều kiện | 1, 3, 5 |
| Hai bài khác đích, khác nhóm, kỳ, khoá, đợt, tin trung gian thiếu mã | Không mất việc, không ngừng nhắc bài kia khi nộp một bài | 1, 5 |
| Tin mơ hồ, PDF, hai nghĩa vụ cùng giờ, hết hạn, tắt AI, trang chỉ có tiêu đề | Duyệt khi có căn cứ, không tự ghi sai | 2, 9 |
| Cùng URL sửa giờ, báo huỷ, mâu thuẫn, người dùng sửa, hoàn tác, nộp và huỷ nộp | Một quyết định mỗi phiên bản, lịch nhắc đúng, không ghi đè | 3–6 |
| Mất mạng, JSON lỗi, tiến trình dừng, hai lần làm mới, gửi lỗi, giờ yên lặng | Không mất bản gốc, không tự tạo trùng, thử lại đúng mốc | 3–6 |
| Ghim cũ, đổi phiên, ngắt nguồn, xoá dữ liệu, Calendar bật | Không lộ dữ liệu hoặc xuất hạn chưa duyệt, giữ việc được xác nhận | 4, 6–8 |

- [ ] 6. Chạy kiểm tra toàn bộ từ gốc repo, dừng khi có lỗi. Nếu thiếu môi trường, ghi rõ mục chưa chạy. Kiểm tra số test bị bỏ qua và báo cáo JUnit, không tính test bị bỏ qua là đạt.

```bash
(
  set -e
  for manifest in apps/desktop/Cargo.toml apps/android/core/Cargo.toml; do
    cargo fmt --manifest-path "$manifest" --all -- --check
    if [ "$manifest" = apps/desktop/Cargo.toml ]; then target=(--bin lumus); else target=(--lib); fi
    cargo clippy --locked --manifest-path "$manifest" "${target[@]}" --tests -- -D warnings
    cargo test --locked --manifest-path "$manifest" "${target[@]}"
  done
  cargo build --locked --manifest-path apps/desktop/Cargo.toml --bin lumus
  (cd apps/android && ./gradlew --max-workers=2 :app:testDebugUnitTest :app:assembleDebug --console=plain)
  git diff --check
)
```

- [ ] 7. Kiểm tra bằng dữ liệu giả trên desktop Xvfb 1000×600 và Android màn hẹp. Mở từ thông báo cũ, đánh dấu đọc, ghim, tách, duyệt, sửa, hoàn tác và đổi tài khoản. Quan sát bộ đếm, câu trích, nguồn gốc, hạn trong Hôm nay, Deadline, Lịch, mốc báo kế tiếp và không có sự kiện xuất ngoài khi chưa duyệt. Ghi rõ nếu chỉ kiểm tra bằng mô phỏng.
- [ ] 8. Stage riêng các tệp thay đổi của mục 9. Chạy `git diff --cached --check && git diff --cached --stat` rồi `git commit -m "Apply verified deadline changes across foreground and background refreshes"`. Báo cáo từng nền tảng, số ca đạt, lỗi còn lại và giới hạn gửi khi tiến trình chết sau khi hệ điều hành đã nhận thông báo.

## Điều kiện hoàn tất

Không gộp sai hay tự thay đổi sai trong các ca kiểm thử bắt buộc, không mất nguồn, không tự xuất hạn chưa duyệt, không báo lặp khi phát lại thành công. Trường hợp chưa chứng minh an toàn phải chuyển về duyệt trước khi bật đường ghi. Giai đoạn 2 nằm ngoài kế hoạch này.
