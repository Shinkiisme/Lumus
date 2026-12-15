# CourseFlow Submission Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Sinh viên xem lại và nộp bài cá nhân hoặc bài nhóm từ CourseFlow, kể cả khi trợ lý AI chuẩn bị yêu cầu.

**Architecture:** Cửa sổ CourseFlow sở hữu phiên đăng nhập, bản duyệt và thao tác gửi. Tiến trình MCP chỉ chuyển yêu cầu và nhận kết quả giới hạn qua kênh cục bộ. Phần A chạy được độc lập. Phần B phụ thuộc vào màn duyệt và hợp đồng dữ liệu của phần A.

**Tech Stack:** Rust 2024, Iced 0.14, reqwest 0.12 blocking, serde, Moodle Web Services, MCP stdio, Linux và Windows x64.

**Spec:** [Thiết kế đã duyệt](../specs/2026-12-15-courseflow-submission-design.md)

## Global Constraints

- “Người dùng luôn quyết định trong cửa sổ CourseFlow trước khi ứng dụng gửi tệp, ghi bản nháp hay nộp bài.”
- “Nếu vừa là bài nhóm vừa ghi đè, cần cả hai xác nhận.” Cam kết của trường là bước riêng.
- “Không tự gửi lại khi mất kết nối.” “Không dùng bài thật để thử ghi dữ liệu.”
- “Không ghi nội dung bài hay thông tin đăng nhập vào nhật ký.” Đường dẫn tệp và URL có thông tin đăng nhập cũng thuộc phạm vi này.
- Giữ bài đã nộp đến hết hạn, hiện nhãn Đã nộp, bỏ đếm ngược và nhắc hạn. Giữ thay đổi về quyền riêng tư và README đang có trong cây làm việc.
- Đường dẫn mã dưới đây tính từ `apps/desktop/`. Chạy lệnh Cargo ở đó. Kiểm tra `git status -sb` trước mỗi chặng. Không tự commit, đổi nhánh, cài lên máy hay push.
- Mỗi bước kiểm thử dùng dữ liệu giả. Chạy đúng tên bộ kiểm thử, kiểm tra có ca được chạy. Mỗi chặng kết thúc bằng kiểm tra phần thay đổi và ghi kết quả vào danh sách này.

## Review Focus

| Tình huống dễ bỏ sót | Kết quả cần thấy | Bước |
|---|---|---|
| Hai trang Courses có cùng mã bài hoặc đổi tài khoản lúc đang duyệt | Không chuyển nhầm bài | A1, A3 |
| Tệp bị sửa, thay bằng liên kết hoặc đổi nội dung nhưng giữ tên | Huỷ duyệt, không gửi bản khác | A2 |
| Thành viên khác nộp trong lúc đang tải | Dừng trước bước ghi tiếp, đối chiếu lại | A3 |
| Máy chủ đã nhận nhưng phản hồi bị mất | Không gửi lặp, báo chưa xác minh | A3, A5 |
| Tắt quyền khi yêu cầu AI đang chờ hoặc UI đang ở chế độ mẫu | Không gửi, không tiết lộ dữ liệu | B1, B3 |

## Bản đồ tệp và giao diện

Tạo các mô-đun dưới đây. Đăng ký trong `src/main.rs` hoặc trong mô-đun cha. Giữ kiểm thử đơn vị trong tệp tương ứng, tách dữ liệu giả sang `src/submission/fixtures.rs` với `#[cfg(test)]`.

| Tệp | Trách nhiệm |
|---|---|
| `src/submission.rs` | Kiểu dữ liệu, điều kiện xác nhận, các bước gửi |
| `src/submission/moodle.rs` | Đọc cấu hình và hiện trạng, truyền tệp, lưu, nộp và đối chiếu |
| `src/submission/files.rs` | Xác minh và giữ bản nội dung đã chọn |
| `src/submission_ui.rs` | Màn soạn, duyệt và kết quả, cùng cách tách như `src/guide.rs` |
| `src/mcp.rs`, `src/mcp/bridge.rs` | Công cụ stdio và yêu cầu cục bộ hai chiều |
| `src/mcp_settings.rs` | Công tắc, quyền và hướng dẫn kết nối |

Các chữ ký dưới đây là hợp đồng dự kiến. Dùng `std::result::Result<T, E>` khi cần kiểu lỗi riêng vì `crate::Result<T>` hiện chỉ mang chuỗi tĩnh.

## A. Nộp bài trong CourseFlow

### A1. Đọc đúng cấu hình và quyền từng bài

