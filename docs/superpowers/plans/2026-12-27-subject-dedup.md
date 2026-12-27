# Subject Deduplication and Merging Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Merge duplicate courses within the same term in the **Môn học** tab on both desktop and Android — covering Courses LT/TH, multiple Moodle sites, and Courses ↔ Google Classroom — with strict auto-matching, local manual merge/split (`subject-merges.json`), and unified detail views that preserve original sources and disk paths.

**Architecture:** Place code extraction, Vietnamese-aware name normalization, strict grouping with `MergeStore` precedence (`Split` > `Merge` > `Auto`), teacher/document/link deduplication, and Classroom metadata projection inside a single shared Rust module (`apps/desktop/src/subjects/merge.rs`), compiled into both desktop and `apps/android/core`. Expose updated UniFFI records (`SubjectInfo`, `SubjectDetail`, `SubjectSource`, `ClassroomWorkInfo`) plus `subject_merge` and `subject_split` so Android Kotlin UI renders identically without duplicating matching rules.

**Tech Stack:** Rust (desktop Iced + `apps/android/core` UniFFI), Kotlin + Jetpack Compose + Material 3, serde/serde_json, reqwest, chrono.

**Spec:** `docs/superpowers/specs/2026-12-27-subject-dedup-design.md` (commit `c2c3f03`).

## Global Constraints

- Không gộp các môn ở khác học kỳ `Option<Term>` (ví dụ học lại hoặc học cải thiện).
- Không gộp ở **Hôm nay**, **Deadline**, **Lịch** hay khi xuất **Google Calendar**; hạn nộp ở các nền tảng khác nhau giữ độc lập để tránh bỏ sót bài cần nộp.
- Không sửa đổi lớp trên Courses hay Google Classroom.
- Không di chuyển thư mục tệp đã tải trên máy (`materials/<site>/<owner>/<course_id>/`).
- Tuỳ chỉnh gộp/tách lưu cục bộ trên từng máy tại `subject-merges.json` trong thư mục dữ liệu ứng dụng (không chứa thông tin đăng nhập).
- Thứ tự ưu tiên: **Tách thủ công** > **Gộp thủ công** > **Tự gộp chặt**.
- Các quy tắc liên quan tới Classroom được tự động dọn khi ngắt kết nối Classroom; các quy tắc liên quan tới một trang Courses được dọn khi đăng xuất trang đó hoặc đăng xuất tất cả; khi xoá toàn bộ dữ liệu trên máy, `subject-merges.json` bị xoá.
- On Android, never nest `ChoiceSheet` / `ModalBottomSheet` inside another sheet. On desktop, keep merge/split controls inline inside `course_view` (no nested modal).
- Build env: `CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`; Android Gradle: `JAVA_HOME=/opt/android-studio/jbr ANDROID_NDK_HOME=/mnt/data/Android/ndk/30.0.16248370`.

## Review Focus

1. Transitive auto-merge bridge across two different valid codes (`CSC10001`, `MTH00041`) via an untagged Classroom class with the same normalized name -> neither code merges and the ambiguous Classroom class stays standalone (tested in Task 2).
2. Transitive manual split on a 3-source group (`[FIT LT, FIT TH, Classroom]`) -> splitting `Classroom` keeps `FIT LT + FIT TH` merged and keeps `Classroom` separate across reloads without pulling it back via `FIT TH` (tested in Task 2).
3. Corrupt or stale `subject-merges.json` (malformed JSON or rules referencing unenrolled course IDs) -> stale IDs ignored safely, malformed JSON degrades gracefully without breaking the Subjects tab, and pruning touches only matching site/Classroom rules (tested in Task 2).
4. Deleting the downloaded copy of a deduplicated document when a sibling merged course has an online copy -> deletes only the original course's disk folder and surfaces the sibling's online copy for download again (tested in Task 2 and Task 4).
5. Classroom class with missing or root `alternateLink` (`""` or `"https://classroom.google.com/"`) and disconnecting Classroom while viewing a standalone or merged detail screen -> hides Classroom open button; disconnect removes `classroom:*` rules, leaves Courses intact, and cleanly closes standalone Classroom detail (tested in Task 1, Task 3, and Task 5).

---

### Task 1: Enrich Classroom Metadata & Module Visibility

