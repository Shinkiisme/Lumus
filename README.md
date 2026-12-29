<p align="center">
  <img src="apps/desktop/assets/logo.svg" width="96" height="96" alt="Logo Lumus">
</p>

<h1 align="center">Lumus</h1>

<p align="center">
  <a href="https://lumus-app.vercel.app">Lumus</a> dành cho sinh viên HCMUS.<br>
  Deadline, lịch thi và tin trường HCMUS trong một cửa sổ.<br>
  Nhắc đúng lúc, nộp bài ngay trong ứng dụng, và để trợ lý AI giúp bạn chuẩn bị mà vẫn do bạn quyết định.
</p>

<p align="center">
  <a href="https://github.com/Shinkiisme/Lumus/releases/latest"><img src="https://img.shields.io/github/v/release/Shinkiisme/Lumus?color=1d5fbf&label=b%E1%BA%A3n%20m%E1%BB%9Bi%20nh%E1%BA%A5t" alt="Bản mới nhất"></a>
  <a href="https://github.com/Shinkiisme/Lumus/actions/workflows/linux.yml"><img src="https://img.shields.io/github/actions/workflow/status/Shinkiisme/Lumus/linux.yml?branch=main&label=Linux&color=1d5fbf" alt="Trạng thái build Linux"></a>
  <a href="https://github.com/Shinkiisme/Lumus/actions/workflows/windows.yml"><img src="https://img.shields.io/github/actions/workflow/status/Shinkiisme/Lumus/windows.yml?branch=main&label=Windows&color=1d5fbf" alt="Trạng thái build Windows"></a>
  <a href="https://github.com/Shinkiisme/Lumus/actions/workflows/macos.yml"><img src="https://img.shields.io/github/actions/workflow/status/Shinkiisme/Lumus/macos.yml?branch=main&label=macOS&color=1d5fbf" alt="Trạng thái build macOS"></a>
  <a href="https://github.com/Shinkiisme/Lumus/actions/workflows/android.yml"><img src="https://img.shields.io/github/actions/workflow/status/Shinkiisme/Lumus/android.yml?branch=main&label=Android&color=1d5fbf" alt="Trạng thái build Android"></a>
  <img src="https://img.shields.io/badge/Rust-2024-1d5fbf?logo=rust&logoColor=white" alt="Rust 2024">
  <img src="https://img.shields.io/badge/GUI-Iced-1d5fbf" alt="Iced">
</p>

<p align="center">
  <a href="#tải-về"><b>Tải về</b></a> |
  <a href="https://lumus-app.vercel.app/#demo">Xem demo 1 phút</a> |
  <a href="#cập-nhật-lumus">Cập nhật</a> |
  <a href="#tính-năng">Tính năng</a> |
  <a href="#bắt-đầu">Bắt đầu</a> |
  <a href="#nộp-bài">Nộp bài</a> |
  <a href="#kết-nối-ai-mcp">Kết nối AI</a> |
  <a href="#quyền-riêng-tư-và-dữ-liệu">Quyền riêng tư</a>
</p>

<p align="center">
  <img src="docs/today.png" alt="Trang Hôm nay: việc cần làm trong ngày, thay đổi lịch, thông báo cần chú ý và thời khoá biểu tuần theo giờ (dữ liệu mẫu)">
</p>