**Tệp** · `src/main.rs`, `src/agenda.rs`, `src/submission.rs`, `src/submission/moodle.rs`, `src/submission/fixtures.rs`.

**Đầu vào** · `Item::key() -> (Site, u64)`, `login::saved`, `client()`, `account(&Value)`. **Đầu ra** · `inspect(site: Site, id: u64) -> Result<Snapshot, Blocked>`.

- [ ] Viết `submission::moodle::tests` với phản hồi giả cho cá nhân, nhóm cần mọi người xác nhận, hai trang trùng mã, thiếu quyền, hết phiên, khoá bài và thiếu dữ liệu nhóm. Chạy `cargo test --locked submission::moodle` và xác nhận ca mới chưa qua.
- [ ] Định nghĩa `Identity` gồm site, tài khoản, mã bài, lần nộp, nhóm. `Snapshot` chứa định danh, hạn cá nhân nếu có, quyền sửa và nộp, loại nội dung, giới hạn, yêu cầu nháp, cam kết, trạng thái cá nhân và nhóm, dấu phiên bản cùng danh mục nội dung hiện có.
- [ ] Dùng thông tin dịch vụ, danh sách bài và trạng thái chi tiết. Đối chiếu lược đồ Moodle theo phiên bản trang. Giữ riêng dữ liệu nhóm, không suy ra từ `agenda::status` vốn chỉ đọc bài cá nhân. Phân biệt hạn hiển thị với thời điểm khoá nhận bài.
- [ ] Trả `Blocked` kèm lý do và nút mở bài gốc khi cần quyền chưa có, nhóm chưa rõ hoặc kiểu nộp chưa hỗ trợ. Không giả định CTĐA có quyền tương tự FIT và HCMUS. Chạy lại bộ kiểm thử, xác nhận không tạo yêu cầu ghi.

### A2. Chuẩn bị nội dung và ràng buộc xác nhận

**Tệp** · `src/submission.rs`, `src/submission/files.rs`, `Cargo.toml`, `Cargo.lock`. **Giao diện** · `review(snapshot: Snapshot, draft: Draft) -> Result<Review, Blocked>`, `Review::approve(self, consent: Consent) -> Result<Approved, Blocked>`.

- [ ] Viết bảng kiểm thử `submission::tests` và `submission::files::tests`. Bao gồm thiếu một trong hai xác nhận, sửa bài sau khi duyệt, cam kết chưa chọn, tệp trùng tên, đổi tệp, đường dẫn liên kết, vượt số tệp, dung lượng, số từ và bài chỉ nhận văn bản. Chạy `cargo test --locked submission::` trước khi viết xử lý.
- [ ] Mô hình hoá `Draft` với tệp giữ, thêm, bỏ và văn bản giữ hoặc thay. Mặc định giữ mọi nội dung cũ. URL là văn bản, không tự truy cập. Không làm mất định dạng, tệp nhúng hoặc tệp không đọc được. Nếu không bảo toàn được thì chặn ghi.
- [ ] Sau khi người dùng chọn tệp, kiểm tra tệp thường, tên, đuôi, dung lượng từng tệp và tổng. Dùng bản chụp riêng giới hạn dung lượng và mã băm để ràng buộc nội dung duyệt với nội dung gửi. Không đọc đường dẫn do AI tự chỉ định. Dọn riêng bản tạm do thao tác này tạo khi huỷ hoặc kết thúc.
- [ ] Tạo `Approved` một lần, trường riêng tư, không Clone hay Deserialize. Ràng buộc với phiên bản bài, hành động, nguồn yêu cầu và nội dung. Bất kỳ sửa đổi nào đều quay về soạn. Kiểm thử đủ tổ hợp theo điều kiện sau rồi chạy lại bộ A2.

```rust
let allowed = consent.confirmed
    && (!review.is_group || consent.group)
    && (!review.overwrites || consent.overwrite)
    && (!review.requires_statement || consent.statement);
```

### A3. Gửi một lần và đối chiếu

**Tệp** · `src/submission.rs`, `src/submission/moodle.rs`, `src/submission/fixtures.rs`, `Cargo.toml`, `Cargo.lock`. **Giao diện** · `send(api: &mut impl Courses, approved: Approved) -> Outcome`. Chỉ mô-đun gửi nhận quyền ghi.

