# Lumus

**Hôm nay học phòng nào, tối nay nộp gì?** Lumus gom lịch học, deadline, lịch thi, tài liệu và tin trường cho sinh viên HCMUS. Ứng dụng miễn phí, chạy trên máy tính và Android.

[Tải về](#tải-về) | [Xem video](https://lumus-app.vercel.app/#demo) | [Bắt đầu](#bắt-đầu) | [Hỏi đáp](#hỏi-đáp)

![Hôm nay lúc 12 giờ 20. Còn 20 phút tới tiết Kỹ năng mềm ở E202, tối có hai bài cần nộp.](docs/today.png)

*Ảnh chụp từ ứng dụng thật với dữ liệu mẫu.*

## Tải về

| Máy của bạn | Bản cài |
| --- | --- |
| Windows 10 hoặc 11, 64 bit | [Lumus-Setup.exe](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-Setup.exe) |
| macOS 12 trở lên, chip Apple từ M1 | [Lumus-macOS.dmg](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-macOS.dmg) |
| Linux x86_64 | [Flatpak](https://shinkiisme.github.io/Lumus/Lumus.flatpakref) hoặc [tar.gz](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-Linux-x86_64.tar.gz) |
| Android 8.0 trở lên | [APK arm64](https://github.com/Shinkiisme/Lumus/releases/download/android-v0.13.0/lumus-android-0.13.0-arm64-v8a.apk) cho đa số điện thoại, [bản x86_64](https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.13.0) |

Bản phát hành cho [máy tính](https://github.com/Shinkiisme/Lumus/releases/latest) và [android-v0.13.0](https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.13.0) có tệp `SHA256SUMS` để đối chiếu. Windows và macOS có thể cảnh báo về nhà phát hành. APK được cài trực tiếp ngoài Google Play. Nếu mã kiểm tra khác, đừng mở tệp.

Xem [hướng dẫn cài trên máy tính](apps/desktop/README.md#cài-đặt) hoặc [cài trên Android](apps/android/README.md#cài-đặt) nếu máy hiện cảnh báo.

## Bắt đầu

Chọn **Xem thử trước** nếu bạn muốn thử mà chưa đăng nhập.

1. Chọn khoa và chương trình nếu được hỏi. Chọn **Đăng nhập Courses** hoặc **Để sau**. Khi cần thêm trang trên máy tính, mở **Cài đặt → Đồng bộ → Courses HCMUS**. Trên Android, mở **Cài đặt → Courses**. Lumus hỗ trợ [FIT](https://courses.fit.hcmus.edu.vn), [HCMUS](https://courses.hcmus.edu.vn) và [CTĐA](https://courses.ctda.hcmus.edu.vn).
2. Lấy thời khoá biểu từ **Portal** mỗi học kỳ. Trên máy tính, vào **Cài đặt → Đồng bộ → Thêm nguồn**. Trên Android, vào **Cài đặt → Google và Portal**. Đăng nhập trên trang trường và tự giải CAPTCHA nếu có.
3. Mở **Hôm nay** để kiểm tra phòng và giờ học. Chọn **Bật nhắc** nếu muốn nhận thông báo trước hạn. Bạn có thể đổi mốc nhắc và giờ yên lặng trong **Cài đặt**.

## Từ giờ học đến giờ nộp bài

### Hôm nay và Lịch

**Đóm** đứng trên vạch giờ. Kéo vạch xuống để làm mới, giữ Đóm rồi thả để đổi nền sáng tối. Đổi **Nền tối** hoặc tắt Đóm trong **Cài đặt**. Trên máy tính, hai công tắc nằm trong **Chung**.

Khi thầy cô báo đổi phòng trên diễn đàn, mở buổi học để xem tin gốc. Có thay đổi được áp dụng ngay và có thể **Hoàn tác**. Nếu thấy **Cần bạn xác nhận**, chọn **Thêm vào lịch** hoặc **Bỏ qua**.

![Kỹ năng mềm đổi từ E105 sang E202. Buổi học bù đang chờ xác nhận.](docs/today-change.png)

Nếu một thông báo của trường ảnh hưởng đến nhiều buổi, Lumus gom chúng vào một thẻ. Chỉ khi bạn chọn **Thêm vào lịch**, lịch mới đổi. Nếu chi tiết nằm trong tệp, hãy mở tin gốc để kiểm tra. Xem [Lumus đọc được những thông báo nào](docs/school-notices.md).

![Một thông báo nghỉ của trường gộp ba buổi học vào một thẻ chờ xác nhận](docs/school-notice.png)

Trong **Lịch**, xem hạn nộp dưới từng ngày của tuần hoặc chuyển sang tháng. Chọn **Hiện buổi nghỉ** để xem lại buổi đã ẩn. Mở **Xem tất cả ca thi** để chọn lớp và đối chiếu lịch gốc.

![Lịch tuần với hạn nộp và ca thi Cấu trúc dữ liệu ở C32](docs/planner.png)

Trên Windows, macOS và Linux, bật **Cài đặt → Chung → Lịch trên màn hình nền** để xem tuần khi đóng cửa sổ chính. Bấm một buổi để mở lịch hoặc chọn **Thêm hạn** để ghi việc riêng. Lịch này tự mở khi bạn đăng nhập máy. Bản Flatpak không có tuỳ chọn này.

![Lịch tuần trên màn hình nền với giờ học và việc đến hạn](docs/desktop-week.png)

### Sửa lịch, gõ hoặc nói để nhờ Lumus

Mở buổi học hoặc ca thi và chọn **Sửa**. Chọn ngày trên lịch tháng, đổi giờ, phòng hoặc lời nhắc. Với bài Courses, chọn **Đặt mốc của bạn** và **Nhắc thêm trước** nếu cần. Hạn thật vẫn hiện và vẫn là giờ chốt nộp bài.

Trên máy tính, mở **Hỏi Lumus** bằng nút **Hỏi** hoặc **Ctrl+K**. Trên điện thoại, chạm biểu tượng Đóm ở góc dưới bên phải. Gõ hoặc nói “dời Kỹ năng mềm sang thứ sáu 1 giờ chiều”. Xem lại ngày giờ trên thẻ rồi chọn **Đồng ý**, **Sửa** hoặc **Thôi**. Bạn cũng có thể nhờ kết thúc hoặc mở lại một môn. Mỗi lần chỉ nên nhờ một việc. Lưu nhầm thì chọn **Hoàn tác**.

| Nhờ bằng một câu | Tự sửa bằng tay |
| --- | --- |
| ![Thẻ dời Kỹ năng mềm sang thứ Sáu 13 giờ, có nút Đồng ý, Sửa và Thôi](docs/command-card.png) | ![Khung sửa buổi học với ngày, giờ, phòng và lời nhắc](docs/edit-lesson.png) |

Lumus chỉ đổi lịch khi bạn xác nhận. Ứng dụng không nhắn giảng viên, nộp bài hay đăng ký học phần thay bạn. Xem [cách Lumus đọc yêu cầu](docs/command-reader.md).

### Deadline và nộp bài

Bấm vòng tròn cạnh bài để đánh dấu đã xong và ngừng nhắc trên máy này. **Dấu tích không gửi bài lên Courses.** Chọn **Hoàn tác** ngay trên thông báo hoặc mở **Đã xong** để bỏ dấu.

![Đã xong Lab 05 và nút Hoàn tác](docs/completed.png)

Để gửi bài, mở bài trong **Deadline**, chọn **Nộp bài**, thêm tệp hoặc nội dung, xem lại rồi xác nhận. Nếu chưa rõ trường đã nhận chưa, kiểm tra trên Courses trước khi thử lại. Bài Classroom nộp trên Classroom.

| Xem hạn và mở bài | Kiểm tra trước khi gửi |
| --- | --- |
| ![Bài Lab 05 đến hạn lúc 21 giờ](docs/home-light.png) | ![Bước duyệt bài Lab 05 với ô xác nhận](docs/submit-review.png) |

### Môn học và tài liệu

Nếu đã học buổi cuối nhưng còn chờ thi, mở môn và chọn **Không còn buổi học**. Lumus ẩn các buổi còn lại, vẫn giữ ca thi, hạn nộp và tài liệu. **Đã nghỉ học** nghĩa là môn có thể còn việc phải làm. Nếu môn không thi, chọn **Kết thúc hẳn** khi nút này hiện ra. Chọn **Mở lại môn** để khôi phục lịch.

Lumus kiểm tra tài liệu và liên kết khoảng 30 phút một lần khi tác vụ nền chạy. Lần đầu chỉ ghi nhận những gì đã có. Sau đó, chọn **Tài liệu mới → Mở môn học** để tìm mục **Mới** hoặc **Đã cập nhật**. Tệp Courses đã tải có thể xem khi mất mạng.

Trong **Google Classroom**, quyền đọc tài liệu và bài đăng là tuỳ chọn. Mở tài liệu, bài đăng và tệp đính kèm của lớp đang theo dõi trong trình duyệt.

| Thông báo từ Courses | Tài liệu lớp trên Android |
| --- | --- |
| ![Thông báo Bài giảng SQL và nút Mở môn học](docs/materials.png) | <img src="docs/android-subject-classroom.png" width="245" alt="Tệp Courses và liên kết Classroom trong môn Lập trình nâng cao"> |

### Tin trường và Hỏi Lumus

Chọn chủ đề trong **Tin trường**. Mục **Sắp hết hạn** đưa những tin cần làm sớm lên đầu. Chọn tiêu đề ngắn để đọc cả bài, kể cả bảng. Bấm **Nhắc tôi**, đối chiếu ngày giờ với bài gốc rồi mới lưu. Hạn tìm được trong bài đăng chỉ là gợi ý.

![Tin trường với bài đăng ký học phần đang mở và nút Nhắc tôi](docs/news.png)

Mở **Hỏi Lumus** rồi thử “Mai học gì?”. Bạn có thể hỏi về buổi đổi phòng, giờ trùng nhau, lời nhắc hoặc cách dùng Lumus. Nếu chưa có dữ liệu, hãy kiểm tra kết nối rồi làm mới. Khi đã có dữ liệu nhưng không còn bài cần nộp, Lumus sẽ báo rõ.

Để nói thay vì gõ, bấm micro. Lần đầu, Lumus hỏi trước khi tải bộ nghe. Trên điện thoại, câu được gửi khi bạn nói xong. Trên máy tính, chữ hiện vào ô để bạn xem lại, bấm micro lần nữa nếu muốn gửi luôn. Dùng **Quét** để đọc ảnh hoặc văn bản trên máy. Kiểm tra ngày giờ trước khi lưu.

| Hạn chờ bạn xác nhận | Hỏi phòng học ngày mai |
| --- | --- |
| ![Gợi ý hạn 21 giờ và hai lựa chọn Thêm hạn hoặc Bỏ qua](docs/suggestion.png) | ![Câu trả lời kèm giờ và phòng B11](docs/chat.png) |

Trước khi nộp, **Kiểm tra bài nộp** so tên tệp bạn chọn với yêu cầu trong đề và nói chỗ còn thiếu. Bạn vẫn là người quyết định gửi.

| Quét một thông báo | Kiểm tra trước khi nộp |
| --- | --- |
| ![Kết quả quét ghi việc cần làm lúc 11 giờ ngày 6 tháng 1](docs/scan-result.png) | ![Xem lại bài nộp, còn thiếu báo cáo PDF](docs/submit-check.png) |

## Quyền riêng tư và dữ liệu

Lumus kết nối trực tiếp với trường. Không có máy chủ Lumus, quảng cáo hay theo dõi hành vi. Dữ liệu học tập và phiên đăng nhập được lưu trên thiết bị. Giọng nói không được lưu hay gửi đi. Ứng dụng hỏi GitHub về bản mới và danh mục học vụ, và tải bộ nghe tiếng Việt từ Hugging Face nếu bạn dùng micro.

Bạn chọn có kết nối Google hay không. Google Calendar chỉ đồng bộ các nhóm được bật trong lịch Lumus. Góp ý gửi qua Google Forms khi bạn bấm **Gửi**. [Kết nối AI qua MCP](apps/desktop/README.md#kết-nối-ai-mcp) trên máy tính mặc định tắt. Nếu bạn bật, nhà cung cấp trợ lý có thể xử lý dữ liệu bạn cấp quyền.

Xem [chính sách quyền riêng tư](https://lumus-app.vercel.app/privacy) và [điều khoản](https://lumus-app.vercel.app/terms).

## Hỏi đáp

**Không thấy bài hoặc chưa được nhắc?** Kiểm tra đúng trang Courses, bỏ bộ lọc và làm mới. Kiểm tra quyền thông báo, mốc nhắc và giờ yên lặng. Máy tắt hoặc hạn chế chạy nền có thể làm nhắc việc bị trễ.

**Dùng iPhone được không?** Chưa có ứng dụng iPhone. Trên máy tính, kết nối [Google Calendar](apps/desktop/README.md#google-calendar), bật nhóm cần xem rồi mở lịch Lumus trên iPhone bằng cùng tài khoản. Máy tính cần bật và có mạng để đồng bộ thay đổi. Bài Classroom không xuất sang Calendar.

**Dùng khi mất mạng được không?** Bạn vẫn xem được dữ liệu đã tải, mở tệp Courses đã lưu và nhờ Lumus sửa lịch. Để lấy tin mới hay gửi bài, bạn cần mạng.

**Cập nhật thế nào?** Cài đè để giữ dữ liệu. Trên máy tính, mở **Cài đặt → Cập nhật**. Trên Android, chọn **Cập nhật ngay** khi có bản mới hoặc chạm số phiên bản ở cuối trang **Cài đặt** để kiểm tra. Từ Android 0.11.1 trở về trước, lần này ứng dụng báo tệp vượt dung lượng. Chạm **Mở trang tải** rồi cài đè, dữ liệu vẫn còn.

**Muốn gỡ Lumus?** Xem cách [gỡ trên máy tính](apps/desktop/README.md#gỡ-cài-đặt) hoặc [xoá dữ liệu Android](apps/android/README.md#xoá-dữ-liệu). Bài đã gửi cho trường và lịch trên Google vẫn còn.

## Tìm hiểu thêm

- [Máy tính, phím tắt và cách dựng ứng dụng](apps/desktop/README.md)
- [Android, quyền ứng dụng và cách dựng APK](apps/android/README.md)
- [Báo lỗi trên GitHub](https://github.com/Shinkiisme/Lumus/issues) hoặc [gửi góp ý](https://forms.gle/4F2mvPikN7YsbHBB6)

Lumus do [Shinkii](https://github.com/Shinkiisme) viết và duy trì. Đây là dự án cá nhân, không phải ứng dụng chính thức của HCMUS. [Apache 2.0](LICENSE) | [Giấy phép phông chữ](apps/desktop/assets/OFL.txt)