**Files:**
- Modify: `apps/desktop/src/ui.rs:51`
- Modify: `apps/desktop/src/classroom/api.rs`
- Modify: `apps/desktop/src/classroom/term.rs`
- Modify: `apps/desktop/src/classroom.rs`

**Interfaces:**
- Consumes: `parse_course_term` from `shared.rs`, `crate::ui::subjects::merge::prune_classroom()` (defined in Task 2).
- Produces:
  - `pub(crate) mod subjects;` in desktop `ui.rs`
  - `Class.link: String` (`#[serde(default)]`)
  - `ClassView.section: String`, `ClassView.link: String`, `ClassView.foreign_term: bool`
  - `term::foreign_term(c: &Class, current: (i32, u8)) -> bool`
  - `api::direct_classroom_link(raw: &str) -> String`

- [ ] **Step 1: Add unit tests for direct Classroom course links and `foreign_term`**
  - Update `apps/desktop/src/classroom/api.rs` tests to check valid direct `alternateLink` is kept while `""`, `"https://classroom.google.com/"`, and off-origin URLs become empty.
  - Add `foreign_term` test in `apps/desktop/src/classroom/term.rs` covering same term (`false`), prior term (`true`), conflicting name/section (`true`), and undated/no-term (`false`).
- [ ] **Step 2: Run tests to verify failure before implementation**
  - Run: `cargo test --manifest-path apps/desktop/Cargo.toml --bin lumus classroom::`
- [ ] **Step 3: Implement `direct_classroom_link`, `Class.link`, `ClassView.{section,link,foreign_term}`, `foreign_term`, and `pub(crate) mod subjects;`**
  - Call `let _ = crate::ui::subjects::merge::prune_classroom();` in `classroom::disconnect()` after `Store::local().clear()`.
- [ ] **Step 4: Run tests (completed alongside Task 2 commit so `prune_classroom` compiles)**

---

### Task 2: Shared Rust Dedup, Merge Store & Detail Merging

**Files:**
- Create: `apps/desktop/src/subjects/merge.rs`
- Modify: `apps/desktop/src/subjects.rs`
- Modify: `apps/desktop/src/accounts.rs`
- Modify: `apps/android/core/src/api.rs`
- Modify: `apps/android/core/src/account.rs`

**Interfaces:**
- Produces:
  - `moodle_key(site: Site, course_id: u64) -> String`
  - `classroom_key(class_id: &str) -> String`
  - `term_key(term: Option<Term>) -> String`
  - `extract_code(text: &str) -> Option<String>`
  - `normalize_subject_name(raw: &str) -> String`
  - `MergeRule { term, a, b }`, `MergeStore { merges, splits }` with `load`, `load_from`, `save`, `save_to`, `merge_groups`, `split_member`, `prune_classroom`, `prune_classroom_in`, `prune_site`, `prune_site_in`, `prune_all_courses_in`
  - `SubjectGroup`, `SourceEntry`, `GroupDoc`, `GroupLink`, `ClassroomWorkItem`, `MergedDetail`
  - `group_subjects(moodle: &[Subject], classroom: &[crate::classroom::ClassView], current_term: Term, store: &MergeStore) -> Vec<SubjectGroup>`
  - `group_end_keys(moodle: &[Subject]) -> Vec<(String, String)>`
  - `merge_teachers(raw: &[(Subject, Detail)]) -> Vec<(String, Option<String>)>`
  - `normalize_section(s: &str) -> String`
  - `normalize_link_url(raw: &str) -> String`
  - `merge_detail(group: &SubjectGroup, raw_contents: &[(Subject, Detail)], raw_contacts: &[(Subject, Detail)], local: &[Saved]) -> MergedDetail`
  - `Ended::set_all(&mut self, keys: &[(String, String)], target: bool, day: NaiveDate, preview: bool) -> Result<()>`

- [ ] **Step 1: Write unit tests in `apps/desktop/src/subjects/merge.rs`**
  - Cover all 11 spec scenarios and all 5 Review Focus items:
    1. LT and TH same code on same site merge.
    2. FIT and HCMUS same code merge.
    3. Courses and Classroom match by course code or normalized name.
    4. Different valid codes with identical normalized name never auto-merge.
    5. `Giải tích 1` vs `Giải tích 2`, and different terms never merge.
    6. Classroom foreign term never auto-merges into current term.
    7. Transitive bridge across two valid codes via untagged Classroom prevented.
    8. Manual merge of abbreviated Classroom + manual split surviving reload + 3-source transitive split.
    9. Classroom off/disconnect removes source cleanly without losing Courses.
    10. Malformed JSON and stale IDs handled gracefully; `prune_site` / `prune_classroom` scoped properly.
    11. Teacher dedup prefers email; doc dedup prefers downloaded copy and merges normalized sections contiguously; deleting local copy surfaces sibling online copy; link dedup normalizes `?usp=sharing` and trailing slash; partial Moodle error preserves sibling docs and Classroom work.