- [ ] Viết `submission::send_tests` dùng dịch vụ giả ghi thứ tự lời gọi. Chạy `cargo test --locked submission::send_tests`. Kiểm tra các nhánh theo bảng dưới.
- [ ] Tách `Courses` thành thao tác đọc lại, chuẩn bị vùng tạm, lưu, nộp và xác minh. Dùng HTTPS đúng trang, không theo chuyển hướng, không in phản hồi thô. Bật multipart của reqwest khi cần. Nếu đổi phụ thuộc, cập nhật lockfile có giới hạn và kiểm tra diff trước khi chạy lại với `--locked`.
- [ ] So sánh định danh và phiên bản trước tải và trước lưu. Chuẩn bị trọn bộ tệp đã duyệt, kể cả tệp giữ lại. Đối chiếu vùng tạm trước khi gửi mã vùng cho `mod_assign_save_submission`. Kiểm tra cả cảnh báo trong phản hồi HTTP thành công.
- [ ] Chỉ gọi `mod_assign_submit_for_grading` nếu cấu hình yêu cầu và người dùng chọn nộp chính thức. Đọc lại `mod_assign_get_submission_status` sau mỗi thay đổi có thể đã ghi. Kiểm tra đúng lần nộp, nội dung, trạng thái nhóm và phần xác nhận còn thiếu. Không tự xác nhận thay thành viên khác.
- [ ] Chạy lại bộ A3. Mô phỏng ngắt mạng tại từng bước, kể cả sau khi máy chủ đã ghi. Kiểm tra số lần ghi, trạng thái cuối và việc không lộ dữ liệu trong lỗi.

| Trường hợp | Hành vi cần kiểm chứng |
|---|---|
| Huỷ, quyền thay đổi, bài bị khoá | Không ghi thêm |
| Chỉ lưu nháp | Lưu một lần, xác minh nháp, không gọi nộp |
| Lưu đồng nghĩa nộp | Không có nút lưu nháp, lưu một lần rồi đối chiếu |
| Nộp từ nháp chưa sửa | Bỏ qua lưu lại khi không cần, gọi nộp một lần |
| Nhóm thay đổi sau tải | Không ghi đè, báo tệp tạm đã tải và yêu cầu xem lại |
| Mất phản hồi hoặc thiếu bằng chứng | Chỉ đọc lại, hiện Chưa xác minh nếu chưa rõ |
| Nhóm còn thiếu xác nhận | Hiện Chờ thành viên, không báo hoàn tất |

### A4. Soạn và duyệt theo Impeccable

**Tệp** · `src/ui.rs` tại `dialog`, `App::update`, bàn phím và sự kiện cửa sổ, `src/submission_ui.rs`, `src/preview.rs`, `src/platform/linux.rs`, `src/platform/windows.rs`. **Giao diện** · `begin_submission(&mut self, key: (Site, u64), origin: Origin) -> Task<Msg>` dùng chung với B3.

- [ ] Viết `submission_ui::tests` kiểm tra mở sai bài, Esc, Enter, quay lại, thay tệp, bấm đúp, mất quyền và kết quả bất đồng bộ về muộn. Chạy `cargo test --locked submission_ui`.
- [ ] Thêm **Nộp bài** cạnh **Mở trên Courses**. Đọc cấu hình bằng tác vụ nền. Dùng mã yêu cầu để bỏ qua kết quả cũ nếu người dùng chuyển bài. Trong bản mẫu dùng dịch vụ giả, có nhãn mô phỏng.
- [ ] Dùng hộp thoại chọn nhiều tệp của hệ điều hành và xử lý kéo thả chỉ trong màn soạn. Hiện giới hạn, tệp và lỗi ngay tại mục liên quan. Hỗ trợ nhập nhiều dòng. Tránh để phím tắt toàn app chiếm phím khi đang nhập.
- [ ] Dựng màn duyệt theo thứ tự môn và bài, hạn, nguồn, nội dung thay đổi, cảnh báo nhóm, ghi đè và cam kết. Tách từng ô xác nhận. Dùng nhãn văn bản bên cạnh màu. Nút cuối ghi đúng hành động. Enter không tự gửi, quay lại giữ bản soạn và đặt lại xác nhận.
- [ ] Chạy lại kiểm thử. Kiểm tra màn sáng và tối ở 640×460 và 1000×600 với đường dẫn dài, tên tiếng Việt, văn bản dài, danh sách nhiều tệp. Kiểm tra cuộn, focus và thao tác chỉ bằng bàn phím.

### A5. Kết quả và đồng bộ Deadline

**Tệp** · `src/submission_ui.rs`, `src/ui.rs`, `src/agenda.rs`, `src/reminders.rs`. **Đầu vào** · `Outcome` của A3. **Đầu ra** · trạng thái đã đối chiếu và thông báo kết quả trong app.

