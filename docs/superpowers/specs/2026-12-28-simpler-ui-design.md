# Lumus đơn giản hơn trên desktop và Android

## Kết quả người dùng cần thấy

Mở Lumus là biết ngay việc tiếp theo cần làm. Mỗi màn hình trả lời một câu hỏi và có tối đa một nút chính. Người mới thấy deadline thật của mình sau hai lần chạm và một lần đăng nhập (khoa Công nghệ Thông tin thêm một lần chọn chương trình), không phải xem hướng dẫn trước.

Giữ mọi chức năng đang có, phông Geist, màu xanh Lumus và dữ liệu đã lưu. Thay đổi nằm ở cách sắp xếp và thời điểm xuất hiện. Phần bị bỏ được liệt kê riêng ở cuối.

## Hiện trạng đã đo

Đếm trên bản `b0879c3` với dữ liệu mẫu. Desktop 1000×600, Android 1080×2400. Tính nút, tab, bộ lọc và công tắc đang thấy. Không tính dòng nội dung và ô ngày trong lịch.

| Màn hình | Desktop | Android |
|---|---:|---:|
| Hôm nay | 18 | 11 |
| Deadline | 22 | 15 |
| Lịch thi | 20 | 10 |
| Tin trường | 20, thêm 4 nút mỗi dòng | 12, thêm 1 nút mỗi dòng |
| Cài đặt | 31 | 14 dòng |

Các vấn đề chính, xếp theo mức ảnh hưởng:

1. **Lần đầu trên Android cần 17 lần chạm trước khi tới trang đăng nhập** (8 lần nếu bỏ qua hướng dẫn). Có hai trang giới thiệu, hướng dẫn 10 bước trên dữ liệu mẫu, rồi mới hỏi khoa. Hộp xin quyền thông báo hiện đè lên bước 1/10.
2. **App báo “Hôm nay không có lịch học hay deadline nào” khi chưa kết nối nguồn nào.** Sinh viên có thể tin là mình không có hạn.
3. **Nội dung bị chia trùng nhau.** Hôm nay và Deadline cùng liệt kê bài sắp hạn. Tin trường và chuông cùng chứa tin của trường. Lịch thi và lịch tháng cùng chứa ca thi. Người dùng phải đoán nên mở chỗ nào.
4. **Tuỳ chọn hiếm dùng đứng ngang với việc hằng ngày.** Ví dụ bốn bộ lọc trạng thái, bảy chủ đề tin, bốn mức cỡ chữ và nút gỡ ứng dụng.
5. Nút Hỏi Lumus nổi trên desktop che các nút ở dòng tin phía dưới.

## Nguyên tắc áp dụng