- [ ] **Step 2: Implement `apps/desktop/src/subjects/merge.rs`, `Ended::set_all`, and prune hooks in `accounts.rs`, `api.rs`, `account.rs`**
- [ ] **Step 3: Verify desktop Rust checks**
  - Run: `cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check && cargo clippy --locked --manifest-path apps/desktop/Cargo.toml --bin lumus --tests -- -D warnings && cargo test --locked --manifest-path apps/desktop/Cargo.toml --bin lumus subjects::merge classroom::`
- [ ] **Step 4: Commit Tasks 1 & 2**
  - `git add apps/desktop/src/ui.rs apps/desktop/src/classroom.rs apps/desktop/src/classroom/api.rs apps/desktop/src/classroom/term.rs apps/desktop/src/subjects.rs apps/desktop/src/subjects/merge.rs apps/desktop/src/accounts.rs apps/android/core/src/api.rs apps/android/core/src/account.rs`
  - `git commit -m "Add shared subject deduplication and merging core"`

---

### Task 3: Desktop Subjects Tab & Unified Detail UI

**Files:**
- Modify: `apps/desktop/src/gcal/classroom.rs`
- Modify: `apps/desktop/src/subjects.rs`
- Modify: `apps/desktop/src/ui.rs`

**Interfaces:**
- Consumes: `subjects::merge::*` and `gcal::classroom::Panel::classes()`.
- Produces:
  - Unified `Môn học` cards combining Moodle courses and followed Classroom classes.
  - Unified `course_view` with source open buttons (hiding empty Classroom link), inline `Gộp với môn khác` picker, `Nguồn trong môn` + `Tách`, deduped `Giảng viên`, `Bài tập Classroom`, merged `Tài liệu môn học` with per-item source tags when >= 2 Moodle sources, and `download`/`open`/`delete` operating on original `Subject`.
  - `App::sync_subjects_after_classroom(&mut self)` invoked after `Msg::Classroom(Action::Done(..))`.

- [ ] **Step 1: Update `gcal/classroom.rs` (`classes()`, remove dead `Panel::subjects`, `expanded`, `Action::Expand`)**
- [ ] **Step 2: Update `subjects.rs` (`State`, `Action`, `fetch_group_details`, `fetch_group_contacts`, `subject_groups`, `sync_after_classroom`, `subjects_view`, `course_view`) and wire `ui.rs`**
- [ ] **Step 3: Update existing `subjects.rs` tests for `Select(String)` and add tests for merged LT+TH end/download/delete, standalone Classroom detail & disconnect, and manual merge/split transitions**
- [ ] **Step 4: Run desktop `fmt`, `clippy`, `test`, `build`**
  - Run: `cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check && cargo clippy --locked --manifest-path apps/desktop/Cargo.toml --bin lumus --tests -- -D warnings && cargo test --locked --manifest-path apps/desktop/Cargo.toml --bin lumus --quiet && cargo build --locked --manifest-path apps/desktop/Cargo.toml --bin lumus`
- [ ] **Step 5: Commit**
  - `git add apps/desktop/src/subjects.rs apps/desktop/src/gcal/classroom.rs apps/desktop/src/ui.rs`
  - `git commit -m "Integrate merged subjects and Classroom detail on desktop"`

---

### Task 4: Android Rust Core & UniFFI Exports

**Files:**
- Modify: `apps/android/core/src/classroom_api.rs`
- Modify: `apps/android/core/src/book/subjects.rs`

**Interfaces:**
- Consumes: `subjects::merge::*`, `crate::classroom::data()`.
- Produces:
  - Updated `SubjectInfo` (`classroom_work: u32`, `source_count: u32`, `search_text: String`)
  - New records `SubjectSource`, `ClassroomWorkInfo`
  - Updated `DocInfo` (`source: String`), `LinkInfo` (`source: String`)
  - Updated `SubjectDetail` (`sources`, `classroom_work`, `can_end`)
  - New UniFFI exports `subject_merge(subject: String, target: String) -> Result<String, LumusError>` and `subject_split(subject: String, source_key: String) -> Result<String, LumusError>`