- [ ] Viết kiểm thử hồi quy cho nháp đã lưu nhưng nộp lỗi, nhóm đang chờ, mất phản hồi, trạng thái cũ về muộn và bài đã nộp còn hạn. Chạy `cargo test --locked submission`.
- [ ] Khoá gửi lặp khi đang xử lý. Hiện bước thực tế đã hoàn thành, nút kiểm tra lại chỉ đọc và lối mở Courses. Không mô tả đóng cửa sổ như huỷ được thao tác đã gửi.
- [ ] Cập nhật đúng bài và dữ liệu lưu tạm sau khi xác minh. Giữ nhãn Đã nộp đến khi hết hạn trong danh sách, lọc theo ngày, tìm kiếm và nhóm theo môn. Không nhắc lại bài đã nộp. Chạy `cargo test --locked` và đối chiếu với mức nền 94 đạt, 2 bỏ qua cùng các ca mới.

## B. Tích hợp MCP

### B1. Cấp quyền chủ động

**Tệp** · `src/mcp_settings.rs`, `src/ui.rs`, `src/main.rs`. **Giao diện** · `Permissions::allows(&self, tool: Tool) -> bool` với ba quyền tách biệt.

- [ ] Viết `mcp_settings::tests` cho cấu hình thiếu, lỗi, tắt tổng, bật riêng, thu hồi giữa phiên và xem trước. Chạy `cargo test --locked mcp_settings`.
- [ ] Thêm **Cài đặt → Kết nối AI (MCP)**. Lưu cục bộ công tắc tổng và từng quyền với mặc định tắt. Giải thích nội dung trợ lý có thể thấy và khả năng nhà cung cấp xử lý dữ liệu. Chế độ mẫu không ghi cài đặt hoặc chia sẻ dữ liệu thật.
- [ ] Đọc lại quyền tại thời điểm xử lý. Thu hồi quyền làm mất hiệu lực yêu cầu chờ và ngăn bước ghi tiếp theo. Chạy lại kiểm thử, kiểm tra không ảnh hưởng các thiết lập thông báo.

### B2. Công cụ chỉ đọc qua stdio

**Tệp** · `src/main.rs`, `src/mcp.rs`, `src/mcp/bridge.rs`, `src/platform/linux.rs`, `src/platform/windows.rs`, `src/platform/pipe.rs`. **Giao diện** · `dispatch(request: Request, permissions: &Permissions) -> Reply`. Xử lý trong app đang mở.

- [ ] Viết `mcp::tests` cho bắt tay, liệt kê quyền, yêu cầu không hợp lệ, không có cửa sổ đang chạy, tài khoản khác, kênh sai người dùng và dữ liệu quá lớn. Chạy `cargo test --locked mcp::`.
- [ ] Thêm `--mcp` và hướng dẫn CLI. Tách stdout giao thức khỏi nhật ký. Kiểm tra bản Windows chạy được với stdin và stdout do ứng dụng khách cấp. Xử lý initialize, thông báo khởi tạo, tools/list và tools/call theo phiên bản giao thức đã kiểm chứng.
- [ ] Dùng kênh riêng hai chiều, không ghép dữ liệu vào URL đăng nhập hoặc thông báo. Linux dùng socket trong thư mục runtime của người dùng. Windows dùng named pipe theo SID và kiểm tra danh tính hai đầu. Xác minh API hệ điều hành trước khi triển khai. Không truyền đường dẫn nội bộ hoặc khoá qua tham số dòng lệnh.
- [ ] `list_assignments` trả định danh, môn, tên, hạn và trạng thái. `get_assignment` nhận định danh và chỉ trả yêu cầu của bài được phép. Ánh xạ định danh theo đúng tài khoản và trang đang bật. Lọc URL nhạy cảm và nội dung ngoài quyền. Chạy lại kiểm thử cả trường hợp chỉ cho xem danh sách.

### B3. Chuyển yêu cầu vào cửa sổ duyệt

**Tệp** · `src/mcp.rs`, `src/mcp/bridge.rs`, `src/ui.rs`, `src/submission_ui.rs`. **Giao diện** · `prepare_submission` nhận mã bài, văn bản và tên tệp gợi ý. Không có tham số phê duyệt.