Lumus tổng hợp bài tập từ [FIT](https://courses.fit.hcmus.edu.vn), [HCMUS](https://courses.hcmus.edu.vn) và [CTĐA](https://courses.ctda.hcmus.edu.vn). Ảnh minh họa dùng dữ liệu mẫu và hồ sơ thử nghiệm.

## Tải về

Từ phiên bản 0.6.1, ứng dụng dùng tên Lumus cho tệp chạy, thư mục dữ liệu và tác vụ nhắc nền. Đóng bản cũ trước khi cập nhật. Lần chạy đầu tự chuyển dữ liệu nếu chưa có thư mục mới. Nếu đã cấu hình MCP, hãy chép lại đường dẫn từ Cài đặt. Kiểm tra quyền thông báo của Lumus sau khi nâng cấp.

| Hệ điều hành | Tệp | Cần |
|---|---|---|
| **Windows 10/11 64-bit** | [Lumus-Setup.exe](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-Setup.exe) | Không cần quyền quản trị |
| **macOS 12+ (chip Apple)** | Lệnh Terminal bên dưới (nên dùng), hoặc [Lumus-macOS.dmg](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-macOS.dmg) | Máy Mac M1 trở lên |
| **Linux x86_64, có Flatpak** | [Lumus.flatpakref](https://shinkiisme.github.io/Lumus/Lumus.flatpakref) | Mọi bản Linux có Flatpak (Fedora, Mint, Pop!_OS…); kèm sẵn Portal, đọc PDF và nhận dạng chữ |
| **Linux x86_64, không Flatpak** | Lệnh cài bên dưới, hoặc [Lumus-Linux-x86_64.tar.gz](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-Linux-x86_64.tar.gz) | glibc 2.35+ (Ubuntu 22.04, Debian 12, Fedora 39, Arch). Portal cần WebKitGTK 4.1, đọc PDF cần Poppler, ảnh scan cần Tesseract |
| **Android 8.0+** | [lumus-android-0.9.1-arm64-v8a.apk](https://github.com/Shinkiisme/Lumus/releases/download/android-v0.9.1/lumus-android-0.9.1-arm64-v8a.apk) | Điện thoại 64-bit ARM ([bản x86_64 trên Releases](https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.9.1)) |

**Windows:** chạy bộ cài. Bản dựng từ mã nguồn hiện tại đã kèm Tesseract, Poppler và mô hình nhận dạng tiếng Việt. Bạn chỉ cần tệp `Lumus-Setup.exe` để đọc PDF và dùng OCR ngoại tuyến sau khi tải tài liệu. Bộ cài chưa được ký số, nếu SmartScreen chặn thì chọn **More info → Run anyway**.

**macOS:** nên cài bằng lệnh để macOS không chặn. Mở Terminal (bấm ⌘ Space, gõ Terminal) và chạy

```sh
curl -fsSL https://raw.githubusercontent.com/Shinkiisme/Lumus/main/install-macos.sh | sh
```

Script tải bản mới nhất, chép Lumus vào `/Applications` (hoặc `~/Applications` nếu không có quyền ghi) rồi mở ứng dụng. Chạy lại để cập nhật. Cũng có thể tải `Lumus-macOS.dmg` rồi kéo Lumus vào Applications, nhưng ứng dụng chỉ ký ad-hoc, chưa qua Apple, nên khi mở bản tải bằng trình duyệt lần đầu, macOS sẽ chặn. Lúc đó vào **Cài đặt hệ thống → Quyền riêng tư & Bảo mật** và chọn **Vẫn mở**. Lần đầu mở, macOS hỏi quyền gửi thông báo. Sau mỗi lần cập nhật, Keychain có thể hỏi lại quyền đọc mã đăng nhập, hãy chọn **Luôn cho phép**. PDF có lớp chữ được đọc bằng PDFKit, bản scan được đọc bằng nhận dạng chữ có sẵn của macOS, nên không cần cài thêm gì. Nếu macOS của bạn chưa nhận dạng được chữ tiếng Việt, bạn vẫn có thể tự nhập hạn.

**Linux:**

```sh
curl -fsSL https://raw.githubusercontent.com/Shinkiisme/Lumus/main/install.sh | sh
```

Hoặc dùng Flatpak, chạy được trên mọi bản Linux, kèm sẵn WebKitGTK, Poppler và Tesseract (tiếng Việt, tiếng Anh): chạy `flatpak install --user https://shinkiisme.github.io/Lumus/Lumus.flatpakref`. Nếu đã cài tệp rời, xem [cách chuyển sang kho Lumus](apps/desktop/flatpak/README.md).

Chạy ở thư mục nào cũng được. Script tải bản mới nhất, chép ứng dụng vào `~/.local/bin`, tạo biểu tượng trong menu và bật nhắc deadline. Chạy lại để cập nhật. Máy không cần cài thêm gói nào: đăng nhập dùng Secret Service qua D-Bus (không có thì lưu trong tệp riêng của bạn), thông báo gửi thẳng qua D-Bus, nhắc hạn dùng systemd timer hoặc mục tự khởi động nếu máy không có systemd. Cửa sổ Portal cần WebKitGTK 4.1, còn đọc PDF và bản scan trong tin trường cần Poppler và Tesseract. Thiếu WebKitGTK thì chỉ cửa sổ Portal bị tắt, script in một lệnh cài cho Arch, Fedora, Ubuntu và Debian; thiếu Poppler hoặc Tesseract thì app vẫn chạy. Nếu đã tải `Lumus-Linux-x86_64.tar.gz` bằng trình duyệt, giải nén rồi chạy `install.sh` trong thư mục vừa giải nén.

**Android:** tải `lumus-android-0.9.1-arm64-v8a.apk` (cho đa số điện thoại) hoặc `lumus-android-0.9.1-x86_64.apk` (cho trình giả lập/máy x86_64) từ [Releases](https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.9.1) rồi mở tệp để cài. Bản phát hành chưa lên Google Play nên lần đầu cần bật cho phép cài ứng dụng từ nguồn này. Nếu máy đang cài bản debug thử nghiệm, hãy gỡ bản cũ trước vì khác chữ ký.

<details>
<summary><b>Build từ mã nguồn (Linux)</b></summary>

Cần thêm Rust stable, GIO và WebKitGTK 4.1 (gói phát triển) để dựng cả cửa sổ Portal.

```sh
git clone https://github.com/Shinkiisme/Lumus
cd Lumus
./install.sh
```

Bản này được tối ưu riêng cho CPU của máy đang cài, nên đừng chép sang máy khác. Cập nhật bằng `git pull` rồi chạy lại `./install.sh`.

</details>

### Cập nhật Lumus

Chấm xanh trên biểu tượng **Cài đặt** báo có bản mới. Mở **Cài đặt → Cập nhật** để xem phiên bản. Bạn cũng có thể bấm **Kiểm tra ngay** và xem kết quả ở cùng vị trí, kể cả khi đã tắt **Tự kiểm tra bản mới**.

| Thiết bị | Khi có bản mới |
| --- | --- |
| Windows x64, Linux x86_64 (tar.gz), macOS (chip Apple) | Bấm **Cập nhật**. Lumus tải bản mới, kiểm tra SHA-256, cài đè và mở lại. Trên Mac, đặt `Lumus.app` trong `/Applications` hoặc `~/Applications` và bảo đảm bạn có quyền ghi. |
| Linux (Flatpak) | Bấm **Cập nhật** để cài từ [kho Lumus](apps/desktop/flatpak/README.md), sau đó đóng và mở lại ứng dụng. |
| Android | Chạm **Cập nhật ngay**. Lumus tải APK phù hợp, kiểm tra SHA-256 và mở trình cài đặt. Nếu Android yêu cầu quyền cài ứng dụng, hãy cấp quyền rồi quay lại Lumus để xác nhận. |

Nếu chỉ thấy **Mở trang tải**, chọn bản phù hợp rồi cài đè. [Xem vị trí Cập nhật trên máy tính](docs/settings.png) · [Mở Cài đặt trên Android](docs/android-settings.png)

**Khi cập nhật thủ công**, đóng Lumus rồi cài đè để giữ dữ liệu. Không bấm **Gỡ Lumus** trước khi cập nhật. Khi mở, ứng dụng kiểm tra tác vụ nhắc hạn và dọn các tệp CourseFlow trùng đường dẫn và nội dung với hồ sơ Lumus. Các tệp riêng và tệp khác nội dung vẫn được giữ. Nếu ứng dụng báo chưa dọn xong, hãy kiểm tra quyền truy cập và mở lại.

**Gỡ cài đặt** — Vào **Cài đặt → Gỡ Lumus…** rồi xác nhận. Lumus xoá ứng dụng, tác vụ nền, thông tin đăng nhập, thiết lập, tài liệu và dữ liệu cục bộ của Lumus và CourseFlow cho người dùng hiện tại. Trên bản Flatpak, gỡ trong trình quản lý ứng dụng hoặc chạy `flatpak uninstall --delete-data io.github.Shinkiisme.Lumus`. Gỡ qua **Cài đặt → Ứng dụng** trên Windows cũng xoá dữ liệu. Trên macOS, nút gỡ trong ứng dụng xoá vĩnh viễn Lumus.app. Bài đã nộp trên Courses, lịch trên Google và tệp bạn tự lưu ngoài thư mục ứng dụng vẫn còn. Chế độ xem trước không xoá gì.

## Tính năng

| | |
|---|---|
| ☀️ **Hôm nay** | Trang mở đầu: tách rõ **Hôm nay**, **Ngày mai** và **Sắp tới** (`2–14` ngày kèm ca thi gần nhất và nút **Xem tất cả**). Hiện bài quá hạn, bản nháp, buổi học còn lại (buổi đã xong tự ẩn), ca thi hôm nay/ngày mai, thông báo chưa đọc, và lịch học ngày mai mỗi khi hôm nay không còn tiết. Việc chưa hoàn thành vẫn hiện sau khi quá hạn đến 5 giờ sáng hôm sau. |
| 🗓️ **Lịch tuần và tháng** | Lịch bên cạnh chuyển giữa **Tuần** (thời khoá biểu theo giờ, ca thi và deadline cùng một chỗ) và **Tháng**. Nút phóng to mở lịch lớn giữa màn hình: hàng **Hạn** thu gọn mỗi mục thành 1 dòng (tối đa 2 dòng/cột khi thu gọn, có tooltip tên đầy đủ và nút mở rộng/thu gọn) để giữ trọn lưới giờ cả ngày (`07:00–17:00`, tự mở rộng khi có lớp tối), vạch đỏ chỉ giờ hiện tại, bấm deadline để mở bài (đóng bài thì quay lại lịch lớn). Lịch tháng lớn ghi cả ca thi, deadline và các buổi học trong ngày. Vạch ngang xanh dương chỉ buổi học, hình thoi cam chỉ deadline, ô vuông đỏ chỉ ca thi và vạch đứng xanh lá chỉ việc riêng. Ngày có nhiều loại sự kiện hiện đủ ký hiệu. Buổi đã báo nghỉ không được tính là buổi học. |
| ✅ **[Đã xong](#đã-xong)** | Đánh dấu bài đã làm, việc cá nhân hoặc một buổi học để ẩn và ngừng nhắc. Bạn có thể hoàn tác ngay trên thiết bị. |
| 🗓️ **Deadline** | Xếp bài theo ngày hoặc theo môn, lọc theo trạng thái hay lịch tháng và tìm không dấu. Mở **Đã xong** để xem các bài đã nộp còn trong danh sách. |
| 📤 **Nộp bài** | Chọn tệp hoặc nhập văn bản, xem lại rồi xác nhận gửi lên Courses. Có lưu nháp khi bài cho phép. Hỗ trợ bài FIT chọn cá nhân/nhóm và cam kết trực tiếp sau khi đăng nhập phiên web Courses trong cửa sổ tích hợp (vẫn có nút mở trình duyệt khi cần). |
| 💬 **Hỏi Lumus và Quét** | [Tra cứu trên máy](#hỏi-lumus-và-quét-trên-thiết-bị), hỏi tiếp và đọc thông báo từ ảnh. |
| 🤖 **Kết nối AI** | Cho trợ lý đọc các bài còn hạn hoặc chuẩn bị nội dung qua MCP. Bạn duyệt trong Lumus. Mặc định tắt. |
| 🏫 **Portal HCMUS** | Nếu muốn xem lịch học, mỗi học kỳ bấm **Cài đặt → Đồng bộ → Lấy từ Portal** một lần, đăng nhập Portal trong cửa sổ riêng (tự giải CAPTCHA). Buổi học hiện ở **Hôm nay** và lịch tuần/tháng. Nếu Portal có ca thi cá nhân, Lumus ưu tiên ca đó khi ghép lịch. Với **Chương trình Đề án khoa CNTT**, Lumus lấy môn và giờ từ Portal CTĐA, đối chiếu PDF của khoa để bổ sung phòng và ngày học. |
| **Thay đổi lịch** | Tin diễn đàn và tin trường báo nghỉ học, học bù hay đổi phòng được đọc trên máy, còn lịch vấn đáp, seminar hay thi riêng giảng viên đăng trên diễn đàn thành ca thi trong **Lịch thi**: tin rõ ràng tự cập nhật lịch (có **Hoàn tác**), tin chưa chắc chờ bạn xác nhận. Việc tạo từ **Nhắc tôi về tin này** cũng tự dời hạn khi trường đăng tin gia hạn hay điều chỉnh. Bật tắt từng phần trong **Thông báo → Tuỳ chỉnh → Thay đổi lịch**. |
| 📚 **[Môn học](#môn-học-và-tài-liệu)** | Chọn học kỳ và năm học, tìm môn theo tên hoặc mã, xem liên hệ giảng viên và tải từng tài liệu để mở ngoại tuyến. |
| 📆 **Google Calendar** | Trong **Cài đặt → Google Calendar**, chọn trước từng nhóm **Lịch học**, **Lịch thi**, **Hạn nộp**, **Việc riêng** rồi bấm **Kết nối** để đồng bộ hai chiều. Lumus tự nhận diện và ghi đè lịch Lumus/CourseFlow cũ thay vì tạo mới, hỗ trợ xoá nhanh lịch cũ trùng. Buổi học có màu riêng theo môn. Xem [cách kết nối và đọc màu lịch](#đồng-bộ-google-calendar). |
| 📅 **Lịch thi** | Bạn có thể xem lịch thi công khai trên [trang Khảo thí HCMUS](https://ktdbcl.hcmus.edu.vn/index.php/cong-tac-kh-o-thi/l-ch-thi-h-c-ky) (và bảng lịch thi chi tiết kèm phòng thi trên [ctda.hcmus.edu.vn](https://www.ctda.hcmus.edu.vn/vi/) cho Chương trình Đề án CNTT) mà không cần đăng nhập. Khi bạn kết nối Courses, Lumus đối chiếu môn và lớp của bạn với lịch trường để tìm ca thi. Môn chưa khớp lớp thì chọn ca thi, nhập giờ thi riêng (`hh:mm dd/mm/yyyy`, app tự thêm dấu) hoặc chọn **Không thi**. Khi đổi lớp, ca app tự khớp ban đầu được đánh dấu, và **Về ca tự khớp** bỏ lựa chọn đã sửa. **Xem lịch thi gốc** mở thông báo của đợt thi hoặc danh sách thông báo nếu chưa xác định được đợt thi. **Kế hoạch năm học** mở PDF đã tải về máy theo chương trình đại trà hoặc đề án. |
| 📰 **Tin trường** | Đọc tin từ HCMUS, CTSV, Khảo thí, trang web 10 khoa và `ctda.hcmus.edu.vn` (tự bỏ qua bài tiếng Anh, tin sau đại học và các hệ đào tạo khác như từ xa, vừa làm vừa học, văn bằng 2). Tải luồng tin kiểu cursor cuộn vô hạn, lọc theo chủ đề, tìm không dấu theo tiêu đề, nội dung và tên tệp đính kèm, rồi mở bài gốc trong trình duyệt. **Dành cho bạn** ẩn tin của khoa, chương trình hay khóa khác (khóa lấy từ mã số sinh viên trên Courses), ví dụ tin tốt nghiệp khi bạn chưa tới năm cuối (lúc đó chủ đề **Tốt nghiệp** cũng được ẩn). |
| 🔔 **Nhắc hạn** | Chọn nhiều mốc nhắc trước hạn nộp và giờ thi. Nhận tin khi có bài mới, đổi hạn hoặc đổi lịch thi. Bấm vào thông báo để mở đúng mục đó. |
| 📌 **Ghim và xoá thông báo** | Giữ thông báo quan trọng trong mục **Đã ghim**, kể cả khi nó đã rời khỏi danh sách gần đây. Xoá riêng từng thông báo khỏi **Gần đây** bằng biểu tượng thùng rác. |
| 🔄 **Tự làm mới** | Khi cửa sổ đang mở, danh sách bài tự cập nhật sau 5, 10, 15, 30 hoặc 60 phút (chọn trong **Cài đặt → Đồng bộ**, mặc định 5). Tác vụ nhắc hạn nền cũng theo chu kỳ này. |
| 💬 **Diễn đàn** | Báo chủ đề mới của các môn. |
| 🌙 **Hạn lúc nửa đêm** | Ghi rõ thuộc đêm nào, ví dụ 00:00 Thứ Hai là “tức 24:00 Chủ nhật”. |
| 🎛️ **Theo khoa** | Chọn khoa, ngành và chương trình học trong **Cài đặt** (khoa hoặc ngành chỉ có một lựa chọn được điền tự động). Dòng **Chương trình đào tạo** mở PDF đã lưu trên máy khi đã chọn ngành và xác định được khoá nhập học từ Courses. |
| 🎨 **Sáng và tối** | Đổi giao diện với vòng tròn lan ra từ nút bấm. Giao diện sáng được tăng độ tương phản để chữ dễ đọc trên nền trắng. |
| 🔤 **Cỡ chữ** | Chỉnh nhanh 4 mức **90% · 100% · 110% · 125%** trong **Cài đặt** (bản máy tính thu phóng đồng bộ kèm phím tắt **Ctrl/Cmd + / - / 0**, bản Android nhân theo cỡ chữ hệ thống). Trên máy tính, mức bạn chọn là mức tối đa: khi thu nhỏ cửa sổ, Lumus tự giảm cỡ chữ vừa đủ để không tràn bố cục (thấp nhất 90%) và trở lại khi mở rộng, không đổi lựa chọn trong Cài đặt. |
| 📋 **Chép chữ** | Bôi đen nội dung thông báo hoặc mô tả bài tập rồi bấm Ctrl+C (⌘C trên macOS) để chép. |
| 💡 **Góp ý** | Gửi góp ý hoặc báo lỗi ngay trong app, không cần tài khoản. |

![Trang Deadline: bài sắp đến hạn xếp theo ngày, lịch tháng và bộ lọc trạng thái (dữ liệu mẫu)](docs/home-light.png)

![Lịch lớn theo tuần: buổi học theo giờ, ca thi giữa tuần và hàng Hạn ghi từng deadline (dữ liệu mẫu)](docs/planner.png)

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/faculty.png" alt="Danh sách chọn khoa"></td>
    <td width="50%" valign="top"><img src="docs/detail.png" alt="Chi tiết bài với hạn nộp, tài liệu và nút Nộp bài"></td>
  </tr>
  <tr>
    <td align="center">Chọn khoa trong Cài đặt</td>
    <td align="center">Chi tiết bài: hạn, tài liệu và nút Nộp bài</td>
  </tr>
</table>

## Android

Bản Android hiện phát hành tại [android-v0.9.1](https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.9.1), dùng chung lõi Rust với bản máy tính. Ứng dụng nhớ tab chính gần nhất. Khi mở từ thông báo, Lumus ưu tiên nội dung của thông báo đó.

Xem thêm [Đã xong](docs/android-done.png), [Thông báo](docs/android-inbox.png) và [Cài đặt](docs/android-settings.png).

<table>
  <tr>
    <td width="20%" valign="top"><img src="docs/android-today.png" alt="Trang Hôm nay trên Android (dữ liệu mẫu)"></td>
    <td width="20%" valign="top"><img src="docs/android-week.png" alt="Lịch tuần gọn trong một màn hình trên Android (dữ liệu mẫu)"></td>
    <td width="20%" valign="top"><img src="docs/android-deadline.png" alt="Trang Deadline trên Android (dữ liệu mẫu)"></td>
    <td width="20%" valign="top"><img src="docs/android-exams.png" alt="Trang Lịch thi trên Android (dữ liệu mẫu)"></td>
    <td width="20%" valign="top"><img src="docs/android-subjects.png" alt="Trang Môn học trên Android (dữ liệu mẫu)"></td>
  </tr>
  <tr>
    <td align="center">Hôm nay</td>
    <td align="center">Lịch tuần</td>
    <td align="center">Deadline</td>
    <td align="center">Lịch thi</td>
    <td align="center">Môn học</td>
  </tr>
</table>

- **Hôm nay → Lịch** hiển thị tuần theo giờ trong trọn một màn hình không cuộn (7 cột T2–CN, mỗi môn một màu riêng và tự rút gọn tên môn, chạm buổi học hoặc ô ngày để mở bảng chi tiết trong ngày) hoặc tháng. Portal chỉ cần để lấy thời khoá biểu và bổ sung ca thi cá nhân. Riêng CTĐA khoa CNTT lấy lịch học từ Portal CTĐA và vẫn có nút **TKB (PDF)**. Lịch thi công khai của trường (cùng lịch thi chi tiết trên CTĐA) xem được mà không cần Portal. Kết nối Courses để khớp lớp.
- **Deadline, Môn học, Lịch thi và Tin trường** dùng danh sách có mờ dần hai đầu khi cuộn. Deadline có tìm kiếm không dấu, nhóm theo ngày hoặc môn và lọc theo trạng thái. **Tin trường** tải cuốn chiếu bài đầu tiên rồi nạp thêm khi cuộn gần cuối. Trong chi tiết môn, chọn **Đánh dấu đã kết thúc** để ẩn buổi học và học bù từ hôm nay khi khớp mã môn và học kỳ. **Mở lại môn** khôi phục các buổi này.
- Mở **Kế hoạch năm học** từ Lịch thi, **Chương trình đào tạo** từ Môn học hoặc **TKB (PDF)** (với CTĐA) từ Cài đặt/Hôm nay/Lịch. Sau lần tải thành công, PDF có thể mở từ bản lưu trên máy. Tài liệu môn học có thanh tiến độ khi tải.
- **Hôm nay** luôn tách rõ **Hôm nay**, **Ngày mai** và **Sắp tới** (deadline và ca thi gần nhất trong `2–14` ngày; ngày trống hạn trong 7 ngày giữ tiêu đề **Làm trước cho tuần này**), đồng thời hiện lịch học ngày mai mỗi khi hôm nay hết tiết. Giao diện sáng đã tăng độ tương phản và tự co giãn gọn trên màn hình rộng / máy tính bảng.
- **Đăng nhập Courses** đóng ngay màn hình đăng nhập khi nhận phiên, lưu tạm mã hoá bằng Android Keystore và hoàn tất xác thực + đồng bộ đầu tiên ở nền qua `WorkManager`. Trong **Cài đặt → Tuỳ chọn**, bạn có thể chỉnh **Cỡ chữ** 4 mức (`90% · 100% · 110% · 125%`) nhân theo cỡ chữ hệ thống.
- Trong **Hôm nay** và **Deadline**, chạm vòng tròn dưới giờ để đánh dấu hoàn thành. Mở **Đã xong** rồi chạm mũi tên bên phải để hoàn tác. [Xem cách phân biệt bài tự đánh dấu với bài đã nộp](#đã-xong).
- **Deadline** hiển thị số lượng theo trạng thái **Chưa nộp** (hoặc **Cần làm** khi có việc riêng), **Bản nháp**, **Đã xong** và **Cần kiểm tra**. Chạm lại bộ lọc để bỏ chọn.
- Hạn từ 00:00 đến 04:59 có dòng chú thích thuộc đêm hôm trước, giống bản máy tính.
- Chạm **chuông** để xem loại tin, tiêu đề và giờ nhận. Mở tin để đọc nội dung, ghim, đánh dấu chưa đọc hoặc xoá. **Hôm nay** chỉ hiện tin gần đây chưa đọc.
- **Cài đặt thông báo → Thay đổi lịch** cho phép theo dõi nghỉ học, học bù, đổi phòng, ca thi riêng và gia hạn việc tạo từ tin trường. Trên Hôm nay, chọn **Xem nguồn** để kiểm tra thông tin, **Áp dụng** hoặc **Bỏ qua** đề xuất. Có thể **Hoàn tác** khi lịch đã cập nhật. Nếu hạn đã được sửa bằng tay, Lumus giữ nguyên hạn đó khi hoàn tác.
- Trong chi tiết deadline, chọn **Nộp bài** để nhập nội dung, chọn tệp, xem lại rồi **Lưu nháp** (khi bài cho phép) hoặc nộp chính thức, dùng cùng kiểm tra và xác nhận như bản desktop. Bài FIT `fitnhom` (chọn cá nhân/nhóm) và cam kết nộp bài cũng thao tác ngay trong app sau khi đăng nhập phiên web Courses trong cửa sổ WebView tích hợp (hoặc dùng lại phiên còn hiệu lực); biểu mẫu tuỳ biến chưa hỗ trợ vẫn mở bằng **Mở trên Courses**.
- Mở **Cài đặt → Cập nhật** ở đầu trang để [kiểm tra phiên bản và cài bản mới](#cập-nhật-lumus).
- Trong **Cài đặt → Góp ý và báo lỗi**, bấm **Gửi** để gửi ghi chú, cách liên hệ tuỳ chọn, phiên bản và thông tin hệ thống qua Google Forms. Với kết quả chưa đúng, bạn có thể chọn lý do ngay dưới kết quả và xem lại trước khi gửi.
- **Cài đặt → Tài khoản và dữ liệu** có **Đăng xuất tất cả** (giữ tài liệu, việc cá nhân và tin đã lưu) và **Đăng xuất và xoá dữ liệu trên máy**. Lệnh sau xoá phiên Courses và Google, tài liệu đã tải, PDF của trường, bộ nhớ đệm OCR, thông báo, việc cá nhân và thiết lập học tập, rồi đưa ứng dụng về màn hình thiết lập. Lịch trên Google và bài trên Courses vẫn còn. **Tài liệu đã tải** nằm trong trang này, liệt kê dung lượng theo môn với **Xoá tất cả** cạnh từng môn để không làm loãng phần Cài đặt chính.
- Sau hai màn giới thiệu, **Bắt đầu thiết lập** mở hướng dẫn từng bước 12 bước theo đúng thứ tự trên màn hình: màn hình tối đi và Lumus lần lượt tô sáng 5 tab dưới cùng (**Hôm nay**, **Deadline**, **Môn học**, **Lịch thi**, **Tin trường**), nút **Hộp thông báo**, **Cài đặt**, rồi các mục **Hồ sơ học tập**, **Courses**, **Google Calendar**, **Portal & thời khoá biểu** và **Thông báo** trong Cài đặt. Mục nào không có trên màn hình được tự bỏ qua khỏi tổng số bước. **Thử dữ liệu mẫu** (ở màn giới thiệu và **Cài đặt → Trợ giúp**) hiện deadline, buổi học, ca thi, tin và môn mẫu cố định kèm thanh **Đang xem dữ liệu mẫu**; chế độ này không ghi dữ liệu, không dùng mạng, không nhắc, không đồng bộ Google Calendar và không nộp bài. **Thoát** quay về dữ liệu thật như cũ. **Cài đặt → Trợ giúp → Hướng dẫn từng bước** chạy lại hướng dẫn.
- Lần đầu mở, hai màn giới thiệu hiện trước bước chọn khoa. **Cài đặt → Trợ giúp** có **Hướng dẫn sử dụng** (mỗi bài có nút mở đúng tab hoặc màn hình), **Quyền riêng tư và dữ liệu** và **Xem lại giới thiệu**.

## Bắt đầu

Sau hai màn giới thiệu, bấm **Bắt đầu thiết lập**. Lumus sẽ tô sáng từng vùng cần thao tác. Bạn có thể **Thử dữ liệu mẫu** trước khi đăng nhập hoặc **Bỏ qua hướng dẫn**. Để làm lại, mở **Cài đặt → Hướng dẫn sử dụng → Hướng dẫn từng bước**. Nút **Xem lại giới thiệu** chỉ phát lại hai màn đầu.

<p align="center"><img src="docs/welcome.png" width="720" alt="Màn giới thiệu với ví dụ thông tin học tập và nút Bắt đầu thiết lập"></p>

1. **Chọn khoa.** Mở **Cài đặt** (bánh răng góc trên bên phải) và chọn khoa. Khoa Công nghệ Thông tin chọn thêm **chương trình học**.
2. **Kết nối Courses.** Bấm **Kết nối** bên cạnh trang Courses bạn học. Trình duyệt mở trang đăng nhập của trường (hỗ trợ cả Google / Microsoft SSO). Đăng nhập xong, khi trình duyệt hỏi có mở Lumus không, chọn **Mở** — trên máy tính Lumus tự quay lại phía trước, lọc các môn đang học và đồng bộ song song kèm trạng thái từng trang. Bật hoặc tắt từng trang trong **Cài đặt → Đồng bộ**.
3. **Lấy thời khoá biểu (tuỳ chọn).** Mỗi học kỳ, bấm **Lấy từ Portal** trong **Cài đặt → Đồng bộ** một lần rồi đăng nhập Portal HCMUS trong cửa sổ hiện ra. Cửa sổ tự ẩn khi xong. Bạn có thể bỏ qua bước này và vẫn xem lịch thi công khai. Với CTĐA khoa CNTT, kiểm tra học kỳ rồi bấm **Lấy lịch**. Lumus chọn sẵn kỳ theo ngày trên PDF của chương trình nếu có. Nếu thiếu PDF đúng kỳ, nhập ngày học theo thông báo của khoa. Phòng chưa khớp sẽ để trống.
4. **Đồng bộ Google Calendar nếu muốn.** Chọn ít nhất một mục rồi bấm **Kết nối**, hoặc chọn **Để sau**.
5. **Thử các trang.** Bấm **Môn học** để tìm tài liệu. Chuyển sang **Lịch thi** để xem ca thi và kế hoạch năm học.
6. **Chọn cách nhắc.** Bấm biểu tượng chuông rồi **Tuỳ chỉnh** để chọn **Tối giản**, **Cân bằng** (mặc định) hoặc **Đầy đủ**. Bấm tên nguồn có mũi tên để chỉnh chi tiết. Lựa chọn được lưu tự động.

Mọi khoa đều dùng HCMUS. Khoa Công nghệ Thông tin dùng thêm FIT cho Chính quy đại trà và Cử nhân tài năng, hoặc CTĐA cho các chương trình còn lại. Tra cứu từng tính năng trong **Cài đặt → Hướng dẫn sử dụng**.

### Tra cứu hướng dẫn

Trong **Cài đặt → Hướng dẫn sử dụng**, chọn một trong 12 chủ đề. Mở **Hỏi Lumus và deadline** để xem cách hỏi tiếp, quét thông báo và quản lý bài. Trên cửa sổ rộng, chọn mục ở cột trái để đọc ở cột phải. Bạn có thể cuộn từng cột riêng. Ví dụ, cuối bài **Tìm môn và tải tài liệu**, bấm **Mở Môn học** để đến thẳng danh sách môn.

![Danh sách chủ đề bên trái và nội dung hướng dẫn bên phải](docs/guide.png)

Khi thu hẹp cửa sổ, bấm tên mục để mở bài. Cuộn bài dài ngay dưới thanh tiêu đề. Bấm nút quay lại ở đầu trang hoặc nhấn **Esc** để trở về vị trí cũ trong danh sách. Bấm lần nữa để về **Cài đặt**. Mục **Quyền riêng tư và dữ liệu** cũng dùng cách điều hướng này.

| Danh sách trên cửa sổ nhỏ | Đọc một bài dài |
| --- | --- |
| ![Các nhóm hướng dẫn trong cửa sổ hẹp](docs/guide-compact.png) | ![Bài hướng dẫn trên cửa sổ hẹp với nút quay lại cố định](docs/guide-article.png) |

### Đã xong

Trong **Hôm nay** hoặc **Deadline**, chọn vòng tròn trước giờ trên máy tính hoặc dưới giờ trên Android. Mục đó tự ẩn và ngừng nhắc. Với lịch học, thao tác chỉ áp dụng cho buổi đã chọn.

**Đánh dấu trong Lumus không gửi bài lên Courses.** Mở **Đã xong** để kiểm tra trạng thái.

| Trạng thái | Ý nghĩa |
| --- | --- |
| **Bạn đã đánh dấu** | Lumus lưu lựa chọn trên thiết bị. Nếu vẫn cần nộp bài, mở chi tiết và chọn **Nộp bài**. |
| **Đã nộp trên Courses** | Courses đã xác nhận. Lumus không hiện nút hoàn tác cho bài này. |
| **Việc cá nhân** hoặc **Buổi học** | Bấm **Hoàn tác** trên máy tính hoặc chạm mũi tên trên Android để bỏ dấu hoàn thành. Bạn cũng có thể hoàn tác bài tự đánh dấu. |

![Danh sách Đã xong trên máy tính với trạng thái và nút Hoàn tác](docs/done.png)

### Thông báo

Hai tin cùng tên có thể là **Nhắc hạn nộp** và **Diễn đàn**. Nhìn nhãn phía trên tiêu đề để biết loại tin và nguồn nếu có. Chấm xanh bên cạnh giờ nhận báo tin chưa đọc. Mở tin để đọc toàn bộ nội dung.

| Tuỳ chỉnh thông báo | Thông báo gần đây |
| --- | --- |
| ![Năm nguồn thông báo và giờ yên lặng](docs/notifications.png) | ![Ghim, xoá và đánh dấu đã đọc](docs/inbox.png) |

Lumus kiểm tra Courses khi máy đang bật và bạn đã đăng nhập (systemd timer trên Linux, Task Scheduler trên Windows, LaunchAgent trên macOS). Tác vụ nền thức dậy mỗi 5 phút, nhưng chỉ hỏi Courses khi đủ chu kỳ bạn chọn trong **Cài đặt → Đồng bộ → Tự làm mới mỗi (phút)**. Thanh đồng bộ cho biết lần cập nhật danh sách và lần nhắc hạn nền chạy xong gần nhất. Xem thêm cách [tuỳ chỉnh thông báo](apps/desktop/README.md#tuỳ-chỉnh-thông-báo).

### Phím tắt

| Phím | Việc |
|---|---|
| **Ctrl+1 / 2 / 3 / 4 / 5** | Mở Hôm nay, Deadline, Môn học, Lịch thi, Tin trường |
| **Ctrl+,** | Mở Cài đặt |
| **Ctrl+K / Ctrl+F / /** | Tìm theo tên bài hoặc môn, gõ không dấu cũng được |
| **Ctrl++ / Ctrl+- / Ctrl+0** | Phóng to, thu nhỏ hoặc đưa cỡ chữ về 100% |
| **Esc** | Quay lại từ bài hướng dẫn, đóng chi tiết, lịch lớn, Cài đặt hoặc xoá tìm kiếm |
| **Ctrl+O** | Chọn tệp khi nộp bài |
| **Ctrl+L** | Nhập nội dung bài nộp |
| **Ctrl+R / Ctrl+D** | Xem lại bài nộp / xem lại bản nháp |
| **Alt+1 … 4** | Tích các xác nhận trước khi gửi |

Trên macOS dùng **⌘** thay cho **Ctrl** và **Option** thay cho **Alt**, ví dụ **⌘1** hoặc **⌘,**.

<details>
<summary><b>Lịch thi, Tin trường và đồng bộ</b></summary>

- **Deadline** có bộ lọc theo trạng thái. Bấm **Thêm việc** để đặt hạn cá nhân, mở lại việc để sửa, đánh dấu hoàn thành hoặc xoá. Việc cá nhân lưu trên máy, dùng chung mốc nhắc Deadline và không gửi lên Courses. Quiz có giờ đóng hiện khi Courses cấp quyền. Bấm để xem giờ mở, thời lượng nếu có và mở Quiz trong trình duyệt.
- **Tin trường** ưu tiên kết quả khớp tiêu đề, sau đó đến tên tệp. Dùng biểu tượng đánh dấu để lưu tối đa 30 tin, chuông để tạo nhắc việc và dấu trừ để ẩn tin. Vào **Tất cả** để hiện lại. Khi bấm chuông, app gợi ý hạn còn hiệu lực từ tiêu đề và 6.000 ký tự đầu của nội dung bài, kèm trích dẫn. Nếu có nhiều hạn, chọn một mốc. Các mốc đã qua nằm trong nhóm “Đã hết hạn” để đối chiếu, không thể chọn làm hạn nhắc. Nếu tin chỉ ghi ngày, nhập thêm giờ. Kiểm tra với **Xem tin gốc** rồi bấm **Thêm việc** để lưu. Để tìm kiếm khi đồng bộ, ứng dụng dùng `pdftotext` nếu có và chỉ đọc lớp chữ của 8 trang đầu trong PDF đầu tiên trên máy chủ trường (tối đa 3 MiB).
- **Hạn trong PDF**. Khi bấm chuông, Lumus kiểm tra tối đa 4 tệp công khai của trường hoặc Google Drive, mỗi tệp tối đa 12 MiB và 8 trang đầu. Ứng dụng ưu tiên tên tệp khớp chương trình hoặc khóa khi có thông tin, bỏ qua thư mục Drive và không yêu cầu đăng nhập Google. Nếu lớp chữ thiếu hoặc bị lỗi, Tesseract đọc từng trang bằng tiếng Việt trên máy. Mở liên kết bên cạnh gợi ý để đối chiếu ngày, giờ và đối tượng áp dụng, nhất là với bảng hoặc bản quét. OCR có thể đọc sai. Không có gợi ý thì nhập hạn thủ công.
- **Bộ nhớ đệm PDF**. Ứng dụng giữ chữ và thông tin nguồn trong `news-ocr.json` (tối đa 10 MB), dùng lại trong 7 ngày và loại dữ liệu cũ khi cập nhật. Không lưu PDF hoặc ảnh trang. Chọn **Đăng xuất và xoá dữ liệu trên máy** để xoá bộ nhớ đệm.
- **Tài khoản và dữ liệu** trong Cài đặt cho phép đăng xuất từng nguồn hoặc tất cả. Ứng dụng đóng sau khi xác nhận. Đăng xuất giữ việc cá nhân và tin đã lưu. Chọn **Đăng xuất và xoá dữ liệu trên máy** để xoá cả hai mà vẫn giữ ứng dụng. Phiên trong trình duyệt không thay đổi.
- **Thông báo** cho phép lọc theo nguồn, đánh dấu đã đọc, ghim và xoá từng thông báo khỏi Gần đây (bản đã ghim vẫn giữ). Chấm xanh báo còn tin chưa đọc.
- **Lịch thi** nhận thêm ca giảng viên đặt trên diễn đàn môn học (vấn đáp, seminar, thuyết trình, thi riêng), hiện với tên riêng như "Vấn đáp". Bài có một ca thì tự thêm, bài chia ca theo nhóm thì chờ bạn chọn ca của mình ở **Hôm nay**.
- **Lịch thi:** môn chưa khớp lớp nằm ở mục **Chưa xếp ca** với ba lựa chọn **Chọn ca thi**, **Thi riêng** và **Không thi**. Môn đã có ca thì bấm vào môn rồi chọn **Không thi giữa kỳ** hoặc **Không thi cuối kỳ**. Muốn xem lại, mở **Đã ẩn** ở cuối danh sách và bấm **Hiện lại**. Khi đang lọc theo ngày hoặc tìm kiếm, số trong ngoặc chỉ tính các mục khớp bộ lọc.
- **Tin trường:** chuyển từ **Dành cho bạn** sang **Tất cả** để xem cả các tin ngoài nhóm gợi ý. Chọn chủ đề hoặc nhập từ khoá để thu hẹp danh sách.
- Trang đã tắt bằng công tắc không được tải, không hiện bài và không nhắc hạn. Khi bật lại, các bài và chủ đề mới đăng trong lúc tắt được báo gộp.
- Lần chạy đầu trên mỗi trang chỉ ghi nhận các bài đang có.
- Nút chuông xem lại tối đa 200 thông báo gần nhất. Bấm biểu tượng ghim để giữ thông báo quan trọng ở mục **Đã ghim**, nó ở lại trên máy cho đến khi bạn bỏ ghim.

</details>

## Môn học và tài liệu

Trong **Môn học**, mở môn, bấm **Đánh dấu đã kết thúc** rồi xác nhận. Lumus ẩn các buổi học và học bù từ hôm nay của đúng mã môn và học kỳ. Khi đồng bộ thành công, các buổi này cũng được gỡ khỏi lịch do Lumus tạo trên Google Calendar. Lịch thi, hạn nộp, tài liệu và sự kiện tự tạo vẫn được giữ. Chọn **Mở lại môn** để khôi phục lịch trong khoảng đồng bộ. Nếu thiếu mã môn hoặc học kỳ, ứng dụng chỉ đổi trạng thái trong danh sách.

1. Mở **Môn học** bằng **Ctrl+3** hoặc **⌘3**. Trang mặc định hiển thị kỳ hiện tại, kể cả môn chưa có deadline.
2. Dùng mũi tên cạnh năm học, rồi chọn **HK 1**, **HK 2** hoặc **Hè**. Bấm **Kỳ hiện tại** để quay về. Nếu thiếu môn, thử **Chưa rõ kỳ** khi có, kiểm tra nguồn Courses trong **Cài đặt** và bấm **Làm mới**.
3. Tìm theo tên hoặc mã môn. Mở môn để xem **Giảng viên** và **Tài liệu môn học**. Nếu Courses cung cấp email, bấm địa chỉ để soạn thư hoặc **Sao chép** để lấy địa chỉ.
4. Tìm tệp theo tuần hoặc chủ đề, xem dung lượng rồi bấm **Tải về**. Sau đó bấm **Mở** để xem bản trên máy, kể cả khi mất mạng. Liên kết dẫn đến tài liệu (Google Drive, Google Docs, OneDrive, tệp PDF hay Office…) nằm cùng tuần, bấm **Mở** để xem trong trình duyệt. Liên kết chỉ mở, không tải về hay lưu ngoại tuyến. Với tệp lớn hơn 512 MiB, chọn **Mở trên Courses**.

Courses trả về danh sách môn chung cho các học kỳ. Ứng dụng lọc danh sách theo kỳ, chỉ lấy thông tin giảng viên và danh mục tài liệu khi bạn mở môn. Tệp môn học chỉ được tải khi bạn bấm **Tải về**. Nếu một tệp cùng tên trong cùng chủ đề có phiên bản khác, **Bản lưu trước** chỉ tệp đã tải và **Bản trên Courses** chỉ tệp hiện có trên trang môn học.

| Chọn năm học và học kỳ | Xem giảng viên và tải tệp |
| --- | --- |
| ![Môn học trong học kỳ đã chọn](docs/subjects.png) | ![Chi tiết môn với liên hệ giảng viên và tài liệu từng tuần](docs/subject.png) |

### Giải phóng dung lượng

- **Một tệp** — Trong môn, chọn **Xoá → Xoá trên máy**. Bạn có thể tải lại nếu Courses vẫn cho phép.
- **Một môn** — Vào **Cài đặt → Tài khoản và dữ liệu → Tài liệu đã tải** để xem dung lượng. Chọn **Xoá tất cả** bên cạnh môn rồi xác nhận **Xoá các tệp trên máy**.
- **Khi sang kỳ mới** — Nếu có tệp cũ, chọn **Giữ lại** để tắt lời nhắc đến kỳ sau. Chọn **Xem và xoá** để xem tất cả các kỳ trước. Ban đầu không môn nào được chọn. Kiểm tra năm học, chọn môn, xem số tệp và dung lượng rồi mới xác nhận. Tệp của kỳ hiện tại, kỳ tương lai và môn chưa rõ kỳ được giữ lại.

Các thao tác này chỉ xoá bản trên máy. **Đăng xuất tất cả** vẫn giữ tài liệu. Nếu dùng máy chung, xem kỹ danh sách dữ liệu sẽ mất trước khi chọn **Đăng xuất và xoá dữ liệu trên máy**.

### PDF tự tải từ trường

Desktop và Android kiểm tra danh mục học vụ công khai trên GitHub mỗi 24 giờ khi mở ứng dụng hoặc đồng bộ nền. Nếu tải lỗi, Lumus giữ bản hợp lệ gần nhất và có thể thử lại sau một giờ. Khi chưa có dữ liệu trên máy, ứng dụng dùng danh mục đi kèm bản cài. Ngành mới xuất hiện sau khi khởi động lại ứng dụng. Các mốc học kỳ và liên kết tài liệu mới được dùng ở lần tra cứu tiếp theo.

Lumus dùng chung mốc học kỳ cho các chương trình Đề án ở mọi khoa, tách riêng với đại trà và tài năng. Nếu nhiều khóa đại trà bắt đầu khác tuần, ứng dụng chuyển kỳ từ tuần đầu tiên và tiếp tục kiểm tra môn kỳ trước trong 30 ngày. Lịch thi vẫn được đọc trực tiếp từ trang Khảo thí và trang CTĐA khoa CNTT theo chương trình đã chọn.

| Muốn xem | Mở ở đâu | Khi nào có tệp |
| --- | --- | --- |
| Chương trình đào tạo | **Cài đặt → Chương trình đào tạo** | Chọn ngành và chương trình phù hợp. Kết nối Courses để ứng dụng xác định khoá nhập học. Trường cần có PDF khớp với lựa chọn đó. |
| Kế hoạch giảng dạy | **Lịch thi → Kế hoạch năm học** ở cuối trang | Theo chương trình đại trà hoặc đề án, kể cả khi chưa biết ngành hoặc khoá. |
| Thời khoá biểu (CTĐA) | **Cài đặt → Portal HCMUS → Mở TKB (PDF)** hoặc nút **TKB (PDF)** ở lịch lớn / Android | Dành cho Chương trình Đề án khoa CNTT, tải từ `ctda.hcmus.edu.vn`. |

Bấm vào mục tương ứng để mở PDF bằng ứng dụng mặc định trên máy. Nếu thấy **Mở PDF đã lưu**, bạn vẫn có thể xem bản cũ khi mất mạng. Khi đã có tệp, Lumus chờ 12 giờ sau lần kiểm tra thành công trước khi kiểm tra lại. App chỉ thay bản cũ sau khi tải và kiểm tra bản mới. Nếu chưa có tệp, kiểm tra mạng và bấm lại để thử tải. Nếu không mở được tệp đã lưu, hãy chọn trình đọc PDF mặc định trên máy.

## Đồng bộ Google Calendar

| Máy tính | Android |
| --- | --- |
| ![Hai mục đã chọn có nền xanh và dấu tích](docs/settings.png) | <img src="docs/android-calendar.png" width="210" alt="Bảng chọn bốn mục đồng bộ trên Android"> |

1. Mở **Cài đặt → Google Calendar**. Chọn ít nhất một mục trước khi bấm **Kết nối**. Trên máy tính, bấm trực tiếp từng mục. Nền xanh và dấu tích cho biết mục đang bật. Trên Android, chạm **Mục đồng bộ**, bật các công tắc cần dùng rồi đóng bảng chọn. Chọn cùng tài khoản Google trên các thiết bị. Lumus xin xem danh sách lịch và quản lý lịch do ứng dụng tạo. Bản desktop cũ cần xác minh lại tài khoản.
2. Trên máy đầu tiên, chọn lịch Lumus đã liên kết hoặc **Tạo lịch Lumus mới**. Trên máy thứ hai, chọn **Dùng** đúng lịch có sẵn. So sánh mã lịch nếu tên trùng. Nếu chưa thấy lịch, kết nối lại để tải danh sách. Đừng tạo thêm lịch nếu muốn dùng chung.
3. Trong mục **Google Calendar**, bạn có thể bật hoặc tắt riêng từng nhóm đồng bộ gồm **Lịch học**, **Lịch thi**, **Hạn nộp** và **Việc riêng**. Nếu tự quản lý thời khoá biểu trên Google Calendar, bỏ chọn **Lịch học** để không bị ghi đè.
4. Khi tạo sự kiện trong Google Calendar, chọn **Lumus** ở mục lịch trước khi lưu. Sự kiện trên lịch mặc định và các lịch khác sẽ không xuất hiện trong Lumus.
5. Mở **Hôm nay** hoặc lịch tuần/tháng để xem sự kiện và nguồn. Có thể thêm, sửa và xoá sự kiện trong lịch Lumus. Để sửa cả chuỗi lặp, mở bản gốc trên Google.
6. Lịch bao phủ từ hôm qua đến hết 35 ngày tới. Chọn **Đồng bộ ngay** để cập nhật trước lượt chạy nền. Khi mất mạng, thay đổi đã lưu chờ lần đồng bộ tiếp theo. Nếu hai bên cùng sửa, mở Cài đặt và chọn phiên bản cần giữ. Thay đổi ở Google không sửa dữ liệu trên Portal hoặc Courses.

**Ngắt kết nối** dừng đồng bộ trên máy này và giữ lịch Google, việc cá nhân cùng các chỉnh sửa đang chờ. Để tránh gửi nhầm dữ liệu, khi kết nối lại hãy dùng tài khoản ban đầu. Có thể thu hồi quyền trong [tài khoản Google](https://myaccount.google.com/permissions).

Android cần Android 8 trở lên, ARM64 hoặc x86_64. Riêng kết nối Google cần Dịch vụ Google Play và bản APK có chữ ký đã đăng ký. Các chức năng khác dùng được khi chưa kết nối Google.

| Màu trên lịch Lumus | Ý nghĩa |
| --- | --- |
| 8 màu dành cho môn học | Các buổi cùng tên môn dùng cùng màu. Khi có hơn 8 môn trong khoảng đồng bộ, một số môn sẽ trùng màu. |
| Đỏ | Ca thi. Giờ kết thúc được ước tính sau giờ bắt đầu 90 phút. |
| Cam | Hạn nộp. Sự kiện kết thúc đúng giờ đến hạn. |
| Xám | Việc cá nhân. |

## Nộp bài

Trong **Deadline**, mở bài rồi chọn **Nộp bài**. Lumus kiểm tra quyền của bạn trên Courses trước, rồi tuỳ loại bài mà đi một trong ba đường.

| Loại bài | Điều xảy ra |
|---|---|
| **Bài thường** (HCMUS, FIT, CTĐA) | Chọn tệp hoặc nhập nội dung, xem lại, rồi xác nhận gửi hoặc lưu nháp. Bài nhóm hoặc ghi đè bài đã nộp cần xác nhận riêng từng thay đổi. |
| **Bài FIT chọn cá nhân hoặc nhóm** | Đăng nhập phiên web Courses trong cửa sổ tích hợp của Lumus (dùng lại khi còn hiệu lực, đăng nhập lại khi hết hạn hoặc đổi tài khoản) để chọn **Em làm một mình** hoặc **Bài nhóm** (tìm bạn cùng lớp không dấu), tích cam kết rồi nộp ngay trong app. Bạn có thể dùng lại nhóm gần nhất của môn bằng một lần bấm. Với bài FIT chưa từng nộp, Lumus có thể yêu cầu mở phiên web để kiểm tra biểu mẫu `fitnhom` trước khi nộp. Nếu máy thiếu WebView hoặc biểu mẫu thay đổi, Lumus chuyển về mở trên trình duyệt. |
| **Bài do AI chuẩn bị** | Nội dung chỉ hiện trong Lumus để bạn duyệt. AI không thể xác nhận hay gửi thay bạn. |

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/submit-compose.png" alt="Màn soạn bài nộp: chọn tệp và nhập nội dung (dữ liệu mẫu)"></td>
    <td width="50%" valign="top"><img src="docs/submit-review.png" alt="Màn xem lại trước khi gửi, có ô xác nhận (dữ liệu mẫu)"></td>
  </tr>
  <tr>
    <td align="center">Soạn bài nộp</td>
    <td align="center">Xem lại và xác nhận trước khi gửi</td>
  </tr>
</table>

Nếu chưa xác minh được kết quả, mở Courses để kiểm tra trước khi thử lại. Chi tiết về giới hạn tệp, bài nhóm và biểu mẫu FIT: [apps/desktop/README.md](apps/desktop/README.md#nộp-bài).

## Hỏi Lumus và Quét trên thiết bị

**Hỏi Lumus** dùng dữ liệu đã lưu trên máy. Thử hỏi “Có tin học phí tuần này?” rồi nhắn tiếp “Còn tuần trước?”. Để giới hạn nguồn, hỏi “Hộp thư có tin học phí nào?”. Lumus tìm thông báo, không xác nhận số tiền còn nợ hay trạng thái thanh toán.

- **Máy tính** — Bấm **Hỏi Lumus** ở góc dưới bên phải. Bạn có thể chuyển giữa các màn chính và Hộp thư mà vẫn giữ cuộc trò chuyện. Khung chat ẩn trong Cài đặt. Nút **+** bắt đầu cuộc trò chuyện mới. Chọn **Quét** ngay trong khung chat và dùng mũi tên để quay lại.
- **Android** — Trên thanh tiêu đề **Hôm nay**, chạm biểu tượng trợ lý. Nhắn tiếp ngay trong ô nhập hoặc chọn **Chat mới** để đổi chủ đề. Nút **Quét** nằm ở đầu cuộc trò chuyện.

| Máy tính | Android |
| --- | --- |
| ![Hỏi lịch học ngày mai trong khung chat](docs/chat.png) | <img src="docs/android-chat.png" width="210" alt="Các câu hỏi gợi ý trên Android"> |

Nếu tên môn dễ nhầm, gửi mã môn hoặc chọn số thứ tự trong danh sách. Khi thiếu kết quả, kiểm tra nguồn đã đồng bộ và khoảng ngày. Dùng **Chưa đúng** để phản hồi hoặc nhắn “Ý mình là…” để sửa câu hỏi.

- **Hỏi Lumus** nhận câu hỏi như “Mai học phòng nào?”, “Bài nào đang nháp?”, “Lab 4 cần nộp gì?” và “Chiều thứ Sáu có rảnh không?”. Khoảng trống chỉ dựa trên buổi học và ca thi đã biết. Mỗi ca thi ước tính 90 phút. Khi thiếu lịch, kiểm tra lại Portal.
- **Quét** nhận văn bản hoặc ảnh PNG/JPEG tối đa 10 MiB. Trên máy tính có thể kéo ảnh vào bảng Quét. Trên Android có thể chụp ảnh hoặc chia sẻ nội dung sang Lumus. Nếu máy thiếu công cụ OCR tiếng Việt, hãy dán chữ. Kiểm tra lại chữ, ngày đăng và môn học, nhất là khi tin dùng “mai” hoặc “tuần sau”.
- **Việc có thể bạn bỏ sót** gợi ý mốc trong các tin và mô tả bài gần đây. Mở nguồn, sửa ngày giờ và lưu thành việc riêng nếu cần. Gợi ý thay đổi lịch cần được duyệt. Quy tắc cũ tự áp dụng thay đổi rõ ràng vẫn tuân theo tùy chọn thông báo.
- **Kiểm tra bài nộp** trích yêu cầu trong mô tả và cho gắn thêm câu đã chọn từ Quét. Khi xem lại, Lumus so với tên tệp và đọc danh sách tên trong ZIP mới chọn nếu đủ điều kiện (tối đa 32 MiB, 2.000 mục mỗi ZIP). Tệp mã hóa, ZIP lồng hoặc bản chỉ có trên Courses có thể chưa kiểm tra được. Tên tệp không xác nhận chất lượng bài. Bạn vẫn quyết định gửi.

Lumus nhúng gói mô hình **Edge AI trên thiết bị** (~5,48 MiB) chạy hoàn toàn ngoại tuyến trên CPU, kiểm tra tính toàn vẹn bằng SHA-256 và tự lùi về quy tắc tiếng Việt nếu mô hình lỗi. Trợ lý luôn bật. Bạn có thể hỏi tiếp, chọn kết quả theo số và lưu biệt danh môn học trên máy. Các đoạn bạn gắn với bài, đề xuất lịch và lựa chọn bỏ qua được lưu trên thiết bị. Việc riêng đã lưu có thể đồng bộ theo cấu hình Google Calendar. Cần mạng để lấy dữ liệu mới và gửi bài.

## Kết nối AI (MCP)

MCP cho phép trợ lý AI trên máy tính, như Claude Desktop, Cursor hay VS Code, hỏi Lumus về việc học của bạn. Ví dụ bạn gõ “Tuần này mình còn bài nào chưa nộp?”, trợ lý đọc danh sách từ Lumus rồi trả lời. Mọi thứ đi qua Lumus đang mở trên máy bạn, trợ lý không cần mật khẩu hay mã đăng nhập Courses.

**Cách kết nối:**

1. Mở **Cài đặt → Kết nối AI (MCP)**, bật **Cho phép kết nối AI** rồi bật những quyền trợ lý cần. Mặc định mọi quyền đều tắt.
2. Bấm **Chép cấu hình**. Lumus chép sẵn đoạn cấu hình có đúng đường dẫn trên máy bạn.
3. Trong ứng dụng AI, mở phần máy chủ MCP (với Claude Desktop: **Settings → Developer → Edit Config**) và dán vào.
4. Khởi động lại ứng dụng AI. Giữ Lumus mở trong lúc hỏi trợ lý. Sau mỗi lần đổi quyền, khởi động lại ứng dụng AI.

<p align="center"><img src="docs/mcp.png" width="720" alt="Trang Kết nối AI (MCP): giải thích, công tắc cho phép, bốn quyền của trợ lý và các bước kết nối"></p>

Trợ lý dùng được tối đa 5 công cụ dưới sự kiểm soát của 4 công tắc quyền trong Cài đặt (`list_schedule_notices` và `propose_schedule_change` dùng chung công tắc lịch học):

| Công cụ | Làm được gì |
|---|---|
| `list_assignments` | Liệt kê bài còn hạn: mã bài, môn, hạn, trạng thái gần nhất. |
| `get_assignment` | Đọc yêu cầu của một bài. |
| `prepare_submission` | Đề xuất nội dung và tên tệp. Bạn chọn tệp thật và xác nhận trong Lumus. Yêu cầu hết hiệu lực sau 5 phút. |
| `list_schedule_notices` | Đọc thời khoá biểu Portal và tin diễn đàn lớp gần đây (liên kết bị ẩn). |
| `propose_schedule_change` | Đề xuất một thay đổi lịch học (nghỉ, học bù, đổi phòng) hoặc một ca thi giảng viên đặt (vấn đáp, seminar…). Thay đổi chỉ hiện ở **Hôm nay** để bạn áp dụng hoặc bỏ qua. |

Đoạn cấu hình có dạng như dưới đây (máy chủ kiểu stdio, đối số `--mcp`). Nếu tự gõ, hãy thay đường dẫn bằng của bạn:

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

Trên Windows, `command` là `C:\\Users\\USERNAME\\AppData\\Local\\Programs\\Lumus\\Lumus.exe`. Trên macOS là `/Applications/Lumus.app/Contents/MacOS/Lumus`.

> [!WARNING]
> Dữ liệu bạn cho phép đọc có thể được nhà cung cấp AI xử lý. Chỉ bật những quyền cần thiết và đừng dán mật khẩu hay mã đăng nhập vào cấu hình AI. Xem [giới hạn quyền](apps/desktop/README.md#kết-nối-ai-mcp).

## Quyền riêng tư và dữ liệu

Mở **Cài đặt → Quyền riêng tư và dữ liệu** để xem Lumus lưu gì trên máy và cách xoá dữ liệu.

- **Đăng nhập** qua trình duyệt. Lumus lưu mã truy cập do Courses cấp trong kho bảo mật của hệ điều hành (Secret Service trên Linux, Credential Manager trên Windows, Keychain trên macOS và Android Keystore trên Android). Đừng chia sẻ đường dẫn trả về sau khi đăng nhập.
- **Trên máy**, ứng dụng lưu (trên macOS trong `~/Library/Application Support/Lumus`) thông tin bài tập, lịch thi, tin trường, cài đặt, tối đa 200 thông báo gần nhất và các thông báo bạn ghim (tối đa 50, đến khi bạn bỏ ghim). Người dùng chung tài khoản máy tính có thể đọc các tệp này.
- Sau khi kiểm tra thành công, **Tự kiểm tra bản mới** chờ ít nhất 24 giờ trước lần tiếp theo. **Kiểm tra ngay** gửi yêu cầu khi bạn bấm. Cả hai dùng thông tin phát hành công khai, không gửi tài khoản hoặc dữ liệu học tập.
- **Danh mục học vụ** tải độc lập với kiểm tra phiên bản. Mọi máy tải cùng một tệp công khai từ GitHub. Việc đối chiếu khoa, ngành, chương trình và khóa diễn ra trên thiết bị.
- **Kế hoạch năm học** và **Chương trình đào tạo** tự tải PDF công khai từ trang trường hoặc Google Drive trong lúc đồng bộ. Ứng dụng mở tệp bằng trình đọc PDF mặc định và giữ bản cũ đến khi tải và kiểm tra xong bản mới.
- **Góp ý và báo lỗi** chỉ gửi khi bạn bấm **Gửi**: nội dung bạn nhập, cách liên hệ nếu bạn điền, phiên bản ứng dụng và hệ điều hành. Dữ liệu đi tới nhà phát triển qua Google Forms. Đừng dán mật khẩu hay mã đăng nhập.
- Khi thấy kết quả sai, chọn “Chưa đúng” hoặc “Lumus bỏ sót điều gì?” rồi chọn lý do. Chỉ khi bạn bấm Gửi, Lumus mới gửi báo cáo qua Google Forms cho nhà phát triển. Báo cáo gồm lý do, mục xảy ra lỗi, cách Lumus tạo kết quả, phiên bản ứng dụng, hệ điều hành và đường dẫn bài gốc nếu là tin công khai của trường hoặc khoa. Ghi chú chỉ gửi khi bạn điền. Nội dung kết quả chỉ gửi khi bạn chọn “Gửi kèm nội dung này”. Bạn có thể xem lại trước khi gửi.
- **Portal HCMUS** chỉ mở khi bạn bấm **Lấy từ Portal**. Bạn đăng nhập trên trang chính thức trong cửa sổ `lumus-portal`. Lumus không thấy mật khẩu hay cookie: trang Portal tự đọc thời khoá biểu và lịch thi của học kỳ hiện tại (và kỳ kế tiếp nếu Portal đã có) rồi chuyển về, app lưu trong `portal.json`. Phiên đăng nhập nằm trong hồ sơ trình duyệt riêng `portal-webview`, bị xoá khi xoá dữ liệu hoặc gỡ ứng dụng. Trên macOS cửa sổ Portal không giữ gì sau khi đóng. Không tự đồng bộ hay giữ phiên. CTĐA khoa CNTT dùng `portal.ctdb.hcmus.edu.vn` và chỉ nhập lịch học của kỳ bạn chọn vào `portal-tcta.json` hoặc `portal-apcs.json`.
- **Nhóm FIT** — Sau khi lưu nháp hoặc nộp thành công, Lumus nhớ lựa chọn cá nhân hoặc nhóm theo từng môn và tài khoản trên máy này. Nếu bài tiếp theo chưa có lựa chọn, bấm **Dùng nhóm gần nhất của môn này** hoặc **Dùng lại lựa chọn làm một mình**. Lumus chỉ điền những bạn còn trong danh sách lớp và báo số bạn bị thiếu. Bạn vẫn cần xem lại và xác nhận trước khi gửi. Tệp `fitnhom-groups.json` chứa mã và tên hiển thị của thành viên. Đăng xuất một trang sẽ xoá nhóm đã nhớ của trang đó.
- **Phiên web Courses (nộp bài FIT / cam kết trực tiếp)** trên máy tính dùng hồ sơ WebView riêng theo từng trang tại `courses-webview/<site>`, tách khỏi `portal-webview` (trên macOS dùng chế độ ẩn danh, không lưu lên đĩa). `lumus-portal` xuất các cookie khớp máy chủ và đường dẫn cần thiết cho Lumus. Sau khi xác minh tài khoản với Courses, Lumus lưu phiên web dưới dạng mã hoá trong kho bảo mật của hệ điều hành, tách riêng với mã truy cập. Nếu kho không dùng được hoặc phiên quá lớn, Lumus chỉ giữ bản sao này trong RAM. Khi mở lại ứng dụng, bạn vào thẳng màn soạn nếu phiên đã lưu còn hiệu lực. Khi đồng bộ, Lumus thử gia hạn phiên bằng `core_session_touch` tối đa một lần mỗi 25 phút cho mỗi trang đang bật. Máy chủ vẫn có thể kết thúc phiên. Lumus yêu cầu đăng nhập khi thiếu phiên hợp lệ hoặc Courses từ chối phiên. Kết nối lại, đăng xuất, xoá dữ liệu hoặc gỡ ứng dụng sẽ xoá phiên. Trên Android, Portal và Courses dùng **chung** bộ lưu trữ `WebView`/`CookieManager` mặc định của hệ thống; Lumus đọc cookie theo đúng phạm vi máy chủ Courses, xác minh tài khoản trước khi đọc biểu mẫu, xoá cookie Courses của trang đó khi đăng xuất từng trang (báo nếu còn `MoodleSession`) và xoá toàn bộ cookie/dữ liệu WebView khi đăng xuất tất cả hoặc xoá dữ liệu.
- **Google Calendar** là tuỳ chọn. Dữ liệu thuộc các nhóm bạn đang bật (**Lịch học**, **Lịch thi**, **Hạn nộp**, **Việc riêng**) đi trực tiếp đến Google. Lumus đọc danh sách lịch để tìm lịch do ứng dụng tạo. Máy lưu thông tin tài khoản, các lịch Lumus tìm được và sự kiện của lịch đã liên kết. Xem [quyền và cách ngắt kết nối](#đồng-bộ-google-calendar).
- **Đọc tin để cập nhật lịch** (nghỉ học, học bù, đổi phòng, lịch vấn đáp, gia hạn) chạy hoàn toàn trên máy với tin đã tải về, kết quả lưu trong `lesson-changes.json`. Không gửi tin hay lịch của bạn đi đâu.
- **Khóa học** suy từ mã số sinh viên trong thông tin tài khoản mà Courses trả về khi đồng bộ. Ứng dụng chỉ lưu năm khóa (`intake.json`) để lọc tin, không lưu mã số.
- **Tắt đồng bộ** vẫn giữ mã đăng nhập. Vào **Cài đặt → Tài khoản và dữ liệu** để đăng xuất hoặc xoá dữ liệu học tập mà vẫn giữ ứng dụng.

## Phát triển

### Danh mục học vụ

[Quy trình cập nhật](.github/workflows/academic.yml) chạy mỗi ngày lúc 03 giờ 17 theo giờ Việt Nam hoặc khi chạy thủ công trên nhánh `main`. [Bộ thu thập](scripts/academic.py) đọc trang tuyển sinh, các trang khoa và kế hoạch năm học. Các liên kết chương trình đào tạo mới phải trả về dữ liệu PDF. Khi nguồn lỗi hoặc không rõ tài liệu thuộc khóa nào, quy trình giữ mục cũ. Chỉ khi có thay đổi và kiểm thử đọc dữ liệu thành công, quy trình mới đẩy [danh mục](apps/desktop/src/academic.json) lên `main`. Cần cho phép GitHub Actions ghi tệp này trên nhánh chính.

Để đổi đường dẫn khi trang trường di chuyển, sửa trường `sources` trong danh mục. Các khóa gồm `exams`, `plans`, `curricula`, `fit_exams`, `fit_plans`, `fit_curricula` và `fit_timetable`. Ứng dụng chỉ nhận URL HTTPS cùng máy chủ gốc và cần cấu trúc trang tương thích. Khi khoa đổi cách đăng tài liệu, sửa bộ thu thập và chạy lại quy trình. Dùng `python3 -B -m unittest discover -s scripts -p test_academic.py` để kiểm tra ngoại tuyến và `python3 -B scripts/academic.py` để quét thật với curl, Poppler và Tesseract.

Trong `apps/desktop`:

```sh
cargo run --locked --bin lumus -- --preview   # xem dữ liệu mẫu ngoại tuyến, không đăng nhập, không gửi gì
cargo run --locked --bin lumus                # chạy thật
cargo test --locked && cargo clippy --locked --all-targets -- -D warnings && cargo fmt --check
```

Mỗi lần đẩy lên `main`, GitHub Actions chạy kiểm thử, Clippy và build cho Linux, Windows và macOS. Để phát hành: chạy `./release.sh` (hoặc `./release.sh X.Y.Z`). Script nâng phiên bản trong `Cargo.toml`, `Cargo.lock` và `lumus.iss`, kiểm tra, rồi tạo và đẩy tag `vX.Y.Z`. Workflow **Release** build cả ba hệ điều hành cùng bản Flatpak và đăng bộ cài lên [Releases](https://github.com/Shinkiisme/Lumus/releases). Chi tiết kiến trúc, đăng nhập và giới hạn: [apps/desktop/README.md](apps/desktop/README.md).

Trong `apps/android` (và `apps/android/core` cho lõi Rust):

```sh
(cd apps/android/core && cargo test --locked && cargo clippy --locked --all-targets -- -D warnings && cargo fmt --check)
(cd apps/android && ./gradlew :app:testDebugUnitTest :app:assembleRelease)
```

Để phát hành bản Android riêng: đẩy tag `android-vX.Y.Z` bằng `./release-android.sh` (hoặc `./release-android.sh X.Y.Z`). Workflow **Release Android** sẽ ký APK bằng khoá phát hành và đăng lên [Releases](https://github.com/Shinkiisme/Lumus/releases) với `--latest=false`. Chi tiết cấu hình chữ ký và build thủ công: [apps/android/README.md](apps/android/README.md).

## Tác giả

Lumus do **Shinkii** ([@Shinkiisme](https://github.com/Shinkiisme)) viết và duy trì. Bản quyền © 2026 Shinkii, phát hành theo giấy phép Apache 2.0.

## Giấy phép

[Apache 2.0](LICENSE). Phông Geist đi kèm dùng giấy phép [OFL](apps/desktop/assets/OFL.txt).