| Nguyên tắc | Nguồn | Quy tắc cho Lumus |
|---|---|---|
| Chỉ hiện vài lựa chọn quan trọng, phần còn lại mở khi cần, không quá hai tầng | [NN/g, Progressive disclosure](https://www.nngroup.com/articles/progressive-disclosure/) | Bộ lọc nằm sau một nút Lọc. Thao tác phụ của dòng nằm trong ⋯. Cài đặt tối đa hai tầng. |
| Càng nhiều lựa chọn càng lâu quyết định, nhưng đừng giản lược đến mức mơ hồ | [Hick's Law](https://lawsofux.com/hicks-law/) | Tab luôn có chữ. Một nút chính mỗi màn. |
| Độ phức tạp không mất đi, nên để hệ thống gánh | [Tesler's Law](https://lawsofux.com/teslers-law/) | Lumus tự chọn học kỳ, tự gộp nguồn, tự suy ra chương trình khi chỉ có một. |
| Tránh giới thiệu trước nếu có thể, chỉ hỏi điều bắt buộc | [NN/g, Mobile-app onboarding](https://www.nngroup.com/articles/mobile-app-onboarding/), [Apple HIG, Onboarding](https://developer.apple.com/design/human-interface-guidelines/onboarding) | Chỉ hỏi khoa, và chương trình khi cần để chọn trang Courses. |
| Người đọc hướng dẫn đầu app không làm nhanh hơn và thấy việc khó hơn (nghiên cứu nhỏ, 70 người, 2020) | [NN/g, Mobile tutorials](https://www.nngroup.com/articles/mobile-tutorials/) | Bỏ hướng dẫn từng bước. Giải thích tại chỗ khi cần. |
| Xin quyền thông báo từ thao tác của người dùng, sau khi họ đã quen app | [Android Developers](https://developer.android.com/develop/ui/compose/notifications/notification-permission) | Hỏi “Nhắc bạn trước hạn?” sau khi có deadline đầu tiên. |
| Màn trống phải nói rõ sẽ có gì và cách lấy | [NN/g, Empty states](https://www.nngroup.com/articles/empty-state-interface-design/) | Không báo “không có deadline” khi chưa có nguồn. |
| Ít mục điều hướng hơn, việc hay dùng ở gần, hoàn tác thay cho hỏi lại | [Windows](https://learn.microsoft.com/en-us/windows/apps/design/basics/navigation-basics), [GNOME HIG](https://developer.gnome.org/hig/principles.html) | Giữ năm tab, đưa Lịch thi vào Lịch để lịch lớn có chỗ riêng. |
| Ít nhưng tốt hơn, chỉ đòi sự chú ý tối thiểu | [Dieter Rams](https://www.vitsoe.com/us/about/good-design), [Calm Technology](https://calmtech.com/) | Màu chỉ dùng khi có ý nghĩa. Bài kế tiếp dùng xanh, các bài sau dùng xám. |

## Bớt lựa chọn, giữ thông tin

Bản vẽ đầu gộp còn bốn tab và làm mất giờ kết thúc, thời gian còn lại, chi tiết ca thi và chủ đề tin. Bản này tách lại. Quy tắc: ẩn nút, bộ lọc và thiết lập ít dùng, không ẩn ngày, giờ, phòng, trạng thái hay nguồn.

| Tab | Câu hỏi | Thay đổi |
|---|---|---|
| **Hôm nay** | Hôm nay và ngày mai có gì? | Bài cần nộp và lịch học là hai nhóm riêng |
| **Deadline** | Còn những bài nào? | Giữ tab riêng, bộ lọc vào một nút |
| **Lịch** | Khi nào và ở đâu? | Tuần, Tháng, Lịch thi là ba chế độ xem |
| **Môn học** | Môn này có gì? | Giữ nguyên |
| **Tin trường** | Trường thông báo gì? | Giữ tab riêng, bảy chủ đề vào nút Lọc |

Góc phải có tìm kiếm, chuông và Cài đặt. Chuông chỉ chứa những gì Lumus đã nhắc. Ô tìm kiếm nhận cả câu hỏi: kết quả khớp hiện như cũ, dòng cuối “Hỏi Lumus: …” mở trò chuyện với câu vừa nhập. Quét ảnh vẫn nằm trong khung trò chuyện.

### Hôm nay

- Desktop hai cột: bài cần nộp hôm nay và ngày mai bên trái, lịch học và ca thi gần nhất bên phải. Cửa sổ hẹp và Android xếp thành một cột, lịch học đứng trước.
- Dòng bài có tên, môn, trạng thái, giờ hạn và thời gian còn lại. Dòng buổi học có giờ bắt đầu, giờ kết thúc, phòng và vạch màu môn.
- Thay đổi lịch hiện ngay trên dòng buổi học. Mở dòng để xem câu gốc và Hoàn tác. Thay đổi cần duyệt hoặc không khớp buổi nào có dòng riêng ở đầu.
- Nút chính là Thêm việc. Xem Deadline và Xem Lịch dẫn sang danh sách đầy đủ.
- Tối đa một thẻ gợi ý mỗi lần, theo thứ tự: đăng nhập lại nguồn hết phiên, bật nhắc, lấy thời khoá biểu, gợi ý từ thông báo.

### Deadline

- Danh sách theo ngày. Quá hạn đứng đầu, Đã xong thu gọn ở cuối.
- Nút Lọc chứa trạng thái và nhóm theo môn. Bộ lọc đang bật hiện thành nhãn có thể xoá.

### Lịch

- Tuần và Tháng có nút lùi, tiến, chọn ngày để xem chi tiết. Lịch tuần trên Android dùng tên viết tắt của môn như hiện nay.
- Lịch thi hiện đủ ngày, giờ, loại, phòng, nhóm và số ngày còn lại. Môn chưa có ca có một nút Chọn ca thi. Thi riêng và Không thi là lựa chọn bên trong. Xem lịch thi gốc, Kế hoạch năm học và Đã ẩn nằm cuối danh sách.

### Tin trường và chuông

- Tin trường giữ Dành cho bạn, Tất cả, Đã lưu. Mỗi dòng có ngày, tiêu đề, chủ đề và hạn nếu nhận ra. Lưu, nhắc và ẩn nằm trong ⋯.
- Chuông giữ cách gộp nguồn, ghim và xác nhận hạn hiện có. Lọc theo loại vào nút Lọc. Ghim và xoá nằm trong ⋯, xoá có hoàn tác.

### Cài đặt

- Nguồn dữ liệu hiện từng nguồn với trạng thái và lần cập nhật.
- Của bạn gồm Hồ sơ học tập, Thông báo, Giao diện, kèm giá trị đang chọn.
- Khác gồm Tài khoản và dữ liệu trên máy, Trợ giúp và góp ý, Nâng cao. Có bản mới thì hiện một dòng Cập nhật ở đầu.
- Trong Thông báo, chọn Tối giản, Cân bằng hoặc Đầy đủ trước, từng loại nằm dưới Tuỳ chỉnh.

## Lần đầu mở app

1. **Chào bạn. Bạn học khoa nào?** Chạm một khoa là đi tiếp, không cần nút Lưu. Chỉ hỏi chương trình khi lựa chọn đó đổi trang Courses. Hỏi ngành khi người dùng mở chương trình đào tạo. Có lối Xem thử với dữ liệu mẫu.
2. **Lấy deadline từ Courses.** Một nút Đăng nhập Courses, một lối Để sau, hai câu về mật khẩu và dữ liệu.
3. **Hôm nay với dữ liệu thật.** Trong lúc tải hiện khung chờ. Khi có deadline đầu tiên thì hỏi “Nhắc bạn trước hạn một ngày?”. Bấm Bật nhắc mới mở hộp quyền hệ thống. Từ chối thì không hỏi lại, bật được trong Cài đặt.

Chọn Để sau thì Hôm nay ghi “Chưa có dữ liệu. Đăng nhập Courses để xem deadline của bạn.” cùng nút đăng nhập. Việc riêng vẫn dùng được. Người đang dùng app không thấy lại luồng này.

## Hình thức

- Desktop dùng một cột 680px cho danh sách, 900px cho Hôm nay, Lịch và Môn học. Bỏ lịch bên cạnh danh sách vì Lịch đã là tab riêng.
- Ba cỡ chữ chính: tiêu đề 28 (Android 26), nội dung 16, phụ 13. Hai độ đậm.
- Xanh cho hành động và mục đang chọn. Cam cho bản nháp và thay đổi lịch. Đỏ cho ca thi, quá hạn và lỗi. Màu không đứng một mình, luôn có chữ.
- Android giữ thanh tab nổi, thêm nút tròn Thêm việc ở Hôm nay và Deadline. Vùng chạm tối thiểu 48dp. Desktop giữ phím tắt hiện có, phím chuyển mục trỏ sang năm tab mới.

## Tương thích

- Liên kết và thông báo cũ trỏ tới Lịch thi mở Lịch ở chế độ Lịch thi, các liên kết khác giữ nguyên. Tab cuối đã lưu được đổi tương ứng trên Android.
- Không đổi định dạng dữ liệu, lõi Rust về nhắc hạn, gộp thông báo, Google Calendar hay MCP.
- Quyền thông báo đã cấp giữ nguyên.

## Phần bị bỏ

- Hai trang giới thiệu, hướng dẫn 10 bước trên Android và 6 bước trên desktop. Trang Hướng dẫn sử dụng vẫn còn và được viết lại ngắn theo năm tab.
- Lịch nhỏ cạnh danh sách, chú thích màu lịch, nút Hỏi Lumus nổi và nút đổi sáng tối trên thanh đầu desktop.

## Thứ tự làm

1. Lần đầu mở app và màn trống trung thực. Độc lập, có lợi ngay.
2. Tab Lịch với ba chế độ xem và chuyển hướng liên kết cũ.
3. Hôm nay hai nhóm, nút Lọc cho Deadline, Tin trường và chuông.
4. Cài đặt, ô tìm hoặc hỏi, hướng dẫn, ảnh chụp trong tài liệu.

Mỗi bước chạy được trên cả hai nền tảng trước khi sang bước sau.

## Tiêu chí nghiệm thu

1. Từ cài mới tới trang đăng nhập Courses cần hai lần chạm, khoa Công nghệ Thông tin ba lần. Không có hộp quyền nào trước khi người dùng bấm Bật nhắc.
2. Chưa có nguồn thì không màn nào nói là không có deadline.
3. Số điều khiển tối đa, đếm theo cùng cách ở trên. Desktop: Hôm nay 11, Deadline 10, Lịch thi 14, Tin trường 12, Cài đặt 18. Android: Hôm nay 10, Deadline 10, Lịch thi 14, Tin trường 12, Cài đặt 10. Lịch thi trên Android nhiều hơn trước vì có thêm ba chế độ xem. Không mất ngày, giờ, phòng, trạng thái hay nguồn so với bản hiện tại.
4. Mọi chức năng cũ, trừ phần bị bỏ, tới được trong tối đa hai tầng từ tab hoặc Cài đặt. Kiểm tra bằng danh sách đối chiếu.
5. Kiểm tra sáng, tối, chữ 125% trên desktop và 1.3 trên Android, cửa sổ hẹp, bàn phím, trình đọc màn hình, giảm chuyển động.
6. Toàn bộ kiểm thử Rust và Kotlin đạt, build desktop và APK thành công, chụp lại cả hai bản để so với bản vẽ.
7. Thử với 3 đến 5 sinh viên chưa dùng Lumus. Giao ba việc: tìm hạn gần nhất, tìm phòng thi, bật nhắc. Ghi chỗ họ dừng lại. Chưa có số đo này thì không khẳng định app dễ dùng hơn.