- [ ] **Step 1: Call `crate::ui::subjects::mobile::forget()` after `classroom::{sync, set_mode, disconnect}` in `classroom_api.rs`**
- [ ] **Step 2: Update `book/subjects.rs` types, `Book`, `subjects`, `subject_detail`, `subject_contacts`, `subject_download`, `subject_remove`, `subject_set_ended`, `sample`, and add `subject_merge` / `subject_split`**
- [ ] **Step 3: Add unit tests in `book/subjects.rs` covering grouped `subjects()`, standalone Classroom detail without Moodle calls, `subject_merge` / `subject_split` persistence, `subject_set_ended` across merged courses, `subject_remove` surfacing sibling online doc, partial error tolerance, and rule cleanup on disconnect/logout/sign_out_all**
- [ ] **Step 4: Run Android Rust core `fmt`, `clippy`, `test`**
  - Run: `cargo fmt --manifest-path apps/android/core/Cargo.toml --all -- --check && cargo clippy --locked --manifest-path apps/android/core/Cargo.toml --lib --tests -- -D warnings && cargo test --locked --manifest-path apps/android/core/Cargo.toml --lib --quiet`

---

### Task 5: Android Kotlin UI & ViewModel + Gradle Verification

**Files:**
- Modify: `apps/android/app/src/main/java/io/lumus/android/Classroom.kt`
- Modify: `apps/android/app/src/main/java/io/lumus/android/LumusModel.kt`
- Modify: `apps/android/app/src/main/java/io/lumus/android/Subjects.kt`
- Create: `apps/android/app/src/test/java/io/lumus/android/SubjectsTest.kt`

**Interfaces:**
- Consumes: Updated UniFFI types and `subjectMerge`, `subjectSplit`.
- Produces:
  - Unified `SubjectsTab` reading exclusively from `ui.subjects`.
  - Unified `SubjectScreen` with source links, Ended toggle when `canEnd`, single `ChoiceSheet` for `MERGE` / `SPLIT` (zero nested sheets), `Giảng viên`, `Bài tập Classroom`, `Tài liệu` and `Liên kết` with source tags.
  - Pure testable helpers `subjectCardSubtitle`, `docRowSubtitle`, `subjectMatchesQuery`.

- [ ] **Step 1: Remove unused `ClassroomSubjects` from `Classroom.kt`**
- [ ] **Step 2: Wire `subjectMerge`, `subjectSplit`, `readClassroom` subject refresh, and `clearClassroomScreens` in `LumusModel.kt`**
- [ ] **Step 3: Update `Subjects.kt` and create `SubjectsTest.kt`**
- [ ] **Step 4: Run Android core tests + Gradle unit tests + debug APK assemble**
  - Run: `cd apps/android && ./gradlew --max-workers=2 :app:testDebugUnitTest :app:assembleDebug --console=plain`
- [ ] **Step 5: Commit Tasks 4 & 5**
  - `git add apps/android/core/src/book/subjects.rs apps/android/core/src/classroom_api.rs apps/android/app/src/main/java/io/lumus/android/Classroom.kt apps/android/app/src/main/java/io/lumus/android/LumusModel.kt apps/android/app/src/main/java/io/lumus/android/Subjects.kt apps/android/app/src/test/java/io/lumus/android/SubjectsTest.kt`
  - `git commit -m "Integrate merged subjects and Classroom detail on Android"`

---

### Task 6: Final Cross-Platform Verification & Desktop Xvfb Visual Check

- [ ] **Step 1: Re-run desktop full suite (`fmt --check`, `clippy -D warnings`, `test`, `build`)**
- [ ] **Step 2: Capture and inspect desktop Xvfb screenshots (`subjects-list.png`, `subjects-detail.png`) under `ICED_BACKEND=tiny-skia` (`unset WAYLAND_DISPLAY XDG_SESSION_TYPE`, `1000x600`) with a seeded Classroom class containing dated + undated work (one linked, one unlinked)**
- [ ] **Step 3: Delete temp dir, verify `git diff --check`, `git status --short -uno`, and `git log -n 8 --oneline`**
