# Lumus

**Hôm nay học phòng nào, tối nay nộp gì?** Lumus gom lịch học, deadline, lịch thi, tài liệu và tin trường cho sinh viên HCMUS. Ứng dụng miễn phí, chạy trên máy tính và Android.

[Tải về](#tải-về) | [Xem video](https://lumus-app.vercel.app/#demo) | [Bắt đầu](#bắt-đầu) | [Hỏi đáp](#hỏi-đáp)

![Hôm nay lúc 12 giờ 20. Còn 20 phút tới tiết Kỹ năng mềm ở E202, tối có hai bài cần nộp.](docs/today.png)

*Ảnh chụp từ ứng dụng thật với dữ liệu mẫu.*

## Lệnh ngoại tuyến trong bản đang phát triển

Trên desktop và Android, **Hỏi Lumus** dùng bộ đọc E5 có sẵn trong bản cài. Bạn có thể nhập “thêm việc mua sách tối mai 8h” khi không có mạng. Đọc kỹ tên việc, ngày và giờ trước khi đồng ý. Khi có nhiều cách hiểu, Lumus đưa ra tối đa ba lựa chọn. Trên desktop, bấm vào một cách có thể lưu ngay nếu thẻ mô tả đủ một thay đổi và không có cảnh báo. Chọn bằng số hoặc dùng Android thì cần xác nhận thêm.

Mỗi lần lưu đều có **Hoàn tác**. Nếu lịch vừa đồng bộ và nội dung đã đổi, hãy xem lại thẻ. Khi bộ đọc gặp lỗi, Lumus giữ nguyên lịch và vẫn cho phép sửa thủ công. Chức năng này chưa có trong bản phát hành ở dưới.

Khi mô phỏng xác nhận trên 620 câu tổng hợp, cách đầu đúng 64,0% và có ít nhất một cách đúng ở 66,5% số câu. Phép đo này bỏ qua chữ hoa và dấu ở tên việc mới. Xem [cách chấm, dung lượng và RAM](docs/command-reader.md).

## Tải về

| Máy của bạn | Bản cài |
| --- | --- |
| Windows 10 hoặc 11, 64 bit | [Lumus-Setup.exe](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-Setup.exe) |
| macOS 12 trở lên, chip Apple từ M1 | [Lumus-macOS.dmg](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-macOS.dmg) |
| Linux x86_64 | [Flatpak](https://shinkiisme.github.io/Lumus/Lumus.flatpakref) hoặc [tar.gz](https://github.com/Shinkiisme/Lumus/releases/latest/download/Lumus-Linux-x86_64.tar.gz) |
| Android 8.0 trở lên | [APK arm64](https://github.com/Shinkiisme/Lumus/releases/download/android-v0.11.1/lumus-android-0.11.1-arm64-v8a.apk) cho đa số điện thoại, [bản x86_64](https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.11.1) |

Bản phát hành cho [máy tính](https://github.com/Shinkiisme/Lumus/releases/latest) và [android-v0.11.1](https://github.com/Shinkiisme/Lumus/releases/tag/android-v0.11.1) có tệp `SHA256SUMS` để đối chiếu. Windows và macOS có thể cảnh báo về nhà phát hành. APK được cài trực tiếp ngoài Google Play. Nếu mã kiểm tra khác, đừng mở tệp.

Xem [hướng dẫn cài trên máy tính](apps/desktop/README.md#cài-đặt) hoặc [cài trên Android](apps/android/README.md#cài-đặt) nếu máy hiện cảnh báo.

## Bắt đầu

Năm phút đầu, bạn có thể thử ngay với **Xem thử trước** hoặc kết nối tài khoản của mình.

1. Chọn khoa và chương trình nếu được hỏi. Chọn **Đăng nhập Courses** hoặc **Để sau**. Khi cần thêm trang trên máy tính, mở **Cài đặt → Đồng bộ → Courses HCMUS**. Trên Android, mở **Cài đặt → Courses**. Lumus hỗ trợ [FIT](https://courses.fit.hcmus.edu.vn), [HCMUS](https://courses.hcmus.edu.vn) và [CTĐA](https://courses.ctda.hcmus.edu.vn).
2. Lấy thời khoá biểu từ **Portal** mỗi học kỳ. Trên máy tính, vào **Cài đặt → Đồng bộ → Thêm nguồn**. Trên Android, vào **Cài đặt → Google và Portal**. Đăng nhập trên trang trường và tự giải CAPTCHA nếu có.
3. Mở **Hôm nay** để kiểm tra phòng và giờ học. Chọn **Bật nhắc** nếu muốn nhận thông báo trước hạn. Bạn có thể đổi mốc nhắc và giờ yên lặng trong **Cài đặt**.

## Từ giờ học đến giờ nộp bài

### Hôm nay và Lịch

**Đóm** là chú đom đóm trên vạch giờ. Chạm thử, giữ rồi thả để đổi nền sáng tối, hoặc kéo vạch xuống để làm mới. Bạn có thể tắt Đóm ở **Cài đặt → Chung**.

Khi lớp đổi phòng, mở buổi học để xem tin gốc. Có thay đổi được áp dụng ngay và có thể **Hoàn tác**. Nếu thấy **Cần bạn xác nhận**, chọn **Thêm vào lịch** hoặc **Bỏ qua**.

Trên bản đang phát triển, Lumus còn đọc thông báo chung của trường và khoa: nghỉ học, đổi phòng, dời buổi, học bù, học trực tuyến và đổi lịch thi. Mỗi thông báo là một thẻ liệt kê các buổi của bạn bị ảnh hưởng. Lịch chỉ đổi sau khi bạn đồng ý. Khi chi tiết chỉ có trong tệp đính kèm, thẻ nhắc bạn mở thông báo. Xem [cách đọc và kết quả đo](docs/school-notices.md).

![Kỹ năng mềm đổi từ E105 sang E202. Buổi học bù đang chờ xác nhận.](docs/today-change.png)

Mở **Lịch** để xem theo tuần hoặc tháng. Chọn **Xem tất cả ca thi** để đối chiếu với lịch gốc và chọn lớp nếu Lumus chưa khớp được ca.

![Lịch tuần với ca thi Cấu trúc dữ liệu vào sáng thứ Năm ở C32](docs/planner.png)

### Deadline và nộp bài

Bấm vòng tròn cạnh bài để đánh dấu đã xong và ngừng nhắc trên máy này. **Dấu tích không gửi bài lên Courses.** Mở **Đã xong** để hoàn tác dấu bạn tự đặt.

Để gửi bài, mở bài trong **Deadline**, chọn **Nộp bài**, thêm tệp hoặc nội dung, xem lại rồi xác nhận. Nếu chưa rõ trường đã nhận chưa, kiểm tra trên Courses trước khi thử lại. Bài Classroom nộp trên Classroom.

| Xem hạn và mở bài | Kiểm tra trước khi gửi |
| --- | --- |
| ![Bài Lab 05 đến hạn lúc 21 giờ](docs/home-light.png) | ![Bước duyệt bài Lab 05 với ô xác nhận](docs/submit-review.png) |

### Môn học và tài liệu

Lumus kiểm tra tài liệu và liên kết khoảng 30 phút một lần khi tác vụ nền chạy. Lần đầu chỉ ghi nhận những gì đã có. Sau đó, chọn **Tài liệu mới → Mở môn học** để tìm mục **Mới** hoặc **Đã cập nhật**. Tệp Courses đã tải có thể xem khi mất mạng.

Trong **Google Classroom**, quyền đọc tài liệu và bài đăng là tuỳ chọn. Mở tài liệu, bài đăng và tệp đính kèm của lớp đang theo dõi trong trình duyệt.

| Thông báo từ Courses | Tài liệu lớp trên Android |
| --- | --- |
| ![Thông báo Bài giảng SQL và nút Mở môn học](docs/materials.png) | <img src="docs/android-subject-classroom.png" width="245" alt="Tệp Courses và liên kết Classroom trong môn Lập trình nâng cao"> |

### Tin trường và Hỏi Lumus

Chọn **Nhắc tôi** trong một tin trường, kiểm tra ngày giờ rồi chọn **Thêm việc**. Với hạn đọc từ bài đăng trong thông báo, xem đoạn trích rồi chọn **Thêm hạn**. Lumus chỉ gợi ý. Bạn quyết định có lưu hay không.

![Tin trường với bài đăng ký học phần đang mở và nút Nhắc tôi](docs/news.png)

Bấm nút **Hỏi** ở góc trên bên phải trên máy tính, hoặc biểu tượng Hỏi Lumus ở góc dưới bên phải trên Android, rồi hỏi “Mai học gì?”. Bấm nút micro để nói thay vì gõ, giọng nói được xử lý ngay trên máy. Dùng **Quét** để đọc ảnh hoặc văn bản trên máy. Luôn kiểm tra ngày giờ với tin gốc.

| Hạn chờ bạn xác nhận | Hỏi phòng học ngày mai |
| --- | --- |
| ![Gợi ý hạn 21 giờ và hai lựa chọn Thêm hạn hoặc Bỏ qua](docs/suggestion.png) | ![Câu trả lời kèm giờ và phòng B11](docs/chat.png) |

Trước khi nộp, **Kiểm tra bài nộp** so tên tệp bạn chọn với yêu cầu trong đề và nói chỗ còn thiếu. Bạn vẫn là người quyết định gửi.

| Quét một thông báo | Kiểm tra trước khi nộp |
| --- | --- |
| ![Kết quả quét ghi việc cần làm lúc 11 giờ ngày 6 tháng 1](docs/scan-result.png) | ![Xem lại bài nộp, còn thiếu báo cáo PDF](docs/submit-check.png) |

## Quyền riêng tư và dữ liệu

Lumus kết nối trực tiếp với trường. Không có máy chủ Lumus, quảng cáo hay theo dõi hành vi. Dữ liệu học tập và phiên đăng nhập được lưu trên thiết bị. Ứng dụng hỏi GitHub về bản mới và danh mục học vụ.

Bạn chọn có kết nối Google hay không. Google Calendar chỉ đồng bộ các nhóm được bật trong lịch Lumus. Góp ý gửi qua Google Forms khi bạn bấm **Gửi**. [Kết nối AI qua MCP](apps/desktop/README.md#kết-nối-ai-mcp) trên máy tính mặc định tắt. Nếu bạn bật, nhà cung cấp trợ lý có thể xử lý dữ liệu bạn cấp quyền.

Xem [chính sách quyền riêng tư](https://lumus-app.vercel.app/privacy) và [điều khoản](https://lumus-app.vercel.app/terms).

## Hỏi đáp

**Không thấy bài hoặc chưa được nhắc?** Kiểm tra đúng trang Courses, bỏ bộ lọc và làm mới. Kiểm tra quyền thông báo, mốc nhắc và giờ yên lặng. Máy tắt hoặc hạn chế chạy nền có thể làm nhắc việc bị trễ.

**Dùng iPhone được không?** Chưa có ứng dụng iPhone. Trên máy tính, kết nối [Google Calendar](apps/desktop/README.md#google-calendar), bật nhóm cần xem rồi mở lịch Lumus trên iPhone bằng cùng tài khoản. Máy tính cần bật và có mạng để đồng bộ thay đổi. Bài Classroom không xuất sang Calendar.

**Cập nhật thế nào?** Cài đè để giữ dữ liệu. Trên máy tính, mở **Cài đặt → Cập nhật**. Trên Android, chọn **Cập nhật ngay** khi có bản mới hoặc chạm số phiên bản ở cuối trang **Cài đặt** để kiểm tra.

**Muốn gỡ Lumus?** Xem cách [gỡ trên máy tính](apps/desktop/README.md#gỡ-cài-đặt) hoặc [xoá dữ liệu Android](apps/android/README.md#xoá-dữ-liệu). Bài đã gửi cho trường và lịch trên Google vẫn còn.

## Tìm hiểu thêm

- [Máy tính, phím tắt và cách dựng ứng dụng](apps/desktop/README.md)
- [Android, quyền ứng dụng và cách dựng APK](apps/android/README.md)
- [Báo lỗi trên GitHub](https://github.com/Shinkiisme/Lumus/issues) hoặc [gửi góp ý](https://forms.gle/4F2mvPikN7YsbHBB6)

Lumus do [Shinkii](https://github.com/Shinkiisme) viết và duy trì. Đây là dự án cá nhân, không phải ứng dụng chính thức của HCMUS. [Apache 2.0](LICENSE) | [Giấy phép phông chữ](apps/desktop/assets/OFL.txt)
