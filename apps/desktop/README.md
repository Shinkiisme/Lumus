# Lumus Desktop

Lumus dùng Rust stable và Iced. Bộ cài Windows, gói Linux và DMG cho macOS có sẵn trên [GitHub Releases](https://github.com/Shinkiisme/Lumus/releases/latest). Trên Linux, ứng dụng chỉ cần GIO và trình duyệt mặc định (TLS dùng rustls, không cần OpenSSL). Mã đăng nhập lưu qua Secret Service trên D-Bus (crate `oo7`, trong Flatpak đi qua cổng secret portal) với thuộc tính `application=io.lumus.Login` và `site=<địa chỉ Courses>`. Không có Secret Service thì lưu trong `~/.config/lumus/logins.json` (quyền 0600, thư mục 0700, ghi nguyên tử). Thông báo gửi thẳng tới `org.freedesktop.Notifications`. Bản phát hành dựng trên Ubuntu 22.04 (glibc 2.35).

## Cài đặt

Windows 10/11 x64, macOS 12 trở lên trên chip Apple hoặc Linux x86_64. Gói tar.gz cần glibc 2.35 trở lên, chẳng hạn Ubuntu 22.04 hoặc Debian 12.

Chọn [bản tải cho máy của bạn](../../README.md#tải-về). Đối chiếu SHA-256 với `SHA256SUMS` của cùng bản phát hành trước khi xử lý cảnh báo. Nếu tệp sai mã hoặc bị báo có mã độc, đừng chạy.

**Windows:** chạy bộ cài. Bản dựng từ mã nguồn hiện tại đã kèm Tesseract, Poppler và mô hình nhận dạng tiếng Việt. Bạn chỉ cần tệp `Lumus-Setup.exe` để đọc PDF và dùng OCR ngoại tuyến sau khi tải tài liệu. Nếu trình duyệt hoặc Windows chặn tệp, xem [từng trường hợp và nút cần bấm](https://lumus-app.vercel.app/#guide-os-windows).

**macOS:** có thể cài bằng lệnh. Mở Terminal (bấm ⌘ Space, gõ Terminal) và chạy

```sh
curl -fsSL https://raw.githubusercontent.com/Shinkiisme/Lumus/main/install-macos.sh | sh
```

Script tải bản mới nhất, chép Lumus vào `/Applications` (hoặc `~/Applications` nếu không có quyền ghi) rồi mở ứng dụng. Chạy lại để cập nhật. Cũng có thể tải `Lumus-macOS.dmg` rồi kéo Lumus vào Applications, nhưng ứng dụng chỉ ký ad-hoc, chưa qua Apple, nên khi mở bản tải bằng trình duyệt lần đầu, macOS sẽ chặn. Lúc đó vào **Cài đặt hệ thống → Quyền riêng tư & Bảo mật** và chọn **Vẫn mở**. Lần đầu mở, macOS hỏi quyền gửi thông báo. Sau mỗi lần cập nhật, Keychain có thể hỏi lại quyền đọc mã đăng nhập. Kiểm tra ứng dụng yêu cầu quyền trước khi đồng ý. PDF có lớp chữ được đọc bằng PDFKit, bản scan được đọc bằng nhận dạng chữ có sẵn của macOS, nên không cần cài thêm gì. Nếu macOS của bạn chưa nhận dạng được chữ tiếng Việt, bạn vẫn có thể tự nhập hạn.

**Linux:**

```sh
curl -fsSL https://raw.githubusercontent.com/Shinkiisme/Lumus/main/install.sh | sh
```

Hoặc dùng Flatpak, trên Linux x86_64 có hỗ trợ Flatpak, kèm sẵn WebKitGTK, Poppler và Tesseract (tiếng Việt, tiếng Anh): chạy `flatpak install --user https://shinkiisme.github.io/Lumus/Lumus.flatpakref`. Nếu đã cài tệp rời, xem [cách chuyển sang kho Lumus](flatpak/README.md).

Có thể chạy lệnh tải từ thư mục bất kỳ. Script tải bản mới nhất, chép ứng dụng vào `~/.local/bin`, tạo biểu tượng trong menu và bật nhắc deadline. Chạy lại để cập nhật. Đăng nhập dùng Secret Service qua D-Bus (không có thì lưu trong tệp riêng của bạn), thông báo gửi thẳng qua D-Bus, nhắc hạn dùng systemd timer hoặc mục tự khởi động nếu máy không có systemd. Cửa sổ Portal cần WebKitGTK 4.1, còn đọc PDF và bản scan trong tin trường cần Poppler và Tesseract. Thiếu WebKitGTK thì chỉ cửa sổ Portal bị tắt, script in một lệnh cài cho Arch, Fedora, Ubuntu và Debian. Thiếu Poppler hoặc Tesseract thì app vẫn chạy. Nếu đã tải `Lumus-Linux-x86_64.tar.gz` bằng trình duyệt, giải nén rồi chạy `install.sh` trong thư mục vừa giải nén.

## Cập nhật Lumus

Từ phiên bản 0.6.1, ứng dụng dùng tên Lumus cho tệp chạy, thư mục dữ liệu và tác vụ nhắc nền. Đóng bản cũ trước khi cập nhật. Lần chạy đầu tự chuyển dữ liệu nếu chưa có thư mục mới. Nếu đã cấu hình MCP, hãy chép lại đường dẫn từ Cài đặt. Kiểm tra quyền thông báo của Lumus sau khi nâng cấp.

Chấm xanh trên biểu tượng **Cài đặt** báo có bản mới. Mở **Cài đặt → Cập nhật** để xem phiên bản. Bạn cũng có thể bấm **Kiểm tra ngay** và xem kết quả ở cùng vị trí, kể cả khi đã tắt **Tự kiểm tra bản mới**.

| Thiết bị | Khi có bản mới |
| --- | --- |
| Windows x64, Linux x86_64 (tar.gz), macOS (chip Apple) | Bấm **Cập nhật**. Lumus tải bản mới, kiểm tra SHA-256, cài đè và mở lại. Trên Mac, đặt `Lumus.app` trong `/Applications` hoặc `~/Applications` và bảo đảm bạn có quyền ghi. |
| Linux (Flatpak) | Bấm **Cập nhật** để cài từ [kho Lumus](flatpak/README.md), sau đó đóng và mở lại ứng dụng. |

Nếu chỉ thấy **Mở trang tải**, đóng Lumus và cài đè để giữ dữ liệu. Trên Windows, chạy lại bộ cài. Trên Mac và Linux, có thể chạy lại lệnh cài. Trên Flatpak, dùng trình quản lý ứng dụng hoặc `flatpak update io.github.Shinkiisme.Lumus`.

**Khi cập nhật thủ công**, đóng Lumus rồi cài đè để giữ dữ liệu. Không bấm **Gỡ Lumus** trước khi cập nhật. Khi mở, ứng dụng kiểm tra tác vụ nhắc hạn và dọn các tệp CourseFlow trùng đường dẫn và nội dung với hồ sơ Lumus. Các tệp riêng và tệp khác nội dung vẫn được giữ. Nếu ứng dụng báo chưa dọn xong, hãy kiểm tra quyền truy cập và mở lại.

## Gỡ cài đặt

Vào **Cài đặt → Gỡ Lumus…** rồi xác nhận. Lumus xoá ứng dụng, tác vụ nền, thông tin đăng nhập, thiết lập, tài liệu và dữ liệu cục bộ của Lumus và CourseFlow cho người dùng hiện tại. Trên bản Flatpak, gỡ bằng trình quản lý ứng dụng hoặc `flatpak uninstall --delete-data io.github.Shinkiisme.Lumus`. Gỡ qua **Cài đặt → Ứng dụng** trên Windows cũng xoá dữ liệu. Trên macOS, nút gỡ trong ứng dụng xoá vĩnh viễn Lumus.app. Bài đã nộp trên Courses, lịch trên Google và tệp bạn tự lưu ngoài thư mục ứng dụng vẫn còn. Chế độ xem trước không xoá gì.

## Dựng từ mã nguồn

### Bộ đọc lệnh ngoại tuyến

Gói Linux x86_64 nặng khoảng 77 MB khi nén và 134 MB sau giải nén. Trình cài Linux lưu thư viện riêng tại `~/.local/lib/lumus/libonnxruntime.so`. Xem [kết quả đo hiệu năng và độ đúng](../../docs/command-reader.md).

Hai mô hình INT8 và từ vựng dùng chung nằm trong `src/command/e5/data`. Cargo kiểm tra SHA-256 khi dựng. Với bản tự biên dịch, dùng Python 3 để lấy thư viện CPU theo `onnx-runtime.lock.json` trên máy dựng. Chạy trong `apps/desktop` trước khi kiểm thử hoặc đóng gói. Trên Windows dùng `python` và đặt biến môi trường bằng PowerShell.

```sh
python3 ../../scripts/command/runtime.py --host --out target/release
export LUMUS_TEST_ORT_DIR="$PWD/target/release"
# Dành cho cargo run ở chế độ debug
python3 ../../scripts/command/runtime.py --host --out target/debug
```

Có thể thêm `--archive /path/to/archive` để dùng gói đã tải sẵn. Nếu dùng `CARGO_TARGET_DIR`, thay đường dẫn đầu ra tương ứng. Trình cài Linux và quy trình đóng gói tự chuẩn bị thư viện. Khi chạy, Lumus chỉ nạp bộ đọc lúc cần và xử lý ngay trên máy. Gõ một câu quá dài hoặc có bước chưa được hỗ trợ có thể cần tách thành nhiều câu. Không có bộ đọc nhỏ dự phòng.

### Linux

Cần thêm Rust stable, GIO và WebKitGTK 4.1 (gói phát triển) để dựng cả cửa sổ Portal.

```sh
git clone https://github.com/Shinkiisme/Lumus
cd Lumus
./install.sh
```

Bản này được tối ưu riêng cho CPU của máy đang cài, nên đừng chép sang máy khác. Cập nhật bằng `git pull` rồi chạy lại `./install.sh`.

Trong `apps/desktop`, chạy `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` và `cargo test --locked`.

## Phát triển trên nhánh `main`

Linux, Windows và macOS dùng chung giao diện, xử lý dữ liệu và lịch sử phiên bản. Rust chọn `src/platform/linux.rs`, `src/platform/windows.rs` hoặc `src/platform/macos.rs` khi biên dịch. Mã giao tiếp qua named pipe trên Windows nằm trong `src/platform/pipe.rs`.

Mỗi lần đẩy lên `main`, GitHub Actions chạy kiểm thử, Clippy và biên dịch bản phát hành cho cả ba hệ điều hành. [Linux](https://github.com/Shinkiisme/Lumus/actions/workflows/linux.yml) đóng gói tệp chạy, script cài và tác vụ nhắc hạn vào **Lumus-Linux-x86_64**. [Windows](https://github.com/Shinkiisme/Lumus/actions/workflows/windows.yml) tạo và kiểm tra bộ cài **Lumus-Setup**. [macOS](https://github.com/Shinkiisme/Lumus/actions/workflows/macos.yml) dựng **Lumus-macOS.dmg** trên máy chip Apple.

### Đóng gói macOS (arm64)

Trên máy Mac chip Apple, trong `apps/desktop`, chạy `cargo build --release --locked` rồi `./macos/bundle.sh`. Script dựng `target/macos/Lumus.app` từ `macos/Info.plist`, đặt ứng dụng phụ `Lumus Login.app` (khai báo `lumus://` và `moodlemobile://` trong `macos/Login.plist`) vào `Contents/Helpers`, ký ad-hoc từ trong ra ngoài rồi tạo `target/Lumus-macOS.dmg`. Biểu tượng `assets/logo.icns` dựng từ `logo.svg`. Người dùng cài bằng `install-macos.sh` ở thư mục gốc. Script tải DMG của bản mới nhất và chép vào Applications. Tệp tải bằng `curl` không bị gắn cờ quarantine, nên Gatekeeper không chặn.

Trên macOS, mã đăng nhập nằm trong Keychain (dịch vụ `io.lumus.Login`, tài khoản là địa chỉ trang Courses). Cài đặt và dữ liệu nằm chung trong `~/Library/Application Support/Lumus`. Lần đầu mở cửa sổ, ứng dụng cài `~/Library/LaunchAgents/io.lumus.reminders.plist` để chạy `--remind` mỗi 5 phút, rồi xin quyền gửi thông báo qua UserNotifications. Bấm vào thông báo sẽ mở đúng mục đó. Khi đăng nhập, `Lumus Login.app` nhận liên kết trả về từ trình duyệt và chuyển qua socket `login.sock` cho tiến trình đang chờ. Mã phiên vẫn được kiểm tra như trên Linux. PDF được đọc trong tiến trình con bằng PDFKit (`--pdftotext`), còn bản scan dùng Vision (`--ocr`) với tiếng Việt, nên không cần Poppler hay Tesseract. Kênh MCP dùng socket trong thư mục tạm riêng của tài khoản, chỉ nhận kết nối từ đúng tệp chạy Lumus của cùng người dùng. **Gỡ Lumus…** xoá đăng nhập trong Keychain, dữ liệu, LaunchAgent, bộ nhớ đệm WebKit rồi chuyển Lumus.app vào Thùng rác.

### Đóng gói Windows x64

Cần cài bộ công cụ C++ x64 của Visual Studio trên máy dựng. Bước `runtime.py --host` ở trên lấy bốn DLL mà ONNX Runtime cần từ thư mục `VC/Redist/MSVC`. Bộ cài đặt chúng bên cạnh Lumus.

Trong `apps/desktop`, dùng Python 3.14, Rust stable và Inno Setup 6 để chạy lần lượt `cargo build --release --locked`, `python windows/pdf-tools.py` và `ISCC.exe windows/lumus.iss`. Chỉ máy đóng gói cần Python. Script tải gói MSYS2 UCRT64 và mã nguồn tương ứng, kiểm tra SHA-256 theo `windows/pdf-tools.lock.json` rồi tạo danh sách tệp cho Inno Setup. Khi nâng phiên bản, rà lại các DLL phụ thuộc, giấy phép và mã băm trong tệp khóa.

Phát hành `target/Lumus-Setup.exe` cùng `target/Lumus-Windows-PDF-Sources.zip`. Người dùng chỉ cần bộ cài. Tệp ZIP chứa các gói nguồn và hướng dẫn build của các thành phần được liệt kê với `srcsha` trong tệp khóa. Danh mục nguồn và giấy phép nằm trong `pdf-tools/licenses` sau khi cài. Quy trình Windows kiểm tra cả đọc chữ và OCR với một PDF mẫu, sau đó kiểm tra gỡ cài đặt.

### Phát hành

Để phát hành, chạy `./release.sh` ở thư mục gốc. Script nâng phiên bản trong `Cargo.toml`, `Cargo.lock` và `windows/lumus.iss`, kiểm tra, rồi tạo và đẩy tag `vX.Y.Z`. Workflow [Release](https://github.com/Shinkiisme/Lumus/actions/workflows/release.yml) chỉ đăng lên GitHub Releases khi cả ba hệ điều hành build và kiểm thử đạt.

## Giao diện

Trong thư mục `apps/desktop`, chạy `cargo run --locked --bin lumus` để mở ứng dụng. Trên Linux, sau khi sửa mã, chạy `./install.sh` ở thư mục gốc để cập nhật bản đang dùng. Dùng `cargo run --locked --bin lumus -- --preview` để xem dữ liệu mẫu ngoại tuyến không cần tài khoản.

Ảnh minh hoạ dùng dữ liệu mẫu tuần 28/12/2026 trong [shots.rs](src/shots.rs). Bản debug xuất PPM rồi thoát. Dùng thư mục riêng cho mỗi lần chụp. Ví dụ trên Linux với Xvfb và ImageMagick, sau khi biên dịch:

```sh
out=$(mktemp -d)
HOME="$out" XDG_CONFIG_HOME="$out/config" XDG_DATA_HOME="$out/data" \
  WINIT_X11_SCALE_FACTOR=3 LUMUS_SHOTS="$out" LUMUS_SHOT_SIZE=1120x740 \
  LUMUS_SHOT_SCENES=today,calendar,materials,suggestion \
  xvfb-run -a -s "-screen 0 4000x2500x24" target/debug/lumus --preview
magick "$out/today.ppm" -strip "$out/today.png"
```

Bỏ `LUMUS_SHOT_SCENES` để chụp mọi cảnh. Với `subject-classroom`, dùng cửa sổ 1120 × 1320 và màn hình ảo cao ít nhất 3960 px ở 3×.

| Cửa sổ | Ảnh cần kiểm tra |
| --- | --- |
| 1120 × 740 | `guide.ppm` hiện mục lục và bài đọc cạnh nhau. Kiểm tra mọi chủ đề. Dùng `home.ppm` cho `home-light.png`. Kiểm tra cả `chat.ppm`, `settings-dark.ppm`, `done.ppm`, `settings.ppm` và `inbox.ppm` trước khi xuất ảnh. |
| 640 × 460 | Dùng `guide.ppm` cho `guide-compact.png`. Kiểm tra thanh cuộn và tiêu đề trong `guide-article.ppm` và `guide-article-dark.ppm`. Kiểm tra hàng cuối của `guide-keys.ppm`. |

[Mục lục](../../docs/guide.png), [cửa sổ hẹp](../../docs/guide-compact.png) và [bài hướng dẫn](../../docs/guide-article.png) giữ cả vùng cuộn.

Lần đầu mở, chọn khoa và chương trình học nếu được hỏi. Bấm **Đăng nhập Courses** hoặc **Để sau**. Bạn có thể chọn **Xem thử trước** để dùng dữ liệu mẫu trong cửa sổ riêng. Khi thấy deadline đầu tiên, bấm **Bật nhắc** nếu bạn muốn nhận thông báo trước một ngày.

[Xem màn hình đầu](../../docs/welcome.png) và [cách chọn lại khoa](../../docs/faculty.png).

Mở **Cài đặt → Hướng dẫn sử dụng** để xem từng chủ đề hoặc chạy lại hướng dẫn. Dùng **Tab** và **Shift+Tab** để chuyển giữa các mục. Bấm **Enter** hoặc **Space** để chọn nút có viền. Kéo vạch thời gian xuống để làm mới. Giữ Đóm rồi thả để đổi nền sáng hoặc tối. Khi bạn gõ, Đóm đậu trên ô đang gõ. Khi môn học đang tải, Đóm bay quanh nút **Làm mới**. Bạn có thể tắt Đóm trong **Cài đặt → Chung**.

Từ 900 px chiều rộng, **Hướng dẫn sử dụng** và **Quyền riêng tư và dữ liệu** chia thành mục lục và bài đọc. Cuộn riêng từng phần. Khi đổi chủ đề, bài mới bắt đầu từ đầu trang. Dưới 900 px, mở từng bài rồi bấm **Esc** hoặc nút quay lại để về mục lục. Thanh tiêu đề luôn nằm trên vùng cuộn.

Dùng con lăn hoặc bàn di chuột để cuộn bài dài.

| Bài dài ở chế độ tối | Phím tắt vừa khung |
| --- | --- |
| ![Bài hướng dẫn có thanh cuộn](../../docs/guide-article-dark.png) | ![Bảng phím tắt trong cửa sổ 640 × 460](../../docs/guide-keys.png) |

## Học tập

Trong **Cài đặt** (biểu tượng bánh răng), chọn **Khoa** → **Ngành** (không bắt buộc) → **Chương trình**. Nếu bỏ qua ngành, bạn thấy tất cả chương trình của khoa. Ứng dụng tự lưu lựa chọn. Dòng **Chương trình đào tạo** mở PDF đã lưu trên máy. Lumus tự tải tệp khớp với ngành và chương trình đã chọn sau khi nhận được khoá nhập học từ mã số sinh viên trên Courses. Đổi khoa sẽ xóa lựa chọn ngành và chương trình. Đổi ngành chỉ xóa chương trình nếu ngành mới không có chương trình đó.

Mọi khoa đều dùng [HCMUS](https://courses.hcmus.edu.vn). Khoa Công nghệ Thông tin dùng thêm [FIT](https://courses.fit.hcmus.edu.vn) cho Chính quy đại trà và Cử nhân tài năng, hoặc [CTĐA](https://courses.ctda.hcmus.edu.vn) cho Tăng cường tiếng Anh và Tiên tiến.

Chọn **Kết nối** cho từng trang. Đăng nhập trên trình duyệt và cho phép mở lại Lumus. Bạn có thể kết nối thêm trang trong **Cài đặt → Đồng bộ → Courses HCMUS**. Mở ứng dụng hoặc làm mới chỉ dùng các phiên đã lưu. Khi một phiên hết hạn, chọn **Đăng nhập lại** cho trang đó.

- **Hôm nay** cho biết buổi sắp tới hoặc đang học, phòng, giờ, ca thi gần nhất, việc còn phải nộp và lịch ngày mai. Hết tiết thì xem buổi học kế tiếp. Kéo vạch thời gian xuống để làm mới. Chọc Đóm hoặc giữ rồi thả để đổi [nền tối](../../docs/today-dark.png). Tắt Đóm ở **Cài đặt → Chung**.
- **Đã xong** hiển thị số mục đã hoàn thành. Bấm vòng tròn cạnh tên trong **Hôm nay** hoặc **Deadline** để ẩn bài hoặc việc riêng. Bấm **Hoàn tác** trong thông báo hiện ngay sau đó để bỏ dấu. Dấu này chỉ lưu trên máy. Bài có nhãn **Đã nộp trên Courses** do Courses xác nhận và không thể hoàn tác trong Lumus. [Xem ảnh](../../docs/done.png)
- **Deadline** xếp bài theo ngày. Mở bộ lọc để chọn trạng thái hoặc bật **Nhóm theo môn**. Mở **Đã xong** để xem lại các mục đã hoàn thành.
- **Lịch thi**. Bạn có thể xem lịch thi công khai trên trang Khảo thí HCMUS (và file lịch thi chi tiết `.xlsx` kèm phòng thi, mã môn chương trình tiên tiến trên `ctda.hcmus.edu.vn` nếu học Chương trình Đề án CNTT) mà không cần đăng nhập. Khi bạn kết nối Courses, Lumus đối chiếu môn và lớp của bạn với lịch trường để tìm ca thi. Portal HCMUS là tuỳ chọn: khi bạn lấy thời khoá biểu, Lumus cũng nhận ca thi cá nhân nếu trường đã công bố trên Portal. Mở **Lịch → Xem tất cả ca thi** để kiểm tra. Môn chưa khớp lớp nằm ở mục **Chưa xếp ca** với ba lựa chọn: **Chọn ca thi**, **Thi riêng** (nhập `hh:mm dd/mm/yyyy` (app tự thêm `:`, dấu cách và `/`)) hoặc **Không thi**. **Xem lịch thi gốc** mở thông báo của đợt thi hoặc trang Khảo thí/CTĐA nếu chưa có ca khớp. **Kế hoạch năm học** mở PDF trên máy của chương trình đại trà hoặc đề án. Khi đồng bộ, ứng dụng kiểm tra bản mới của các PDF và chỉ thay bản cũ khi tải thành công. Luôn đối chiếu với [thông báo của trường](https://ktdbcl.hcmus.edu.vn/index.php/cong-tac-kh-o-thi/l-ch-thi-h-c-ky) và [CTĐA](https://www.ctda.hcmus.edu.vn/vi/).
  - Để ẩn một kỳ thi đã có ca, mở môn rồi chọn **Không thi giữa kỳ** hoặc **Không thi cuối kỳ**. Mở **Đã ẩn** và chọn **Hiện lại** để khôi phục lựa chọn ca thi trước đó. Mục này thu gọn khi khởi động và nhớ trạng thái đóng mở trong phiên.
- [**Tin trường**](../../docs/news.png) lấy tin từ HCMUS, CTSV, Khảo thí, trang web 10 khoa và `ctda.hcmus.edu.vn` (bỏ qua bài `/en/` tiếng Anh), dùng phân trang cursor cuộn vô hạn kèm truyền sớm tin đầu tiên, và tự ẩn tin sau đại học cùng hệ đào tạo khác (đào tạo từ xa, vừa làm vừa học, văn bằng 2, hoàn chỉnh đại học, cao đẳng). Chọn **Dành cho bạn** hoặc **Tất cả**, lọc chủ đề và tìm theo tiêu đề, nội dung bài hoặc tên tệp đính kèm. Ứng dụng đọc tin mới và kiểm tra lại nội dung khi tải tin để lấy chữ trong bài và tên tệp (tin CTĐA còn kiểm tra tệp PDF đính kèm qua WordPress media API. Tin chỉ có tiêu đề chung chung được xếp chủ đề theo phần đầu bài). Ô tìm kiếm khớp khi mọi từ bạn gõ có mặt ở đâu đó trong tiêu đề hoặc bài, không cần liền nhau. Bộ lọc **Dành cho bạn** dựa vào tiêu đề và tên tệp đính kèm (tên như `K2024` hay `K.2024` được hiểu là khóa 2024. Tên như `CTTT`, `TCTA`, `CLCAO` cho biết chương trình khi tiêu đề không ghi), chứ không dựa vào nội dung bài vì bài thường nhắc nhiều khoa và khóa. Khóa của bạn lấy từ MSSV mà tài khoản Courses đăng nhập (`24123456` là khóa 2024) và được nhớ trong `intake.json`, nên biết ngay khi mở app. Tin chủ đề Tốt nghiệp chỉ hiện từ năm học thứ tư (từ 1/9 của năm khóa + 3), đủ sớm cho người tốt nghiệp sau 3,5 năm. Tin cho tân sinh viên chỉ hiện đến hết tháng 7 năm sau năm khóa. Ứng dụng lưu tối đa 30 tin, kèm tối đa 6000 ký tự nội dung và 6000 ký tự trích từ PDF cho mỗi tin, trong `news.json` để xem lại khi mất mạng.
- **Portal HCMUS**: **Cài đặt → Đồng bộ → Thêm nguồn → Portal HCMUS → Lấy từ Portal** mở `lumus-portal`, một cửa sổ WebView riêng (WebKitGTK 4.1 trên Linux, WebView2 trên Windows (bộ cài tự cài WebView2 Runtime nếu máy chưa có, ví dụ một số máy Windows 10), WKWebView ở chế độ không lưu phiên trên macOS) để bạn đăng nhập trang chính thức. Riêng **Chương trình Đề án** khoa CNTT (`tcta`, `tientien`) đăng nhập `https://portal.ctdb.hcmus.edu.vn` và chọn kỳ trong Kết quả ĐKHP. Lumus lấy giờ từ Portal, đối chiếu ngày và phòng với PDF của chương trình, lưu riêng vào `portal-tcta.json` hoặc `portal-apcs.json`. Nếu thiếu PDF đúng kỳ, nhập ngày học thủ công. Với các chương trình dùng `https://new-portal4.hcmus.edu.vn`, trang gửi GET rồi POST các biểu mẫu `pid=212` (thời khoá biểu) và `pid=180` (lịch thi) cho học kỳ hiện tại (HK1 từ tháng 9, HK2 từ tháng 2, HK3 từ tháng 7) và học kỳ kế tiếp nếu Portal đã liệt kê, chuyển các bảng về qua IPC và cửa sổ tự đóng. App chỉ nhận tin từ `https://new-portal4.hcmus.edu.vn`, kiểm tra mã môn, ngày giờ và học kỳ trước khi lưu `portal.json`. Tiết được đổi ra giờ theo cơ sở (`cs1` Nguyễn Văn Cừ từ 7:00, còn lại Linh Trung từ 7:30). Buổi học chạy từ ngày bắt đầu khoá học trên Courses, tối đa 16 tuần và dừng trước ngày thi cuối kỳ của môn. Buổi học của kỳ kế tiếp chỉ hiện khi Courses (tên khoá học có ghi học kỳ) hoặc Portal cho biết ngày bắt đầu. Ca thi của kỳ đó hiện ngay. Ca thi Portal thắng mọi lựa chọn ca thi, trừ **Không thi**. Môn chỉ có trên Portal vẫn hiện. Tách riêng chương trình để Lumus vẫn mở được trên máy thiếu WebKitGTK.

- **Lịch** chuyển giữa **Tuần** và **Tháng**. Trong tuần, vạch xanh chỉ giờ hiện tại. Ô có vân nhạt là buổi học, ô đậm là ca thi. Bấm ô để xem môn, giờ và phòng. Buổi đã báo nghỉ được ẩn. Chọn **Hiện N buổi nghỉ** để xem lại, chuyển trang là ẩn lại.
- **Thay đổi lịch học**: mỗi phút app đọc tin diễn đàn mới và tin trường đã tải để tìm câu báo nghỉ học, học bù hoặc đổi phòng (so khớp từ khoá không dấu, ngày `dd/mm`, tiết hoặc giờ, phòng sau chữ "phòng"). Tin diễn đàn gắn với môn theo tên khoá học. Thông báo chung của trường và khoa luôn chờ bạn đồng ý, mỗi thông báo một thẻ (xem [cách đọc](../../docs/school-notices.md)). Thay đổi từ diễn đàn tự áp dụng khi chỉ khớp một môn, ngày nghỉ rơi đúng buổi học, buổi bù có đủ ngày, giờ và phòng, hoặc đổi phòng chỉ ứng với một buổi. Mở buổi học để xem nguồn và **Hoàn tác**. Các trường hợp khác vào **Cần bạn xác nhận**. Chọn **Thêm vào lịch** hoặc **Bỏ qua**. Tin diễn đàn môn học có chữ như "vấn đáp", "seminar", "thuyết trình", "báo cáo đồ án", "thi giữa kỳ" hay "lịch thi" thành ca thi riêng: mỗi dòng có ngày và giờ (bỏ dòng nói về hạn nộp hay học bù) là một ca. Bài chỉ có một ca và tiêu đề hoặc chính dòng đó nói về thi thì ca tự vào **Lịch thi**, lịch tháng và nhắc thi. Bài có nhiều ca (mỗi nhóm một ngày) chờ bạn áp dụng đúng ca của mình. Ca nào trường hoặc Portal đã có cùng môn cùng ngày thì không thêm. Kết quả lưu trong `lesson-changes.json` và tự xoá khi buổi học đã qua. Việc tạo bằng **Nhắc tôi** nhớ link và tiêu đề tin gốc. Khi một tin trường đăng sau có tiêu đề trùng ít nhất một nửa số từ đáng kể, có chữ như "gia hạn", "điều chỉnh", "thay đổi" và ghi đúng một hạn mới (khác hạn hiện tại), Lumus đề xuất dời hạn. Bạn xác nhận để thêm hoặc dời hạn, rồi có thể chọn **Hoàn tác**. Nếu thiếu giờ, hãy nhập giờ trước khi lưu. “Đến hết ngày” được tính là 23:59. Các công tắc nằm ở **Thông báo → Tuỳ chỉnh → Thay đổi lịch**: cả nhóm, tự cập nhật lịch học, đề xuất dời hạn việc và thông báo hệ thống khi có thay đổi (tuân theo Nhận thông báo và Giờ yên lặng). Tuỳ chỉnh cũ được bật sẵn các công tắc này khi cập nhật. Chọn Tối giản, Cân bằng hay Đầy đủ không đổi chúng.
- **Ctrl+1**, **Ctrl+2**, **Ctrl+3**, **Ctrl+4** và **Ctrl+5** lần lượt mở Hôm nay, Deadline, Lịch, Môn học và Tin trường (trên macOS là **⌘1** đến **⌘5**). Khi đổi kỳ, danh sách môn chuyển tiếp ngay dưới bộ chọn. Mở môn và quay lại dùng hai hướng chuyển động ngược nhau. Đổi bài hướng dẫn giữ nguyên thanh tiêu đề. Tắt hiệu ứng chuyển động trong hệ điều hành để các trạng thái này hiện ngay.
- Bấm vào bài tập để đọc mô tả, mở tệp đính kèm và liên kết hoặc chọn **Mở trên Courses** để xem bài gốc.
- Tác vụ nhắc hạn cũng báo **chủ đề mới trên diễn đàn** các môn (không tính reply). Lumus chỉ báo chủ đề đăng từ khi cài hoặc tạo hồ sơ trên máy. Bài cũ được chỉnh sửa sau khi Lumus đã ghi nhận vẫn có thể tạo thông báo mới. Tin trường lấy lần đồng bộ đầu làm mốc và xếp theo ngày đăng, mới nhất trước.
- Mỗi lần kiểm tra chỉ hiện **một** thông báo nổi. Các mục mới từ các trang được gộp chung. Mỗi trang hết phiên có một lời nhắc đăng nhập riêng.
- Bấm vào thông báo nổi để mở ứng dụng: một mục thì hiện luôn nội dung, nhiều mục thì mở danh sách. Nếu ứng dụng đang mở thì dùng lại cửa sổ đó. Việc đưa cửa sổ lên trước hiện chỉ làm được trên niri. Thông báo gửi qua D-Bus, không cần `notify-send`.
- Bài tập mới không đặt hạn nộp cũng được báo một lần.
- Lumus hiện dữ liệu đã lưu rồi làm mới ở nền. Có thể chọn chu kỳ 5, 10, 15, 30 hoặc 60 phút ở **Tự làm mới** trong **Cài đặt → Đồng bộ → Courses HCMUS**. Lumus bỏ qua lượt làm mới cửa sổ khi bạn đang soạn hoặc nộp bài. Danh sách bài, trạng thái, mô tả và liên kết nằm trong `items.json`. Mã đăng nhập được lưu riêng.
- Ô tìm kiếm tìm theo tên bài hoặc môn, không cần dấu, không cần đúng thứ tự từ, gõ tắt chữ đầu được (`csdl` ra Cơ sở dữ liệu) và bỏ qua lỗi gõ nhỏ khi không có gì khớp đúng. Gợi ý hiện bên dưới, chọn bằng chuột hoặc phím ↑ ↓ Enter.
- Nút chuông mở **Thông báo**, nhóm tối đa 200 thông báo mới nhất theo ngày, lưu tại `~/.local/share/lumus/notices.json`. Bấm vào một thông báo để đọc nội dung ngay trong ứng dụng. Bấm **⋯ → Ghim** trên một dòng để thêm nó vào **Đã ghim**, lưu riêng tại `~/.local/share/lumus/pinned.json` (tối đa 50) và giữ nguyên dù thông báo đã rời khỏi danh sách gần đây. Bỏ ghim thì xoá khỏi tệp.
- Mở **Cài đặt → Cập nhật** để xem phiên bản. Chấm xanh trên bánh răng báo có bản mới. **Kiểm tra ngay** hiện kết quả tại chỗ kể cả khi tắt **Tự kiểm tra bản mới**. Chọn **Cập nhật** hoặc **Mở trang tải** tuỳ bản cài. Xem [hướng dẫn từng nền tảng](#cập-nhật-lumus).
- **Cài đặt → Góp ý và báo lỗi** chỉ gửi khi bạn bấm **Gửi**: nội dung, cách liên hệ (nếu điền), phiên bản và hệ điều hành, qua Google Forms.
- Khi thấy kết quả sai, chọn “Chưa đúng” hoặc “Lumus bỏ sót điều gì?” rồi chọn lý do. Chỉ khi bạn bấm Gửi, Lumus mới gửi báo cáo qua Google Forms cho nhà phát triển. Báo cáo gồm lý do, mục xảy ra lỗi, cách Lumus tạo kết quả, phiên bản ứng dụng, hệ điều hành và đường dẫn bài gốc nếu là tin công khai của trường hoặc khoa. Ghi chú chỉ gửi khi bạn điền. Nội dung kết quả chỉ gửi khi bạn chọn “Gửi kèm nội dung này”. Bạn có thể xem lại trước khi gửi.
- Nhấn `/` để tìm theo tên bài hoặc môn, có thể gõ không dấu. Nhấn `Esc` để đóng hộp thoại, Cài đặt hoặc xoá tìm kiếm.
- Hạn từ 00:00 đến 04:59 được chú thích thuộc đêm hôm trước, trong danh sách, hộp chi tiết và thông báo nhắc hạn.
- Ứng dụng mặc định dùng giao diện sáng. **Cài đặt → Chung → Nền tối** lưu lựa chọn vào thư mục cấu hình người dùng tại `lumus/theme`.

Ứng dụng lấy dữ liệu khi mở hoặc khi chọn **Làm mới**. Hạn nộp dùng giờ địa phương và trường `duedate` của bài, chưa tính gia hạn riêng. Bài không có hạn hoặc không nhận bài nộp không vào danh sách hạn, nhưng vẫn có thể được thông báo khi mới đăng. Moodle trả danh sách bài trong một lần gọi. Lumus phân trang trên máy theo hạn nộp, mã bài và trang Courses. Ứng dụng chỉ kiểm tra trạng thái cho các bài đã nạp trong Deadline. Ứng dụng kiểm tra bài nhóm theo kết quả chung của nhóm. Nếu chưa xác minh được, ứng dụng vẫn nhắc theo mốc đã chọn và đánh dấu **Cần kiểm tra**. Khi có cảnh báo, hãy đối chiếu trực tiếp trên Courses.

- **Deadline** có bộ lọc theo trạng thái. Bấm **+** để đặt hạn cá nhân, mở lại việc để sửa, đánh dấu hoàn thành hoặc xoá. Việc cá nhân lưu trên máy, dùng chung mốc nhắc Deadline và không gửi lên Courses. Quiz có giờ đóng hiện khi Courses cấp quyền. Bấm để xem giờ mở, thời lượng nếu có và mở Quiz trong trình duyệt.
- **Sắp hết hạn** ở đầu Tin trường giữ tối đa 3 tin có hạn trong 14 ngày, chỉ gồm học vụ, học phí, tốt nghiệp, rèn luyện và hành chính. Sự kiện, việc làm, học bổng chỉ vào đây khi bạn lưu tin, đặt nhắc hoặc lọc đúng chủ đề đó. Bấm **×** để ẩn tin, **Hoàn tác** để lấy lại. Phím **↑** và **↓** chuyển tin, **Esc** bỏ chủ đề đang chọn để xem tất cả.
- **Tin trường** ưu tiên kết quả khớp tiêu đề, sau đó đến tên tệp. Mở **⋯** trên bài để lưu tối đa 30 tin, tạo nhắc việc hoặc ẩn tin. Vào **Tất cả** để hiện lại. Khi bấm **Nhắc tôi**, app gợi ý hạn còn hiệu lực từ tiêu đề và 6.000 ký tự đầu của nội dung bài, kèm trích dẫn. Nếu có nhiều hạn, chọn một mốc. Các mốc đã qua nằm trong nhóm “Đã hết hạn” để đối chiếu, không thể chọn làm hạn nhắc. Nếu tin chỉ ghi ngày, nhập thêm giờ. Kiểm tra với **Xem tin gốc** rồi bấm **Thêm việc** để lưu. Để tìm kiếm khi đồng bộ, ứng dụng dùng `pdftotext` nếu có và chỉ đọc lớp chữ của 8 trang đầu trong PDF đầu tiên trên máy chủ trường (tối đa 3 MiB).
- **Hạn trong PDF**. Khi bấm **Nhắc tôi**, Lumus kiểm tra tối đa 4 tệp công khai của trường hoặc Google Drive, mỗi tệp tối đa 12 MiB và 8 trang đầu. Ứng dụng ưu tiên tên tệp khớp chương trình hoặc khóa khi có thông tin, bỏ qua thư mục Drive và không yêu cầu đăng nhập Google. Nếu lớp chữ thiếu hoặc bị lỗi, Tesseract đọc từng trang bằng tiếng Việt trên máy. Mở liên kết bên cạnh gợi ý để đối chiếu ngày, giờ và đối tượng áp dụng, nhất là với bảng hoặc bản quét. OCR có thể đọc sai. Không có gợi ý thì nhập hạn thủ công.
- **Bộ nhớ đệm PDF của Tin trường**. Ứng dụng giữ chữ và thông tin nguồn trong `news-ocr.json` (tối đa 10 MB), dùng lại trong 7 ngày và loại dữ liệu cũ khi cập nhật. Không lưu PDF hoặc ảnh trang. Chọn **Đăng xuất và xoá dữ liệu trên máy** để xoá bộ nhớ đệm.
- **Tài khoản và dữ liệu** trong Cài đặt cho phép đăng xuất từng nguồn hoặc tất cả. Ứng dụng đóng sau khi xác nhận. Đăng xuất giữ tài liệu, việc cá nhân và tin đã lưu. Chọn **Đăng xuất và xoá dữ liệu trên máy** để xoá cả các tệp đã tải và hai PDF của trường mà vẫn giữ ứng dụng. Phiên trong trình duyệt không thay đổi.
- Chấm xanh bên trái đánh dấu tin chưa đọc trong **Thông báo**. Bấm một tin để đọc nội dung. Bạn có thể lọc theo nguồn, đánh dấu đã đọc, ghim và xoá từng thông báo khỏi Gần đây (bản đã ghim vẫn giữ). Chấm xanh báo còn tin chưa đọc.

Đọc PDF là tuỳ chọn. Lumus kèm mô hình tiếng Việt của [tessdata_fast](https://github.com/tesseract-ocr/tessdata_fast) và ghi `vie.traineddata` vào thư mục dữ liệu lần đầu cần OCR. Trên Linux, ứng dụng tìm `pdftotext`, `pdftoppm` và `tesseract` trong `/usr/bin` (gói `poppler-utils` và `tesseract-ocr` trên Ubuntu, `poppler` và `tesseract` trên Arch). Trên macOS, ứng dụng dùng PDFKit và Vision có sẵn trong hệ điều hành. Bộ cài Windows chứa Tesseract, Poppler và các DLL cần thiết trong `pdf-tools` cạnh `Lumus.exe`. Ứng dụng ưu tiên bản đi kèm, không yêu cầu người dùng sửa PATH hoặc cài thêm phần mềm. Tác vụ nền lưu nội dung trang tin đầu trong `news-front.json` để không tải lại khi mở ứng dụng.

### Phím tắt

| Phím | Việc |
|---|---|
| **Ctrl+1 / 2 / 3 / 4 / 5** | Mở Hôm nay, Deadline, Lịch, Môn học, Tin trường |
| **Tab / Shift+Tab** | Chuyển đến mục tiếp theo hoặc quay về mục trước |
| **Enter / Space** | Kích hoạt nút đang có viền |
| **Ctrl+,** | Mở Cài đặt |
| **Ctrl+K** | Mở hoặc đóng Hỏi Lumus |
| **Ctrl+F / /** | Tìm theo tên bài hoặc môn, gõ không dấu cũng được |
| **Ctrl++ / Ctrl+- / Ctrl+0** | Phóng to, thu nhỏ hoặc đưa cỡ chữ về 100% |
| **Esc** | Quay lại từ bài hướng dẫn, đóng hộp thoại, Cài đặt hoặc xoá tìm kiếm |
| **Ctrl+O** | Chọn tệp khi nộp bài |
| **Ctrl+L** | Nhập nội dung bài nộp |
| **Ctrl+R / Ctrl+D** | Xem lại bài nộp / xem lại bản nháp |
| **Alt+1 … 4** | Tích các xác nhận trước khi gửi |

Trên macOS dùng **⌘** thay cho **Ctrl** và **Option** thay cho **Alt**, ví dụ **⌘1** hoặc **⌘,**.

## Môn học và tài liệu

Mở [danh sách môn](../../docs/subjects.png) để xem số mục mới. Khi tác vụ nền được phép chạy, Lumus kiểm tra tài liệu và liên kết của môn đang học khoảng 30 phút một lần. Lần đầu chỉ ghi nhận. Sau đó mỗi môn có tối đa một thông báo **Tài liệu mới** trong một lượt. Chọn **Mở môn học** để xem các hàng **Mới** hoặc **Đã cập nhật** ở đầu từng phần. Tệp đã tải không tự đổi theo bản mới trên máy chủ.

[Chi tiết môn Courses](../../docs/subject.png) và [môn có cả nguồn Classroom](../../docs/subject-classroom.png).

Trong **Môn học**, mở môn, bấm **Đánh dấu đã kết thúc** rồi xác nhận. Lumus ẩn các buổi học và học bù từ hôm nay của đúng mã môn và học kỳ. Khi đồng bộ thành công, các buổi này cũng được gỡ khỏi lịch do Lumus tạo trên Google Calendar. Lịch thi, hạn nộp, tài liệu và sự kiện tự tạo vẫn được giữ. Chọn **Mở lại môn** để khôi phục lịch trong khoảng đồng bộ. Nếu thiếu mã môn hoặc học kỳ, ứng dụng chỉ đổi trạng thái trong danh sách.

- **Môn học** mở kỳ hiện tại. Đổi năm học bằng mũi tên rồi chọn **HK 1**, **HK 2** hoặc **Hè**. Chọn **Kỳ hiện tại** để quay về. Kiểm tra **Chưa rõ kỳ** nếu không thấy môn. Courses trả một danh sách chung, ứng dụng lọc theo kỳ trên máy.
- Tìm theo tên hoặc mã môn rồi mở môn để lấy thông tin giảng viên và danh mục tài liệu. Bấm email để soạn thư hoặc **Sao chép** nếu Courses cho phép xem địa chỉ.
- Chọn **Tải về** cạnh tệp rồi **Mở** để xem ngoại tuyến. Ứng dụng lưu tệp trong `materials` theo nguồn, tài khoản và môn. Liên kết ngoài và tệp vượt 512 MiB cần **Mở trên Courses**.
- **Xoá → Xoá trên máy** chỉ xoá bản tải. Để xoá theo môn, vào **Cài đặt → Tài khoản và dữ liệu → Tài liệu đã tải**, kiểm tra dung lượng, chọn **Xoá tất cả** cạnh môn rồi xác nhận.
- Khi có tài liệu kỳ cũ, **Giữ lại** tắt lời nhắc đến kỳ sau cho tài khoản đó. **Xem và xoá** cho chọn từng môn của tất cả các kỳ trước. Kiểm tra số tệp và dung lượng trước khi xác nhận. Tệp chưa rõ kỳ, kỳ này và kỳ sau không nằm trong danh sách.

### PDF của trường

**Cài đặt → Chương trình đào tạo** chờ đủ ngành và khoá, còn **Lịch → Kế hoạch năm học** và **TKB (PDF)** (cho Chương trình Đề án CNTT) chỉ cần thông tin chương trình. Lumus tự tải các PDF công khai vào `school` trong thư mục dữ liệu. Cả cửa sổ chính và tác vụ nền bỏ qua bản đã kiểm tra trong 12 giờ gần nhất nếu tệp còn trên máy.

Bấm tên tài liệu để mở bằng trình đọc PDF mặc định. **Mở PDF đã lưu** cho biết có thể dùng bản cũ khi cập nhật lỗi. Nếu chưa có bản lưu, kiểm tra kết nối rồi bấm lại. Ứng dụng so sánh URL, thông tin phiên bản và kích thước, kiểm tra cấu trúc cơ bản của PDF trước khi thay tệp. Giới hạn cho mỗi PDF tự tải là 32 MiB.

## Tuỳ chỉnh thông báo

Bấm chuông **Thông báo** rồi mở **Tuỳ chỉnh**. Dòng **Nhắc nhở và thông báo** trong **Cài đặt → Chung** cũng dẫn tới đây. Bấm tên nhóm có mũi tên để xem chi tiết. Dùng công tắc bên phải để bật hoặc tắt từng nguồn. Tắt **Nhận thông báo** vẫn giữ các lựa chọn trước đó. Lựa chọn tự lưu trong `alerts.json` ở thư mục cấu hình. Chế độ xem trước không ghi thay đổi.

[Xem màn hình thông báo](../../docs/notifications.png) và [danh sách tin](../../docs/inbox.png). **Tài liệu và liên kết mới** dùng chung cho Courses và các lớp Classroom đang theo dõi.

- **Cân bằng** là mặc định. Nhắc hạn nộp trước 24 giờ, nhắc thi trước 24 giờ và 2 giờ, báo chủ đề diễn đàn mới, tài liệu, liên kết mới và tin học vụ, học bổng, học phí, tốt nghiệp trong **Dành cho bạn**.
- **Tối giản** chỉ bật Deadline và Lịch thi trong các nhóm do chế độ này quản lý. **Đầy đủ** bật Deadline, Lịch thi, Tin trường, tài liệu, liên kết và Diễn đàn, tất cả chủ đề và mọi mốc nhắc. Ba chế độ không đổi nhóm **Thay đổi lịch**. Có thể chọn nhiều mốc. Muốn bỏ mốc cuối cùng, tắt **Sắp đến hạn** hoặc **Sắp đến giờ thi**.
- **Tin trường** kiểm tra trang tin mới nhất mỗi 30 phút khi tác vụ nền chạy. Lần đầu chỉ ghi nhận các tin đã có. Từ khoá trong tiêu đề, nội dung đã lập chỉ mục và tên tệp được so khớp không dấu, phân cách bằng dấu phẩy. Tin khớp một từ khoá được báo kể cả ngoài bộ lọc, miễn là nhóm Tin trường đang bật.
- **Lịch thi** dùng ca đã xác định hoặc giờ thi riêng và bỏ qua các kỳ thi đã ẩn. Tác vụ nền dùng lại lịch đã lưu, kiểm tra nguồn khi lịch quá 12 giờ. Khi mới bật, các ca có sẵn chỉ được nhắc nếu đến mốc đã chọn.
- **Giờ yên lặng** mặc định tắt. Khi bật, thông báo chỉ vào **Gần đây**. Tuỳ chọn ngoại lệ cho phép hiện thông báo đã chọn khi còn tối đa 1 giờ trước hạn nộp hoặc 2 giờ trước ca thi. Ngoại lệ không tự thêm mốc nhắc.

## Đăng nhập và kiểm tra bằng terminal

Trong `apps/desktop`, các lệnh `--live`, `--login` và `--token` nhận tham số `fit`, `hcmus` hoặc `ctda` (mặc định là `fit`).

```sh
cargo run --locked --bin lumus -- --live fit
cargo run --locked --bin lumus -- --live hcmus
cargo run --locked --bin lumus -- --live ctda
```

1. Nếu chưa có khóa đã lưu, ứng dụng mở trang Courses đã chọn. Dùng đúng tài khoản và phương thức đăng nhập bạn thường dùng, ví dụ Microsoft 365.
2. Chỉ xác nhận mở Lumus khi bạn vừa yêu cầu đăng nhập. Giữ terminal mở trong lúc chờ, tối đa ba phút. Không chia sẻ URL trả về, ảnh thanh địa chỉ hoặc token.
3. Lumus kiểm tra thông tin tài khoản bằng `core_webservice_get_site_info` và danh sách bài bằng `mod_assign_get_assignments` trước khi lưu khóa riêng cho từng trang. Tài khoản chưa có bài hoặc chỉ có bài nhóm vẫn kết nối được.

Lần sau `--live` dùng lại khóa đã lưu. Khi Moodle trả về `invalidtoken`, ứng dụng thử đăng nhập qua trình duyệt một lần. Lỗi mạng và lỗi quyền truy cập không kích hoạt đăng nhập lại.

- `--login` chủ động đăng nhập lại. Nếu thành công, khóa mới thay thế khóa của trang đã chọn.
- `--token` giữ cách nhập token thủ công cho một lần chạy, không lưu.
- `--demo` dùng dữ liệu giả lập, không cần mạng sau khi biên dịch.
- `cargo test --locked` chạy kiểm thử ngoại tuyến.
- `cargo test --locked live_read_only -- --ignored --nocapture` kiểm tra dữ liệu thực bằng phiên đã lưu và chỉ in số liệu tổng hợp.

## Tích hợp Linux

Bản Flatpak (`flatpak/`, id `io.github.Shinkiisme.Lumus`) chạy trong sandbox: nhận ra bằng tệp `/.flatpak-info`, dùng portal Background cho nhắc hạn nền (`lumus --remind-loop`), tệp desktop đã xuất nhận liên kết đăng nhập `lumus://` và `moodlemobile://` rồi chuyển cho lần đăng nhập đang chờ qua ổ cắm trong `$XDG_RUNTIME_DIR/app/io.github.Shinkiisme.Lumus`, và ẩn nút gỡ cùng mục tự kiểm tra bản mới. Chi tiết quyền và cách dựng nằm trong [flatpak/README.md](flatpak/README.md).

Nhắc hạn nền dùng systemd user timer khi `systemctl --user` chạy được. Nếu không, `install.sh` tạo `~/.config/autostart/io.lumus.Reminders.desktop` chạy `lumus --remind-loop` (kiểm tra mỗi 5 phút, mỗi người dùng một vòng lặp) và bật ngay vòng lặp đó. Không cần systemd 254: khi `systemd-run` cũ không có `--expand-environment`, Lumus tự nhân đôi `$` và `%` trong tham số, còn không có systemd thì chạy thẳng cửa sổ thông báo.

Lần đăng nhập qua trình duyệt đầu tiên tạo `io.lumus.Login.desktop` trong thư mục ứng dụng của người dùng và đăng ký riêng `lumus://`. Nếu ứng dụng khác đã đăng ký giao thức này, Lumus dừng lại. Chỉ tiến trình đang chờ đúng phiên mới nhận phản hồi qua D-Bus.

Trang `courses.hcmus.edu.vn` bỏ qua `lumus://` và luôn trả về `moodlemobile://`, nên khi đăng nhập HCMUS hoặc CTĐA, ứng dụng đăng ký thêm `moodlemobile://`, chỉ khi chưa có ứng dụng nào khác giữ nó.

Luồng đăng nhập phụ thuộc vào cấu hình Moodle tại trường. Nếu Moodle chỉ cho phép ứng dụng chính thức, không chuyển tiếp liên kết thủ công và không đặt lại khóa của điện thoại. Liên hệ quản trị viên để hỏi về quyền Web Services cho ứng dụng riêng.

Lumus không đọc dữ liệu hồ sơ Brave. Moodle trả khóa qua URI nên trình duyệt và hệ thống mở liên kết có thể xử lý dữ liệu nhạy cảm. Ứng dụng không in URI, token hoặc nội dung bài tập. Yêu cầu REST chỉ gửi tới courses.fit.hcmus.edu.vn, courses.hcmus.edu.vn hoặc courses.ctda.hcmus.edu.vn qua HTTPS và không theo chuyển hướng.

## Nộp bài

[Chi tiết bài](../../docs/detail.png) → [Soạn bài nộp](../../docs/submit-compose.png) → [Xem lại trước khi gửi](../../docs/submit-review.png).

1. Trong **Deadline**, mở bài cần nộp rồi chọn **Nộp bài**. Lumus kiểm tra phiên đăng nhập và quyền của bài trên Courses.
2. Chọn tệp trên máy, kéo thả nếu hệ thống hỗ trợ hoặc nhập nội dung. Có thể dán liên kết vào ô văn bản khi giảng viên cho phép. Tổng dung lượng tệp tối đa 128 MiB, tính cả tệp giữ lại. Giới hạn của bài có thể thấp hơn.
3. Xem lại nội dung, tệp cũ, tệp mới và tệp sẽ bỏ. Đọc cam kết nếu có. Bài nhóm thay đổi nội dung đã lưu cần hai xác nhận riêng. Nếu mỗi thành viên phải xác nhận, bạn chỉ xác nhận cho mình.
4. Lưu nháp khi được phép hoặc nộp chính thức. Với bài không có bản nháp, lưu có thể nộp ngay. Nếu mạng gián đoạn, tệp tạm hoặc bản nháp có thể đã lên Courses. Kiểm tra lại trước khi thử lần nữa.

Chọn **Mở trên Courses** nếu bài dùng tiện ích chưa hỗ trợ, tệp nhúng, giới hạn thời gian làm bài hoặc yêu cầu cam kết mà ứng dụng không thể gửi. Thành viên khác có thể sửa bài nhóm cùng lúc. Hãy đối chiếu bản cuối trên Courses.

Dùng `--preview` để thử màn soạn và duyệt bằng dữ liệu mẫu. Chế độ này không gửi bài.

### Biểu mẫu FIT và cam kết trực tiếp

Với bài dùng `fitnhom` (chọn cá nhân hoặc nhóm) hoặc yêu cầu cam kết ngay khi lưu, Lumus đọc và gửi biểu mẫu ngay trong ứng dụng thông qua phiên web Courses đăng nhập trong cửa sổ WebView tích hợp (`lumus-portal`). Trên FIT, một bài thường chưa từng nộp cũng có thể yêu cầu mở phiên web để kiểm tra xem biểu mẫu có bật `fitnhom` hay không. Lumus dùng lại phiên web khi còn hiệu lực và yêu cầu đăng nhập lại khi hết hạn, đăng xuất hoặc đổi tài khoản. Sau đó chọn **Em làm một mình** hoặc **Bài nhóm** (tìm bạn cùng lớp không dấu), đính kèm bài, tích cam kết và xem lại trước khi nộp. Hồ sơ WebView của Courses nằm riêng tại `courses-webview/<site>` (tách biệt với `portal-webview`. Trên macOS dùng chế độ ẩn danh, không lưu lên đĩa). `lumus-portal` xuất các cookie khớp máy chủ và đường dẫn cần thiết cho Lumus. Sau khi xác minh tài khoản với Courses, Lumus lưu phiên web dưới dạng mã hoá trong kho bảo mật của hệ điều hành, tách riêng với mã truy cập. Nếu kho không dùng được hoặc phiên quá lớn, Lumus chỉ giữ bản sao này trong RAM. Khi mở lại ứng dụng, bạn vào thẳng màn soạn nếu phiên đã lưu còn hiệu lực. Khi đồng bộ, Lumus thử gia hạn phiên bằng `core_session_touch` tối đa một lần mỗi 25 phút cho mỗi trang đang bật. Máy chủ vẫn có thể kết thúc phiên. Lumus yêu cầu đăng nhập khi thiếu phiên hợp lệ hoặc Courses từ chối phiên. Kết nối lại, đăng xuất, xoá dữ liệu hoặc gỡ ứng dụng sẽ xoá phiên.

Sau khi lưu nháp hoặc nộp thành công, Lumus nhớ lựa chọn cá nhân hoặc nhóm theo từng môn và tài khoản trên máy này. Nếu bài tiếp theo chưa có lựa chọn, bấm **Dùng nhóm gần nhất của môn này** hoặc **Dùng lại lựa chọn làm một mình**. Lumus chỉ điền những bạn còn trong danh sách lớp và báo số bạn bị thiếu. Bạn vẫn cần xem lại và xác nhận trước khi gửi. Tệp `fitnhom-groups.json` lưu mã và tên hiển thị của thành viên. Đăng xuất một trang sẽ xoá nhóm của trang đó.

Nếu máy không có WebKitGTK 4.1 (Linux) / WebView2 (Windows), bạn đóng cửa sổ đăng nhập, hoặc biểu mẫu phía Courses thay đổi có trường chưa hỗ trợ, Lumus giữ nguyên phương án mở biểu mẫu trên trình duyệt (**Mở trên trình duyệt** / **Mở biểu mẫu nộp bài**). Nếu AI đã chuẩn bị bài, Lumus không tự mở trình duyệt mà hiển thị tên tệp gợi ý và cho bạn sao chép nội dung trước. MCP trả trạng thái `requires_courses` cho các trường hợp chưa mở được trực tiếp. Các bài dùng được API, kể cả HCMUS, giữ nguyên cách nộp.

## Hỏi Lumus và Quét

Bấm biểu tượng Đóm ở góc trên bên phải hoặc **Ctrl+K**. Bạn cũng có thể nhập câu hỏi trong ô tìm kiếm rồi chọn **Hỏi Lumus**. Bạn có thể chuyển giữa các màn chính và Thông báo mà vẫn giữ cuộc trò chuyện. Khung chat ẩn trong Cài đặt. **Chat mới** xoá cuộc trò chuyện để bắt đầu lại. Dấu × chỉ ẩn khung. Câu hỏi từ ô tìm luôn mở cuộc trò chuyện mới.

**Hỏi bằng giọng nói:** bấm nút micro trong ô tìm kiếm hoặc ô chat rồi nói. Lumus tự dừng khi bạn ngừng nói và điền chữ vào ô để bạn xem lại. Trong chat, bấm micro lần nữa khi nói xong để gửi luôn. Lần đầu, Lumus hỏi trước khi tải bộ nghe tiếng Việt (37 MB, từ Hugging Face). Micro chỉ mở khi nút đang bật, âm thanh được xử lý trên máy và không được lưu hay gửi đi. Phòng ồn hoặc câu có nhiều tên riêng, từ tiếng Anh dễ bị nghe sai.

**Hỏi Lumus** dùng dữ liệu đã lưu trên máy. Thử hỏi “Có tin học phí tuần này?” rồi nhắn tiếp “Còn tuần trước?”. Để giới hạn nguồn, hỏi “Thông báo có tin học phí nào?”. Lumus tìm thông báo, không xác nhận số tiền còn nợ hay trạng thái thanh toán.

**Nhờ Lumus đổi lịch:** nhập “dời Toán rời rạc sang thứ sáu 1 giờ chiều”, “thêm việc mua sách tối mai 8h” hoặc “nghỉ buổi học chiều nay”. Lumus đưa ra [một thẻ](../../docs/command-card.png) với **Đồng ý**, **Sửa** và **Thôi**. Nhắn tiếp để chỉnh thẻ. Khi có nhiều cách hiểu, Lumus đưa ra tối đa ba lựa chọn, bấm vào một lựa chọn đủ rõ là lưu ngay. Mỗi lần lưu đều có **Hoàn tác**. Nếu lịch vừa đồng bộ và nội dung đã đổi, Lumus đề nghị xem lại thẻ. Phần này chạy khi không có mạng. Xem [cách hoạt động và số đo](../../docs/command-reader.md).

**Sửa bằng tay:** mở một buổi học, ca thi hoặc bài rồi chọn **Sửa** ([ảnh](../../docs/edit-lesson.png)). Buổi học lặp lại hỏi bạn sửa **Chỉ buổi này** hay **Từ buổi này trở đi**. Với bài trên Courses, chọn **Đặt mốc của bạn**, hạn thật vẫn giữ nguyên và việc nộp bài theo hạn thật. **Về giờ của trường** bỏ phần đã sửa. Thay đổi chỉ lưu trên máy này.

Chọn **Quét** ở đầu cuộc trò chuyện, thêm ảnh hoặc dán văn bản rồi chọn **Phân tích**. Kiểm tra môn học, ngày đăng và hạn trước khi lưu. Dùng mũi tên để trở về hội thoại. Trợ lý hoạt động độc lập với MCP.

- **Hỏi Lumus** nhận câu hỏi như “Mai học phòng nào?”, “Bài nào đang nháp?”, “Lab 4 cần nộp gì?” và “Chiều thứ Sáu có rảnh không?”. Khoảng trống chỉ dựa trên buổi học và ca thi đã biết. Mỗi ca thi ước tính 90 phút. Khi thiếu lịch, kiểm tra lại Portal.
- **Quét** nhận văn bản hoặc ảnh PNG/JPEG tối đa 10 MiB. Trên máy tính có thể kéo ảnh vào bảng Quét. Trên Android có thể chụp ảnh hoặc chia sẻ nội dung sang Lumus. Nếu máy thiếu công cụ OCR tiếng Việt, hãy dán chữ. Kiểm tra lại chữ, ngày đăng và môn học, nhất là khi tin dùng “mai” hoặc “tuần sau”.
- **Việc có thể bạn bỏ sót** gợi ý mốc trong các tin và mô tả bài gần đây. Mở nguồn, sửa ngày giờ và lưu thành việc riêng nếu cần. Gợi ý thay đổi lịch cần được duyệt. Quy tắc cũ tự áp dụng thay đổi rõ ràng vẫn tuân theo tùy chọn thông báo.
- **Kiểm tra bài nộp** trích yêu cầu trong mô tả và cho gắn thêm câu đã chọn từ Quét. Khi xem lại, Lumus so với tên tệp và đọc danh sách tên trong ZIP mới chọn nếu đủ điều kiện (tối đa 32 MiB, 2.000 mục mỗi ZIP). Tệp mã hóa, ZIP lồng hoặc bản chỉ có trên Courses có thể chưa kiểm tra được. Tên tệp không xác nhận chất lượng bài. Bạn vẫn quyết định gửi.

Lumus nhúng gói mô hình **Edge AI trên thiết bị** (~5,48 MiB) chạy hoàn toàn ngoại tuyến trên CPU, kiểm tra tính toàn vẹn bằng SHA-256 và tự lùi về quy tắc tiếng Việt nếu mô hình lỗi. Trợ lý luôn bật. Bạn có thể hỏi tiếp, chọn kết quả theo số và lưu biệt danh môn học trên máy. Các đoạn bạn gắn với bài, đề xuất lịch và lựa chọn bỏ qua được lưu trên thiết bị. Việc riêng đã lưu có thể đồng bộ theo cấu hình Google Calendar. Cần mạng để lấy dữ liệu mới và gửi bài.

![Khung chat trên Hôm nay](../../docs/chat.png)

## Google Classroom

Sau khi chọn khoa và chương trình, mở **Cài đặt → Đồng bộ → Thêm nguồn → Google Classroom**, kết nối tài khoản học viên và cấp quyền xem lớp cùng bài tập. Quyền xem tài liệu và bài đăng của lớp là tuỳ chọn. Nếu chưa cấp, chọn **Cấp thêm quyền** trong cùng mục. Bạn có thể dùng Classroom độc lập với Courses và Google Calendar. Mỗi máy kết nối một tài khoản. Sau khi kết nối, mở lại Google Classroom trong Đồng bộ để [cấp thêm quyền](../../docs/classroom-missing.png).

- Trong **Quản lý lớp**, chọn **Tự động** để Lumus xét mã học kỳ, ngày tạo lớp, ngày đăng bài và hạn sắp tới. **Theo dõi** giữ lớp đang hoạt động qua các kỳ. **Tắt** ẩn lớp và dừng nhắc trên máy này. Các lớp lưu trữ trên Google không được nhắc. Lớp cũ ở chế độ tự động vẫn được kiểm tra để phát hiện bài mới.
- Mở **Môn học** để xem cả bài chưa đặt hạn. Chọn bài để mở trên Classroom và nộp tại đó. Bài có hạn xuất hiện theo bộ lọc của **Hôm nay**, **Deadline** và lịch trong Lumus. Lumus không xuất bài Classroom sang Google Calendar.
- Tài liệu, bài đăng và tệp đính kèm của lớp đang theo dõi nằm cùng danh sách tài liệu và liên kết của môn, mở trong trình duyệt. Mục mới được đánh dấu và báo như trên Courses (công tắc **Tài liệu và liên kết mới**). Bài đăng không làm thay đổi lịch hay đề xuất hạn.
- Lumus kiểm tra định kỳ khi tác vụ nền được phép chạy. Sau lần đồng bộ thành công, bài đã nộp hoặc đã trả không còn được nhắc. Huỷ nộp trước hạn sẽ mở lại các mốc nhắc còn lại. Khi gặp lỗi, xem thời gian cập nhật gần nhất và kiểm tra trực tiếp trên Classroom.
- **Ngắt kết nối** xoá dữ liệu, lựa chọn lớp và nhắc Classroom trên máy này. Nếu cần, bạn có thể [thu hồi quyền của Lumus tại Google](https://myaccount.google.com/connections). Thao tác thu hồi trên Google có thể ảnh hưởng đến cả Calendar.

Bật [Google Classroom API](https://console.cloud.google.com/apis/library/classroom.googleapis.com) trong dự án Google Cloud và khai báo `openid`, `email`, `classroom.courses.readonly`, `classroom.coursework.me.readonly`, `classroom.courseworkmaterials.readonly` và `classroom.announcements.readonly` (hai quyền cuối là tuỳ chọn với học viên). Google có thể mô tả quyền đọc bài tập bao gồm cả điểm. Lumus chỉ yêu cầu mã bài và trạng thái khi đọc bài nộp. Dùng cùng OAuth client Desktop app và cấu hình build như mục Google Calendar bên dưới. Mã làm mới Classroom được lưu riêng trong kho bảo mật của hệ điều hành. Khi không có kho bảo mật, kiểm tra lại cấu hình khoá trước khi kết nối.

## Google Calendar

| Giao diện sáng | Giao diện tối |
| --- | --- |
| ![Cài đặt nền sáng](../../docs/settings.png) | ![Cài đặt nền tối](../../docs/settings-dark.png) |

1. Mở **Cài đặt → Đồng bộ → Thêm nguồn → Google Calendar**. Chọn ít nhất một mục trước khi bấm **Kết nối**. Trên máy tính, bấm trực tiếp từng mục. Nền xanh và dấu tích cho biết mục đang bật. Chọn cùng tài khoản Google trên các thiết bị. Lumus xin xem danh sách lịch và quản lý lịch do ứng dụng tạo. Bản desktop cũ cần xác minh lại tài khoản.
2. Trên máy đầu tiên, chọn lịch Lumus đã liên kết hoặc **Tạo lịch Lumus và đồng bộ**. Trên máy thứ hai, chọn **Dùng** đúng lịch có sẵn. So sánh mã lịch nếu tên trùng. Nếu chưa thấy lịch, kết nối lại để tải danh sách. Đừng tạo thêm lịch nếu muốn dùng chung.
3. Trong mục **Google Calendar**, bật tắt riêng **Lịch học**, **Lịch thi**, **Hạn nộp** và **Việc riêng** theo nhu cầu (tắt **Lịch học** nếu bạn tự tạo lịch học thủ công trên Google). Khi tạo sự kiện trong Google Calendar, chọn **Lumus** ở mục lịch trước khi lưu. Sự kiện trên lịch mặc định và các lịch khác sẽ không xuất hiện trong Lumus.
4. Mở **Hôm nay** hoặc lịch tuần/tháng để xem sự kiện và nguồn. Có thể thêm, sửa và xoá sự kiện trong lịch Lumus. Để sửa cả chuỗi lặp, mở bản gốc trên Google.
5. Lịch bao phủ từ hôm qua đến hết 35 ngày tới. Chọn **Đồng bộ ngay** để cập nhật trước lượt chạy nền. Khi mất mạng, thay đổi đã lưu chờ lần đồng bộ tiếp theo. Nếu hai bên cùng sửa, mở Cài đặt và chọn phiên bản cần giữ. Thay đổi ở Google không sửa dữ liệu trên Portal hoặc Courses.

**Ngắt kết nối** dừng đồng bộ trên máy này và giữ lịch Google, việc cá nhân cùng các chỉnh sửa đang chờ. Để tránh gửi nhầm dữ liệu, khi kết nối lại hãy dùng tài khoản ban đầu. Có thể thu hồi quyền trong [tài khoản Google](https://myaccount.google.com/permissions).

Android cần Android 8 trở lên, ARM64 hoặc x86_64. Riêng kết nối Google cần Dịch vụ Google Play và bản APK có chữ ký đã đăng ký. Các chức năng khác dùng được khi chưa kết nối Google.

### Cấu hình bản dựng

Mục **Google Calendar** chỉ hiện sau khi thiết lập thông tin học tập và bản dựng có cả hai giá trị OAuth. Tạo client kiểu **Desktop app** trong Google Cloud Console, bật Google Calendar API, thêm các phạm vi `openid`, `email`, `calendar.calendarlist.readonly` và `calendar.app.created` vào màn hình xin quyền rồi build với `LUMUS_GOOGLE_CLIENT_ID` và `LUMUS_GOOGLE_CLIENT_SECRET`. Với ứng dụng desktop, Google không coi client secret là bí mật. Các workflow đọc hai biến này từ secret `GOOGLE_CLIENT_ID` và `GOOGLE_CLIENT_SECRET` của kho. Để màn hình xin quyền ở trạng thái **Testing** thì mã làm mới hết hạn sau 7 ngày và chỉ người dùng thử được đăng nhập, nên cần chuyển sang **In production** và qua xác minh của Google trước khi phát hành.

Đăng nhập dùng PKCE với địa chỉ trả về `127.0.0.1` trên một cổng ngẫu nhiên. Mã làm mới nằm trong kho bảo mật của hệ điều hành dưới địa chỉ `https://calendar.google.com`, dữ liệu đồng bộ nằm trong `google-calendar.json`. Mỗi lần làm mới (cả tác vụ nhắc hạn nền `--remind`), Lumus dựng danh sách buổi học, ca thi, hạn nộp và việc cá nhân từ hôm qua tới 35 ngày sau, rồi so với các sự kiện trên lịch Lumus. Mã sự kiện suy từ khoá của từng mục nên chạy song song không sinh bản trùng, và sự kiện không có dấu `lumus` thì không bị xoá. Nếu danh sách không đổi, app chỉ hỏi lại Google sau 15 phút. Khi Google Calendar đã kết nối, tác vụ nền cập nhật hạn mới vào `items.json` và đồng bộ ngay cả khi đóng cửa sổ. Khoá `google.lock` ngăn hai tiến trình ghi lên lịch cùng lúc. Nếu không đọc được dữ liệu nguồn, lượt đồng bộ tạm dừng trước khi gửi thay đổi.

Với Android, tạo client Android trong cùng dự án Google cho gói `io.lumus.android` và SHA-1 của chứng thư ký APK. Đăng ký riêng từng chữ ký debug và phát hành. Không đưa thông tin OAuth desktop vào APK. Kiểm tra bằng lịch thử và hai thiết bị trước khi phát hành.

## Kết nối AI (MCP)

[Xem các quyền](../../docs/mcp.png). Dữ liệu bạn cho phép đọc có thể được nhà cung cấp trợ lý xử lý. Chỉ bật quyền cần dùng. Kết nối này độc lập với Hỏi Lumus và Quét trên máy.

Mở Lumus bình thường và giữ cửa sổ đang chạy. Trong **Cài đặt → Kết nối AI (MCP)**, bật kết nối và chọn từng quyền. Mặc định mọi quyền đều tắt. Mỗi ứng dụng AI chạy dưới tài khoản máy tính của bạn có thể sử dụng các quyền này qua Lumus. Nhà cung cấp AI có thể xử lý dữ liệu trả về. Chỉ bật những quyền cần thiết.

Nút **Chép cấu hình** trên trang đó chép đoạn cấu hình đã điền sẵn đường dẫn tới bản Lumus đang chạy. Dán vào phần máy chủ MCP của ứng dụng AI (Claude Desktop: Settings → Developer → Edit Config) rồi khởi động lại ứng dụng AI. Nếu tự viết, máy chủ là kiểu stdio với đối số `--mcp`, như ví dụ Linux dưới đây. Trên Windows, chọn tệp Lumus.exe trong thư mục Programs/Lumus của LocalAppData. Trên macOS, dùng `/Applications/Lumus.app/Contents/MacOS/Lumus`.

```json
{
  "mcpServers": {
    "lumus": {
      "command": "/home/USERNAME/.local/bin/lumus",
      "args": ["--mcp"]
    }
  }
}
```

| Công cụ | Quyền |
| --- | --- |
| `list_assignments` | Liệt kê bài còn hạn trên các trang đang bật, kèm mã bài, môn, hạn và trạng thái gần nhất. |
| `get_assignment` | Đọc yêu cầu bằng mã `id` từ danh sách. |
| `prepare_submission` | Đề xuất nội dung `text` và tên tệp `files` cho bài có mã `id`. Bạn chọn tệp thật và xác nhận trong Lumus. |
| `list_schedule_notices` | Trả các buổi học hằng tuần từ lịch Portal của chương trình đang chọn và tối đa 30 tin diễn đàn gần đây, mỗi tin có `notice_id`. Liên kết trong nội dung bị ẩn. |
| `propose_schedule_change` | Ghi một đề xuất `code`, `kind` (`off`/`makeup`/`room`/`exam`), `date`, `quote` (và `start`/`end`, `room`, `lasting`, `notice_id`. Ca thi cần `start` và `label` như "Vấn đáp") vào hàng chờ `lesson-proposals.json`. Mã môn phải có trong thời khoá biểu. Đề xuất luôn chờ bạn xác nhận ở **Hôm nay**, không tự áp dụng. |

Chỉ mở một yêu cầu duyệt tại một thời điểm. Yêu cầu có hiệu lực 5 phút, tối đa 256 KiB. Trạng thái `pending` nghĩa là đang chờ bạn duyệt. Để tra cứu yêu cầu gần nhất trong cùng phiên, gọi `prepare_submission` chỉ với `request_id` đã nhận. Nếu kết quả là `unverified`, mở bài trên Courses để kiểm tra.

Tắt quyền trong Cài đặt để ngăn yêu cầu mới. Thao tác đã gửi tới trường không thể thu hồi bằng công tắc này. Khởi động lại kết nối trong ứng dụng AI nếu danh sách công cụ chưa cập nhật. Không dán mật khẩu hoặc mã đăng nhập vào cấu hình AI.

### Danh mục học vụ

[Quy trình cập nhật](../../.github/workflows/academic.yml) chạy mỗi ngày lúc 03 giờ 17 theo giờ Việt Nam hoặc khi chạy thủ công trên nhánh `main`. [Bộ thu thập](../../scripts/academic.py) đọc trang tuyển sinh, các trang khoa và kế hoạch năm học. Các liên kết chương trình đào tạo mới phải trả về dữ liệu PDF. Khi nguồn lỗi hoặc không rõ tài liệu thuộc khóa nào, quy trình giữ mục cũ. Chỉ khi có thay đổi và kiểm thử đọc dữ liệu thành công, quy trình mới đẩy [danh mục](src/academic.json) lên `main`. Cần cho phép GitHub Actions ghi tệp này trên nhánh chính.

Để đổi đường dẫn khi trang trường di chuyển, sửa trường `sources` trong danh mục. Các khóa gồm `exams`, `plans`, `curricula`, `fit_exams`, `fit_plans`, `fit_curricula` và `fit_timetable`. Ứng dụng chỉ nhận URL HTTPS cùng máy chủ gốc và cần cấu trúc trang tương thích. Khi khoa đổi cách đăng tài liệu, sửa bộ thu thập và chạy lại quy trình. Dùng `python3 -B -m unittest discover -s scripts -p test_academic.py` để kiểm tra ngoại tuyến và `python3 -B scripts/academic.py` để quét thật với curl, Poppler và Tesseract.