- [ ] Kiểm thử một yêu cầu hợp lệ, yêu cầu lặp, quá hạn, sai quyền, tên tệp chứa đường dẫn, huỷ và thu hồi khi đang duyệt. Xác nhận không có lời gọi ghi chỉ từ MCP.
- [ ] Đề xuất giới hạn ban đầu 256 KiB mỗi yêu cầu, một yêu cầu đang duyệt, thời hạn 5 phút. Dùng mã ngẫu nhiên dùng một lần gắn với phiên kênh và tài khoản. Từ chối trường lạ, mã hết hạn và yêu cầu phát lại. Không cho nội dung AI thay đổi quyền.
- [ ] Mở A4 với nguồn **Trợ lý AI**. Người dùng chọn tệp trên máy, xem đầy đủ văn bản và xác nhận trong app. Không đọc tệp theo tên gợi ý. Nếu màn soạn khác đang mở, trả trạng thái bận, không ghi đè bản soạn.
- [ ] Trả mã yêu cầu và trạng thái chờ duyệt, không báo đã nộp. Cho đọc lại kết quả giới hạn qua cùng công cụ với mã đã cấp trong phiên, thao tác đọc trạng thái không tạo lần gửi mới. Khi kết thúc chỉ trả trạng thái, không trả nội dung hay đường dẫn. Chạy `cargo test --locked mcp` và kiểm tra từ một tiến trình stdio giả.

### B4. Kiểm tra bản phát hành và tài liệu

**Tệp** · `README.md`, `../../README.md`, `src/guide.rs`, `windows/smoke.ps1` và kiểm thử mô phỏng của A, B.

- [ ] Cập nhật hướng dẫn nộp tệp, văn bản, bài nhóm, cách đối chiếu trạng thái chưa rõ, quyền riêng tư, cấu hình MCP trên hai hệ điều hành và cách tắt quyền. Bỏ câu hướng dẫn cũ chỉ nộp trên Courses. Không đưa thông tin đăng nhập vào ví dụ.
- [ ] Chạy lần lượt các lệnh sau từ `apps/desktop`. Yêu cầu mã thoát 0, không có cảnh báo mới, không bật kiểm thử dùng tài khoản thật.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --target x86_64-pc-windows-gnu -- -D warnings
cargo build --release --locked
git diff --check
```

- [ ] Kiểm tra riêng trên Linux và Windows bằng dữ liệu giả. Mở bản cài, chọn tệp, từ chối ghi đè, thử bài nhóm, thử MCP tắt và bật, xác nhận trong app và đọc lại kết quả. Kiểm tra đăng nhập, liên kết thông báo và tiến trình nhắc việc vẫn hoạt động độc lập.
- [ ] Ghi rõ nền tảng đã chạy thực tế, phần chỉ kiểm tra chéo, tình huống chưa xác minh và giới hạn khi Moodle không đủ dữ liệu. Không coi kiểm thử giả là bằng chứng nộp được trên một lớp thật.

## Nhật ký triển khai từ 2168206

- [x] A1–A3. Đọc trạng thái Moodle, kiểm tra nội dung, cam kết và quyền. Thử bằng phản hồi giả. Ca đổi cam kết giữa lưu và nộp đã tái hiện lỗi trước khi sửa và đạt sau sửa.
- [x] A4–A5. Xem trước trên Linux với dữ liệu mẫu, hai giao diện và hai kích thước. Đã kiểm tra Enter, xác nhận, kết quả mô phỏng và hồi quy giữ bài đã nộp tới hạn.
- [x] B1–B3. Đã kiểm tra stdio và IPC trên Linux bằng cấu hình riêng với các trang tắt. Không có công cụ khi chưa bật quyền, có ba công cụ khi bật đủ. Từ chối tham số tự xác nhận. Thử chuyển đề xuất và huỷ bằng kiểm thử đơn vị.
- [ ] B4. Đã cập nhật tài liệu, kiểm tra định dạng, Clippy Linux và đích Windows GNU, biên dịch Linux release. 117 kiểm thử đạt, 2 bỏ qua. Chưa chạy bản cài Windows, chưa kiểm tra truyền tệp qua máy chủ Moodle thử nghiệm. Không dùng bài thật.

Quyết định triển khai

- Giữ hàm đọc tệp và dữ liệu kiểm thử nhỏ trong các mô-đun tương ứng. Dùng bản chụp trong bộ nhớ để tránh ghi thêm bản sao lên đĩa, giới hạn 128 MiB cho tổng dung lượng tệp.
- MCP truy vấn lại theo đúng phiên. Giới hạn tra cứu trạng thái chi tiết ở 16 bài cá nhân mỗi trang trong khoảng 7 giây để tránh quá thời gian chờ. Các bài chưa kiểm tra giữ trạng thái tương ứng.
- Nút kiểm tra lại chỉ đọc trạng thái hiện tại trên Courses. Khi chưa xác minh được lần ghi đè, người dùng cần đối chiếu nội dung thật.
- Không tự cài đặt, commit hoặc push trong bước triển khai.
