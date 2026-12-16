# CourseFlow Desktop

CourseFlow dùng Rust stable và Iced. Bộ cài Windows, gói Linux và DMG cho macOS có sẵn trên [GitHub Releases](https://github.com/Shinkiisme/courseflow/releases/latest). Trên Linux, ứng dụng cần OpenSSL, GIO, D-Bus phiên người dùng và trình duyệt mặc định. Kho khóa cần hỗ trợ Secret Service và có `/usr/bin/secret-tool`.

## Phát triển trên nhánh `main`

Linux, Windows và macOS dùng chung giao diện, xử lý dữ liệu và lịch sử phiên bản. Rust chọn `src/platform/linux.rs`, `src/platform/windows.rs` hoặc `src/platform/macos.rs` khi biên dịch. Mã giao tiếp qua named pipe trên Windows nằm trong `src/platform/pipe.rs`.

Mỗi lần đẩy lên `main`, GitHub Actions chạy kiểm thử, Clippy và biên dịch bản phát hành cho cả ba hệ điều hành. [Linux](https://github.com/Shinkiisme/courseflow/actions/workflows/linux.yml) đóng gói tệp chạy, script cài và tác vụ nhắc hạn vào **CourseFlow-Linux-x86_64**. [Windows](https://github.com/Shinkiisme/courseflow/actions/workflows/windows.yml) tạo và kiểm tra bộ cài **CourseFlow-Setup**. [macOS](https://github.com/Shinkiisme/courseflow/actions/workflows/macos.yml) dựng **CourseFlow-macOS.dmg** trên máy chip Apple.

### Đóng gói macOS (arm64)

Trên máy Mac chip Apple, trong `apps/desktop`, chạy `cargo build --release --locked` rồi `./macos/bundle.sh`. Script dựng `target/macos/CourseFlow.app` từ `macos/Info.plist`, đặt ứng dụng phụ `CourseFlow Login.app` (khai báo `courseflow://` và `moodlemobile://` trong `macos/Login.plist`) vào `Contents/Helpers`, ký ad-hoc từ trong ra ngoài rồi tạo `target/CourseFlow-macOS.dmg`. Biểu tượng `assets/logo.icns` dựng từ `logo.svg`. Người dùng cài bằng `install-macos.sh` ở thư mục gốc. Script tải DMG của bản mới nhất và chép vào Applications. Tệp tải bằng `curl` không bị gắn cờ quarantine, nên Gatekeeper không chặn.

Trên macOS, mã đăng nhập nằm trong Keychain (dịch vụ `io.courseflow.Login`, tài khoản là địa chỉ trang Courses). Cài đặt và dữ liệu nằm chung trong `~/Library/Application Support/CourseFlow`. Lần đầu mở cửa sổ, ứng dụng cài `~/Library/LaunchAgents/io.courseflow.reminders.plist` để chạy `--remind` mỗi 5 phút, rồi xin quyền gửi thông báo qua UserNotifications. Bấm vào thông báo sẽ mở đúng mục đó. Khi đăng nhập, `CourseFlow Login.app` nhận liên kết trả về từ trình duyệt và chuyển qua socket `login.sock` cho tiến trình đang chờ. Mã phiên vẫn được kiểm tra như trên Linux. PDF được đọc trong tiến trình con bằng PDFKit (`--pdftotext`), còn bản scan dùng Vision (`--ocr`) với tiếng Việt, nên không cần Poppler hay Tesseract. Kênh MCP dùng socket trong thư mục tạm riêng của tài khoản, chỉ nhận kết nối từ đúng tệp chạy CourseFlow của cùng người dùng. **Gỡ CourseFlow…** xoá đăng nhập trong Keychain, dữ liệu, LaunchAgent, bộ nhớ đệm WebKit rồi chuyển CourseFlow.app vào Thùng rác.

### Đóng gói Windows x64

Trong `apps/desktop`, dùng Python 3.14, Rust stable và Inno Setup 6 để chạy lần lượt `cargo build --release --locked`, `python windows/pdf-tools.py` và `ISCC.exe windows/courseflow.iss`. Chỉ máy đóng gói cần Python. Script tải gói MSYS2 UCRT64 và mã nguồn tương ứng, kiểm tra SHA-256 theo `windows/pdf-tools.lock.json` rồi tạo danh sách tệp cho Inno Setup. Khi nâng phiên bản, rà lại các DLL phụ thuộc, giấy phép và mã băm trong tệp khóa.

Phát hành `target/CourseFlow-Setup.exe` cùng `target/CourseFlow-Windows-PDF-Sources.zip`. Người dùng chỉ cần bộ cài. Tệp ZIP chứa các gói nguồn và hướng dẫn build của các thành phần được liệt kê với `srcsha` trong tệp khóa. Danh mục nguồn và giấy phép nằm trong `pdf-tools/licenses` sau khi cài. Quy trình Windows kiểm tra cả đọc chữ và OCR với một PDF mẫu, sau đó kiểm tra gỡ cài đặt.

### Phát hành

Để phát hành, chạy `./release.sh` ở thư mục gốc. Script nâng phiên bản trong `Cargo.toml`, `Cargo.lock` và `windows/courseflow.iss`, kiểm tra, rồi tạo và đẩy tag `vX.Y.Z`. Workflow [Release](https://github.com/Shinkiisme/courseflow/actions/workflows/release.yml) chỉ đăng lên GitHub Releases khi cả ba hệ điều hành build và kiểm thử đạt.

## Giao diện

Trong thư mục `apps/desktop`, chạy `cargo run --locked` để mở ứng dụng. Trên Linux, sau khi sửa mã, chạy `./install.sh` ở thư mục gốc để cập nhật bản đang dùng. Dùng `cargo run --locked -- --preview` để xem dữ liệu mẫu ngoại tuyến ngày 13/12/2026. Ảnh trong `docs/` chụp từ bản debug bằng `COURSEFLOW_SHOTS=<thư mục> cargo run -- --preview` với cửa sổ 1100×740: app tự dựng từng màn ở giao diện sáng (Hôm nay với lịch tuần, Deadline với lịch tháng, Cài đặt, Kết nối AI, chi tiết bài, thông báo, trang giới thiệu, chọn khoa, hướng dẫn, tuỳ chỉnh thông báo, soạn và xem lại bài nộp, lịch lớn), ghi ảnh PPM vào thư mục rồi thoát. Ảnh `home.ppm` dùng cho `home-light.png`, `welcome.ppm` được cắt phần trắng thừa. Chế độ này chỉ có khi biên dịch debug. Chuyển sang PNG bằng ImageMagick và cắt phần trắng thừa trước khi đưa vào `docs/`.

Lần đầu mở ứng dụng, bạn có thể xem ba bước giới thiệu hoặc chọn **Thử dữ liệu mẫu** để khám phá CourseFlow trong cửa sổ riêng mà không cần đăng nhập. Chọn **Bỏ qua** để đến bước chọn khoa.

Vào **Cài đặt → Hướng dẫn sử dụng** để tra cứu từng tính năng hoặc chọn **Xem lại giới thiệu**.

Chọn khoa khi mở CourseFlow lần đầu. Riêng sinh viên khoa Công nghệ Thông tin cần chọn thêm chương trình học trước khi đồng bộ, kể cả khi đã chọn khoa ở phiên bản trước.

Trong **Cài đặt** (biểu tượng bánh răng), chọn **Khoa** → **Ngành** (không bắt buộc) → **Chương trình học**. Nếu bỏ qua ngành, bạn thấy tất cả chương trình của khoa. Ứng dụng tự lưu lựa chọn. Dòng **Chương trình đào tạo** tìm trong thẻ `chuong-trinh-dao-tao` của trường bài của khóa bạn (khóa nhận từ mã số sinh viên khi đã đăng nhập, nếu chưa biết thì lấy bài mới nhất) và mở tệp PDF khớp ngành và chương trình đã chọn trên trình duyệt. Không khớp được tệp nào thì mở cả bài. Đổi khoa sẽ xóa lựa chọn ngành và chương trình. Đổi ngành chỉ xóa chương trình nếu ngành mới không có chương trình đó.

Để gỡ ứng dụng, vào **Cài đặt → Gỡ CourseFlow…** rồi xác nhận **Gỡ CourseFlow**. Thao tác này cũng xoá tác vụ nhắc hạn, thông tin đăng nhập Courses, cài đặt và dữ liệu đã lưu trên máy. Chế độ xem trước không xoá gì.

Mọi khoa đều dùng [HCMUS](https://courses.hcmus.edu.vn). Khoa Công nghệ Thông tin dùng thêm [FIT](https://courses.fit.hcmus.edu.vn) cho Chính quy đại trà và Cử nhân tài năng, hoặc [CTĐA](https://courses.ctda.hcmus.edu.vn) cho Tăng cường tiếng Anh, Tiên tiến, Chất lượng cao và Việt – Pháp.

Chọn **Kết nối** cho từng trang. Đăng nhập trên trình duyệt và cho phép mở lại CourseFlow. Bạn có thể kết nối thêm trang trong **Cài đặt → Đồng bộ**. Mở ứng dụng hoặc làm mới chỉ dùng các phiên đã lưu. Khi một phiên hết hạn, chọn **Đăng nhập lại** cho trang đó.

- **Hôm nay** là trang mở đầu (lần sau ứng dụng mở lại trang bạn xem gần nhất). Trang gom việc chưa nộp của ngày học hiện tại (sau 0 giờ, việc tới 5 giờ sáng vẫn tính cho hôm trước), bài đã quá hạn, số bản nháp, ca thi hôm nay và ngày mai, tối đa 3 thông báo chưa đọc trong 24 giờ và tối đa 3 việc của ngày mai. Khi hôm nay đã xong (không còn việc, buổi học hay ca thi), trang hiện buổi học ngày mai kèm giờ và phòng trên cùng đường thời gian với việc ngày mai, rồi mục **Làm trước cho tuần này**: tối đa 3 việc hạn từ ngày kia đến 7 ngày tới và ca thi gần nhất trong 2 tuần, mỗi dòng ghi còn mấy ngày.
- **Deadline** hiện cả bài đã nộp với nhãn **Đã nộp** cho đến khi hết hạn. Chọn **Theo ngày** để xem theo ngày đến hạn hoặc **Theo môn** để nhóm bài theo từng môn trên mỗi trang Courses. Ở chế độ **Theo ngày**, cuộn gần cuối để tự động nạp thêm 16 bài. Đổi ngày, tìm kiếm hoặc làm mới sẽ đưa danh sách về đầu.
- **Lịch thi** ghép lịch giữa kỳ và cuối kỳ của trường với các môn trên Courses. Chọn ngày trên lịch tháng để lọc. Môn chưa khớp lớp nằm ở mục **Chưa xếp ca** với ba lựa chọn: **Chọn ca thi**, **Thi riêng** (nhập `hh:mm dd/mm/yyyy` (app tự thêm `:`, dấu cách và `/`)) hoặc **Không thi**. **Xem lịch thi gốc** mở đúng thông báo của đợt thi, còn **Kế hoạch năm học** tìm trên trang thẻ `ke-hoach-giang-day` của trường bài mới nhất cho chương trình đã chọn (đại trà, hoặc đề án với Tăng cường tiếng Anh, Tiên tiến, Chất lượng cao, Việt – Pháp) rồi mở trên trình duyệt. Nếu không tìm được, nút mở cả trang thẻ. Luôn đối chiếu với [thông báo của trường](https://ktdbcl.hcmus.edu.vn/index.php/cong-tac-kh-o-thi/l-ch-thi-h-c-ky).
  - Để ẩn một kỳ thi đã có ca, mở môn rồi chọn **Không thi giữa kỳ** hoặc **Không thi cuối kỳ**. Mở **Đã ẩn** và chọn **Hiện lại** để khôi phục lựa chọn ca thi trước đó. Mục này thu gọn khi khởi động và nhớ trạng thái đóng mở trong phiên.
- **Tin trường** lấy tin từ [HCMUS](https://hcmus.edu.vn/category/dao-tao/dai-hoc/thong-tin-danh-cho-sinh-vien/). Chọn **Dành cho bạn** hoặc **Tất cả**, lọc chủ đề và tìm theo tiêu đề, nội dung bài hoặc tên tệp đính kèm. Ứng dụng đọc tin mới và kiểm tra lại nội dung sau 6 giờ khi tải tin để lấy chữ trong bài và tên tệp (tin chỉ có tiêu đề chung chung được xếp chủ đề theo phần đầu bài). Ô tìm kiếm khớp khi mọi từ bạn gõ có mặt ở đâu đó trong tiêu đề hoặc bài, không cần liền nhau. Bộ lọc **Dành cho bạn** dựa vào tiêu đề và tên tệp đính kèm (tên như `K2024` hay `K.2024` được hiểu là khóa 2024; tên như `CTTT`, `CTVP`, `CLCAO` cho biết chương trình khi tiêu đề không ghi), chứ không dựa vào nội dung bài vì bài thường nhắc nhiều khoa và khóa. Khóa của bạn lấy từ MSSV mà tài khoản Courses đăng nhập (`24123456` là khóa 2024) và được nhớ trong `intake.json`, nên biết ngay khi mở app. Tin chủ đề Tốt nghiệp chỉ hiện từ năm học thứ tư (từ 1/9 của năm khóa + 3), đủ sớm cho người tốt nghiệp sau 3,5 năm. Tin cho tân sinh viên chỉ hiện đến hết tháng 7 năm sau năm khóa. Ứng dụng lưu tối đa 30 tin, kèm tối đa 6000 ký tự nội dung và 6000 ký tự trích từ PDF cho mỗi tin, trong `news.json` để xem lại khi mất mạng.
- **Portal HCMUS**: **Cài đặt → Đồng bộ → Lấy từ Portal** mở `courseflow-portal`, một cửa sổ WebView riêng (WebKitGTK 4.1 trên Linux, WebView2 trên Windows, WKWebView ở chế độ không lưu phiên trên macOS) để bạn đăng nhập trang chính thức. Khi đã vào được, trang gửi GET rồi POST các biểu mẫu `pid=212` (thời khoá biểu) và `pid=180` (lịch thi) cho học kỳ hiện tại (HK1 từ tháng 9, HK2 từ tháng 2, HK3 từ tháng 7) và học kỳ kế tiếp nếu Portal đã liệt kê, chuyển các bảng về qua IPC và cửa sổ tự đóng. App chỉ nhận tin từ `https://new-portal4.hcmus.edu.vn`, kiểm tra mã môn, ngày giờ và học kỳ trước khi lưu `portal.json`. Tiết được đổi ra giờ theo cơ sở (`cs1` Nguyễn Văn Cừ từ 7:00, còn lại Linh Trung từ 7:30). Buổi học chạy từ ngày bắt đầu khoá học trên Courses, tối đa 16 tuần và dừng trước ngày thi cuối kỳ của môn. Buổi học của kỳ kế tiếp chỉ hiện khi Courses (tên khoá học có ghi học kỳ) hoặc Portal cho biết ngày bắt đầu; ca thi của kỳ đó hiện ngay. Ca thi Portal thắng mọi lựa chọn ca thi, trừ **Không thi**; môn chỉ có trên Portal vẫn hiện. Tách riêng chương trình để CourseFlow vẫn mở được trên máy thiếu WebKitGTK.

- **Lịch** bên cạnh danh sách có hai dạng, chọn ở nút **Tuần / Tháng** trên dòng tiêu đề của lịch (nhớ trong `calendar-view`). Dạng tháng như trước: chấm xanh là deadline, vạch đậm là ca thi. Dạng tuần vẽ thời khoá biểu theo giờ: khối xanh là buổi học, khối đậm là ca thi, chấm phía trên là deadline; rê chuột lên khối để xem môn, giờ và phòng. Nút phóng to ở góc lịch mở lịch lớn giữa màn hình: tuần có hàng **Hạn** ghi giờ và tên từng deadline, lưới giờ tự giãn cho vừa khung và vạch đỏ đánh dấu giờ hiện tại; tháng ghi số buổi học, ca thi và deadline trong từng ô. Bấm deadline để mở chi tiết, bấm một ngày trong tháng để xem tuần đó, **Esc** hoặc nút đóng để quay lại.
- **Thay đổi lịch học**: mỗi phút app đọc tin diễn đàn mới và tin trường đã tải để tìm câu báo nghỉ học, học bù hoặc đổi phòng (so khớp từ khoá không dấu, ngày `dd/mm`, tiết hoặc giờ, phòng sau chữ "phòng"). Tin diễn đàn gắn với môn theo tên khoá học; tin trường phải ghi mã môn và tên lớp của bạn. Thay đổi tự áp dụng khi chỉ khớp một môn, ngày nghỉ rơi đúng buổi học, buổi bù có đủ ngày, giờ và phòng, hoặc đổi phòng chỉ ứng với một buổi; khi đó **Hôm nay** ghi "Đã tự cập nhật" kèm **Hoàn tác**. Các trường hợp khác hiện "Cần xác nhận". Tin diễn đàn môn học có chữ như "vấn đáp", "seminar", "thuyết trình", "báo cáo đồ án", "thi giữa kỳ" hay "lịch thi" thành ca thi riêng: mỗi dòng có ngày và giờ (bỏ dòng nói về hạn nộp hay học bù) là một ca. Bài chỉ có một ca và tiêu đề hoặc chính dòng đó nói về thi thì ca tự vào **Lịch thi**, lịch tháng và nhắc thi; bài có nhiều ca (mỗi nhóm một ngày) chờ bạn áp dụng đúng ca của mình. Ca nào trường hoặc Portal đã có cùng môn cùng ngày thì không thêm. Kết quả lưu trong `lesson-changes.json` và tự xoá khi buổi học đã qua. Việc tạo bằng **Nhắc tôi về tin này** nhớ link và tiêu đề tin gốc. Khi một tin trường đăng sau có tiêu đề trùng ít nhất một nửa số từ đáng kể, có chữ như "gia hạn", "điều chỉnh", "thay đổi" và ghi đúng một hạn mới (khác hạn hiện tại), CourseFlow đề xuất dời hạn. Nếu tiêu đề trùng từ 80% trở lên và chính tiêu đề nói về thay đổi, hạn được dời ngay kèm **Hoàn tác** (hoàn tác không ghi đè hạn bạn đã tự sửa). Các công tắc nằm ở **Thông báo → Tuỳ chỉnh → Thay đổi lịch**: cả nhóm, tự cập nhật lịch học, dời hạn việc, tự dời hạn và thông báo hệ thống khi có thay đổi (tuân theo Nhận thông báo và Giờ yên lặng). Tuỳ chỉnh cũ được bật sẵn các công tắc này khi cập nhật; chọn Tối giản, Cân bằng hay Đầy đủ không đổi chúng.
- **Ctrl+1**, **Ctrl+2**, **Ctrl+3** và **Ctrl+4** lần lượt mở Hôm nay, Deadline, Lịch thi và Tin trường (trên macOS là **⌘1** đến **⌘4**). Khi chuyển trang, các dòng hiện dần từ trên xuống. Tắt hiệu ứng chuyển động trong hệ điều hành để hiện ngay toàn bộ danh sách.
- Bấm vào bài tập để đọc mô tả, mở tệp đính kèm và liên kết hoặc chọn **Mở trên Courses** để xem bài gốc.
- Tác vụ nhắc hạn cũng báo **chủ đề mới trên diễn đàn** các môn (không tính reply). Lần chạy đầu báo các chủ đề đăng trong 24 giờ trước đó.
- Mỗi lần kiểm tra chỉ hiện **một** thông báo nổi; các mục mới từ các trang được gộp chung. Mỗi trang hết phiên có một lời nhắc đăng nhập riêng.
- Bấm vào thông báo nổi để mở ứng dụng: một mục thì hiện luôn nội dung, nhiều mục thì mở danh sách. Nếu ứng dụng đang mở thì dùng lại cửa sổ đó; việc đưa cửa sổ lên trước hiện chỉ làm được trên niri. Cần `notify-send` 0.8 trở lên.
- Bài tập mới không đặt hạn nộp cũng được báo một lần.
- Mở ứng dụng là thấy ngay danh sách của lần đồng bộ gần nhất, rồi được cập nhật ngầm. Thanh đồng bộ ghi lần app cập nhật danh sách và, nếu mới hơn, lần tác vụ nhắc hạn chạy nền kiểm tra xong gần nhất (tệp `last-check`). Khi cửa sổ đang mở, app tự làm mới danh sách theo chu kỳ chọn tại **Cài đặt → Đồng bộ → Tự làm mới mỗi (phút)** (5, 10, 15, 30 hoặc 60 phút, mặc định 5, lưu ở `sync-minutes`). Nó bỏ qua lượt đó khi bạn đang soạn hoặc nộp bài. Tác vụ nền vẫn được hẹn mỗi 5 phút nhưng chỉ hỏi Courses khi đã đủ chu kỳ này; nhắc việc cá nhân, lịch thi và tin trường vẫn kiểm tra mỗi 5 phút. Tác vụ nền không làm mới danh sách trong cửa sổ. Danh sách (tên bài, môn, hạn, trạng thái nộp, mô tả và liên kết; không có khóa đăng nhập) lưu tại `items.json` trong cùng thư mục với `notices.json`.
- Ô tìm kiếm tìm theo tên bài hoặc môn, không cần dấu, không cần đúng thứ tự từ, gõ tắt chữ đầu được (`csdl` ra Cơ sở dữ liệu) và bỏ qua lỗi gõ nhỏ khi không có gì khớp đúng. Gợi ý hiện bên dưới, chọn bằng chuột hoặc phím ↑ ↓ Enter.
- Nút chuông mở **Thông báo → Gần đây**, nhóm tối đa 200 thông báo mới nhất theo ngày, lưu tại `~/.local/share/courseflow/notices.json`. Bấm vào một thông báo để đọc nội dung ngay trong ứng dụng. Bấm biểu tượng ghim ở một thông báo để thêm nó vào **Đã ghim**, lưu riêng tại `~/.local/share/courseflow/pinned.json` (tối đa 50) và giữ nguyên dù thông báo đã rời khỏi danh sách gần đây. Bỏ ghim thì xoá khỏi tệp.
- **Cài đặt → Tự kiểm tra bản mới** hỏi GitHub một lần mỗi ngày (chỉ một yêu cầu công khai, không gửi dữ liệu cá nhân) và hiện banner khi có bản mới; ứng dụng không tự tải hay cài. Nút **Kiểm tra ngay** hỏi ngay. Trạng thái lưu trong hai tệp `update` và `update-off` ở thư mục cấu hình.
- **Cài đặt → Góp ý và báo lỗi** chỉ gửi khi bạn bấm **Gửi**: nội dung, cách liên hệ (nếu điền), phiên bản và hệ điều hành, qua Google Forms.
- Chọn ngày trên lịch nhỏ bên phải để lọc bài. Chọn lại ngày đó để bỏ lọc. Cửa sổ hẹp hiện lịch thành một dải tuần phía trên danh sách, bấm **Mở lịch tháng** để xem cả tháng.
- Nhấn `/` để tìm theo tên bài hoặc môn, có thể gõ không dấu. Nhấn `Esc` để đóng chi tiết, lịch lớn, Cài đặt hoặc xóa tìm kiếm.
- Hạn từ 00:00 đến 04:59 được chú thích thuộc đêm hôm trước, trong danh sách, hộp chi tiết và thông báo nhắc hạn.
- Ứng dụng mặc định dùng giao diện tối. Nút mặt trời hoặc mặt trăng lưu lựa chọn vào thư mục cấu hình người dùng tại `courseflow/theme`.

Ứng dụng lấy dữ liệu khi mở hoặc khi chọn **Làm mới**. Hạn nộp dùng giờ địa phương và trường `duedate` của bài, chưa tính gia hạn riêng. Bài không có hạn hoặc không nhận bài nộp được bỏ qua. Moodle trả danh sách bài trong một lần gọi. CourseFlow phân trang trên máy theo hạn nộp, mã bài và trang Courses. Ứng dụng chỉ kiểm tra trạng thái cho các bài đã nạp trong Lịch nộp. Ứng dụng kiểm tra bài nhóm theo kết quả chung của nhóm. Nếu chưa xác minh được, ứng dụng vẫn nhắc theo mốc đã chọn và đánh dấu **Cần kiểm tra**. Khi có cảnh báo, hãy đối chiếu trực tiếp trên Courses.

- **Deadline** có bộ lọc theo trạng thái. Bấm **Thêm việc** để đặt hạn cá nhân, mở lại việc để sửa, đánh dấu hoàn thành hoặc xoá. Việc cá nhân lưu trên máy, dùng chung mốc nhắc Deadline và không gửi lên Courses. Quiz có giờ đóng hiện khi Courses cấp quyền. Bấm để xem giờ mở, thời lượng nếu có và mở Quiz trong trình duyệt.
- **Tin trường** ưu tiên kết quả khớp tiêu đề, sau đó đến tên tệp. Dùng biểu tượng đánh dấu để lưu tối đa 30 tin, chuông để tạo nhắc việc và dấu trừ để ẩn tin. Vào **Tất cả** để hiện lại. Khi bấm chuông, app gợi ý hạn còn hiệu lực từ tiêu đề và 6.000 ký tự đầu của nội dung bài, kèm trích dẫn. Nếu có nhiều hạn, chọn một mốc. Các mốc đã qua nằm trong nhóm “Đã hết hạn” để đối chiếu, không thể chọn làm hạn nhắc. Nếu tin chỉ ghi ngày, nhập thêm giờ. Kiểm tra với **Xem tin gốc** rồi bấm **Thêm việc** để lưu. Để tìm kiếm khi đồng bộ, ứng dụng dùng `pdftotext` nếu có và chỉ đọc lớp chữ của 8 trang đầu trong PDF đầu tiên trên máy chủ trường (tối đa 3 MiB).
- **Hạn trong PDF**. Khi bấm chuông, CourseFlow kiểm tra tối đa 4 tệp công khai của trường hoặc Google Drive, mỗi tệp tối đa 12 MiB và 8 trang đầu. Ứng dụng ưu tiên tên tệp khớp chương trình hoặc khóa khi có thông tin, bỏ qua thư mục Drive và không yêu cầu đăng nhập Google. Nếu lớp chữ thiếu hoặc bị lỗi, Tesseract đọc từng trang bằng tiếng Việt trên máy. Mở liên kết bên cạnh gợi ý để đối chiếu ngày, giờ và đối tượng áp dụng, nhất là với bảng hoặc bản quét. OCR có thể đọc sai. Không có gợi ý thì nhập hạn thủ công.
- **Bộ nhớ đệm PDF**. Ứng dụng giữ chữ và thông tin nguồn trong `news-ocr.json` (tối đa 10 MB), dùng lại trong 7 ngày và loại dữ liệu cũ khi cập nhật. Không lưu PDF hoặc ảnh trang. Chọn **Đăng xuất và xoá dữ liệu trên máy** để xoá bộ nhớ đệm.
- **Tài khoản và dữ liệu** trong Cài đặt cho phép đăng xuất từng nguồn hoặc tất cả. Ứng dụng đóng sau khi xác nhận. Đăng xuất giữ việc cá nhân và tin đã lưu. Chọn **Đăng xuất và xoá dữ liệu trên máy** để xoá cả hai mà vẫn giữ ứng dụng. Phiên trong trình duyệt không thay đổi.
- **Thông báo** cho phép lọc theo nguồn, đánh dấu đã đọc, ghim và xoá từng thông báo khỏi Gần đây (bản đã ghim vẫn giữ). Chấm xanh báo còn tin chưa đọc.

Đọc PDF là tuỳ chọn. CourseFlow kèm mô hình tiếng Việt của [tessdata_fast](https://github.com/tesseract-ocr/tessdata_fast) và ghi `vie.traineddata` vào thư mục dữ liệu lần đầu cần OCR. Trên Linux, ứng dụng tìm `pdftotext`, `pdftoppm` và `tesseract` trong `/usr/bin` (gói `poppler-utils` và `tesseract-ocr` trên Ubuntu, `poppler` và `tesseract` trên Arch). Trên macOS, ứng dụng dùng PDFKit và Vision có sẵn trong hệ điều hành. Bộ cài Windows chứa Tesseract, Poppler và các DLL cần thiết trong `pdf-tools` cạnh `CourseFlow.exe`. Ứng dụng ưu tiên bản đi kèm, không yêu cầu người dùng sửa PATH hoặc cài thêm phần mềm. Tác vụ nền lưu nội dung trang tin đầu trong `news-front.json` để không tải lại khi mở ứng dụng.

## Tuỳ chỉnh thông báo

Bấm **chuông → Tuỳ chỉnh** hoặc **Cài đặt → Thông báo**. Bấm tên nhóm có mũi tên để xem chi tiết. Dùng công tắc bên phải để bật hoặc tắt từng nguồn. Tắt **Nhận thông báo** vẫn giữ các lựa chọn trước đó. Lựa chọn tự lưu trong `alerts.json` ở thư mục cấu hình. Chế độ xem trước không ghi thay đổi.

- **Cân bằng** là mặc định. Nhắc hạn nộp trước 24 giờ, nhắc thi trước 24 giờ và 2 giờ, báo chủ đề diễn đàn mới và tin học vụ, học bổng, học phí, tốt nghiệp trong **Dành cho bạn**.
- **Tối giản** chỉ bật Deadline và Lịch thi. **Đầy đủ** bật Deadline, Lịch thi, Tin trường và Diễn đàn, tất cả chủ đề và mọi mốc nhắc. Ba chế độ không đổi nhóm **Thay đổi lịch**. Có thể chọn nhiều mốc. Muốn bỏ mốc cuối cùng, tắt **Sắp đến hạn** hoặc **Sắp đến giờ thi**.
- **Tin trường** kiểm tra trang tin mới nhất mỗi 30 phút khi tác vụ nền chạy. Lần đầu chỉ ghi nhận các tin đã có. Từ khoá trong tiêu đề, nội dung đã lập chỉ mục và tên tệp được so khớp không dấu, phân cách bằng dấu phẩy. Tin khớp một từ khoá được báo kể cả ngoài bộ lọc, miễn là nhóm Tin trường đang bật.
- **Lịch thi** dùng ca đã xác định hoặc giờ thi riêng và bỏ qua các kỳ thi đã ẩn. Tác vụ nền dùng lại lịch đã lưu, kiểm tra nguồn khi lịch quá 12 giờ. Khi mới bật, các ca có sẵn chỉ được nhắc nếu đến mốc đã chọn.
- **Giờ yên lặng** mặc định tắt. Khi bật, thông báo chỉ vào **Gần đây**. Tuỳ chọn ngoại lệ cho phép hiện thông báo đã chọn khi còn tối đa 1 giờ trước hạn nộp hoặc 2 giờ trước ca thi. Ngoại lệ không tự thêm mốc nhắc.

## Đăng nhập và kiểm tra bằng terminal

Trong `apps/desktop`, các lệnh `--live`, `--login` và `--token` nhận tham số `fit`, `hcmus` hoặc `ctda` (mặc định là `fit`).

```sh
cargo run --locked -- --live fit
cargo run --locked -- --live hcmus
cargo run --locked -- --live ctda
```

1. Nếu chưa có khóa đã lưu, ứng dụng mở trang Courses đã chọn. Dùng đúng tài khoản và phương thức đăng nhập bạn thường dùng, ví dụ Microsoft 365.
2. Chỉ xác nhận mở CourseFlow khi bạn vừa yêu cầu đăng nhập. Giữ terminal mở trong lúc chờ, tối đa ba phút. Không chia sẻ URL trả về, ảnh thanh địa chỉ hoặc token.
3. CourseFlow kiểm tra thông tin tài khoản bằng `core_webservice_get_site_info` và danh sách bài bằng `mod_assign_get_assignments` trước khi lưu khóa riêng cho từng trang. Tài khoản chưa có bài hoặc chỉ có bài nhóm vẫn kết nối được.

Lần sau `--live` dùng lại khóa đã lưu. Khi Moodle trả về `invalidtoken`, ứng dụng thử đăng nhập qua trình duyệt một lần. Lỗi mạng và lỗi quyền truy cập không kích hoạt đăng nhập lại.

- `--login` chủ động đăng nhập lại. Nếu thành công, khóa mới thay thế khóa của trang đã chọn.
- `--token` giữ cách nhập token thủ công cho một lần chạy, không lưu.
- `--demo` dùng dữ liệu giả lập, không cần mạng sau khi biên dịch.
- `cargo test --locked` chạy kiểm thử ngoại tuyến.
- `cargo test --locked live_read_only -- --ignored --nocapture` kiểm tra dữ liệu thực bằng phiên đã lưu và chỉ in số liệu tổng hợp.

## Tích hợp Linux

Lần đăng nhập qua trình duyệt đầu tiên tạo `io.courseflow.Login.desktop` trong thư mục ứng dụng của người dùng và đăng ký riêng `courseflow://`. Nếu ứng dụng khác đã đăng ký giao thức này, CourseFlow dừng lại. Chỉ tiến trình đang chờ đúng phiên mới nhận phản hồi qua D-Bus.

Trang `courses.hcmus.edu.vn` bỏ qua `courseflow://` và luôn trả về `moodlemobile://`, nên khi đăng nhập HCMUS hoặc CTĐA, ứng dụng đăng ký thêm `moodlemobile://`, chỉ khi chưa có ứng dụng nào khác giữ nó.

Luồng đăng nhập phụ thuộc vào cấu hình Moodle tại trường. Nếu Moodle chỉ cho phép ứng dụng chính thức, không chuyển tiếp liên kết thủ công và không đặt lại khóa của điện thoại. Liên hệ quản trị viên để hỏi về quyền Web Services cho ứng dụng riêng.

CourseFlow không đọc dữ liệu hồ sơ Brave. Moodle trả khóa qua URI nên trình duyệt và hệ thống mở liên kết có thể xử lý dữ liệu nhạy cảm. Ứng dụng không in URI, token hoặc nội dung bài tập. Yêu cầu REST chỉ gửi tới courses.fit.hcmus.edu.vn, courses.hcmus.edu.vn hoặc courses.ctda.hcmus.edu.vn qua HTTPS và không theo chuyển hướng.

## Nộp bài

1. Trong **Deadline**, mở bài cần nộp rồi chọn **Nộp bài**. CourseFlow kiểm tra phiên đăng nhập và quyền của bài trên Courses.
2. Chọn tệp trên máy, kéo thả nếu hệ thống hỗ trợ hoặc nhập nội dung. Có thể dán liên kết vào ô văn bản khi giảng viên cho phép. Tổng dung lượng tệp tối đa 128 MiB, tính cả tệp giữ lại. Giới hạn của bài có thể thấp hơn.
3. Xem lại nội dung, tệp cũ, tệp mới và tệp sẽ bỏ. Đọc cam kết nếu có. Bài nhóm thay đổi nội dung đã lưu cần hai xác nhận riêng. Nếu mỗi thành viên phải xác nhận, bạn chỉ xác nhận cho mình.
4. Lưu nháp khi được phép hoặc nộp chính thức. Với bài không có bản nháp, lưu có thể nộp ngay. Nếu mạng gián đoạn, tệp tạm hoặc bản nháp có thể đã lên Courses. Kiểm tra lại trước khi thử lần nữa.

Chọn **Mở trên Courses** nếu bài dùng tiện ích chưa hỗ trợ, tệp nhúng, giới hạn thời gian làm bài hoặc yêu cầu cam kết mà ứng dụng không thể gửi. Thành viên khác có thể sửa bài nhóm cùng lúc. Hãy đối chiếu bản cuối trên Courses.

Dùng `--preview` để thử màn soạn và duyệt bằng dữ liệu mẫu. Chế độ này không gửi bài.

### Biểu mẫu FIT

Với bài dùng `fitnhom` (chọn cá nhân hoặc nhóm), bấm **Nộp bài** sẽ mở thẳng biểu mẫu trong trình duyệt, dùng phiên đăng nhập sẵn có của trình duyệt. Trên Courses, chọn **Em làm một mình** hoặc **Bài nhóm**, đính kèm bài và xác nhận cam kết. Với bài nhóm, tìm từng thành viên bằng MSSV hoặc họ tên. FIT có thể tải tệp lên ngay khi bạn chọn. Sau khi nộp, đồng bộ lại CourseFlow để cập nhật trạng thái.

Bài yêu cầu cam kết ngay khi lưu cũng làm trên Courses, qua nút **Mở biểu mẫu nộp bài**. Nếu AI đã chuẩn bị bài, CourseFlow không tự mở trình duyệt mà hiển thị tên tệp gợi ý và cho bạn sao chép nội dung trước. MCP trả trạng thái `requires_courses` cho các trường hợp này. Các bài dùng được API, kể cả HCMUS, giữ nguyên cách nộp.

## Kết nối AI (MCP)

Mở CourseFlow bình thường và giữ cửa sổ đang chạy. Trong **Cài đặt → Kết nối AI (MCP)**, bật kết nối và chọn từng quyền. Mặc định mọi quyền đều tắt. Mỗi ứng dụng AI chạy dưới tài khoản máy tính của bạn có thể sử dụng các quyền này qua CourseFlow. Nhà cung cấp AI có thể xử lý dữ liệu trả về. Chỉ bật những quyền cần thiết.

Nút **Chép cấu hình** trên trang đó chép đoạn cấu hình đã điền sẵn đường dẫn tới bản CourseFlow đang chạy. Dán vào phần máy chủ MCP của ứng dụng AI (Claude Desktop: Settings → Developer → Edit Config) rồi khởi động lại ứng dụng AI. Nếu tự viết, máy chủ là kiểu stdio với đối số `--mcp`, như ví dụ Linux dưới đây. Trên Windows, chọn tệp CourseFlow.exe trong thư mục Programs/CourseFlow của LocalAppData. Trên macOS, dùng `/Applications/CourseFlow.app/Contents/MacOS/CourseFlow`.

```json
{
  "mcpServers": {
    "courseflow": {
      "command": "/home/USERNAME/.local/bin/courseflow-poc",
      "args": ["--mcp"]
    }
  }
}
```

| Công cụ | Quyền |
| --- | --- |
| `list_assignments` | Liệt kê bài còn hạn trên các trang đang bật, kèm mã bài, môn, hạn và trạng thái gần nhất. |
| `get_assignment` | Đọc yêu cầu bằng mã `id` từ danh sách. |
| `prepare_submission` | Đề xuất nội dung `text` và tên tệp `files` cho bài có mã `id`. Bạn chọn tệp thật và xác nhận trong CourseFlow. |
| `list_schedule_notices` | Trả các buổi học hằng tuần từ `portal.json` và tối đa 30 tin diễn đàn gần đây, mỗi tin có `notice_id`; liên kết trong nội dung bị ẩn. |
| `propose_schedule_change` | Ghi một đề xuất `code`, `kind` (`off`/`makeup`/`room`/`exam`), `date`, `quote` (và `start`/`end`, `room`, `lasting`, `notice_id`; ca thi cần `start` và `label` như "Vấn đáp") vào hàng chờ `lesson-proposals.json`. Mã môn phải có trong thời khoá biểu. Đề xuất luôn chờ bạn xác nhận ở **Hôm nay**, không tự áp dụng. |

Chỉ mở một yêu cầu duyệt tại một thời điểm. Yêu cầu có hiệu lực 5 phút, tối đa 256 KiB. Trạng thái `pending` nghĩa là đang chờ bạn duyệt. Để tra cứu yêu cầu gần nhất trong cùng phiên, gọi `prepare_submission` chỉ với `request_id` đã nhận. Nếu kết quả là `unverified`, mở bài trên Courses để kiểm tra.

Tắt quyền trong Cài đặt để ngăn yêu cầu mới. Thao tác đã gửi tới trường không thể thu hồi bằng công tắc này. Khởi động lại kết nối trong ứng dụng AI nếu danh sách công cụ chưa cập nhật. Không dán mật khẩu hoặc mã đăng nhập vào cấu hình AI.
