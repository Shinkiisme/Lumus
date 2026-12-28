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
| Ít mục điều hướng hơn, việc hay dùng ở gần, hoàn tác thay cho hỏi lại | [Windows](https://learn.microsoft.com/en-us/windows/apps/design/basics/navigation-basics), [GNOME HIG](https://developer.gnome.org/hig/principles.html) | Năm mục chính cố định, luôn có chữ. |
| Ít nhưng tốt hơn, chỉ đòi sự chú ý tối thiểu | [Dieter Rams](https://www.vitsoe.com/us/about/good-design), [Calm Technology](https://calmtech.com/) | Màu chỉ dùng khi có ý nghĩa. Xanh cho thao tác và thời điểm hiện tại, cam cho hạn hôm nay, đỏ cho ca thi và lỗi. |

## Hướng thiết kế

- **Tính cách:** đúng giờ, điềm tĩnh, gần gũi.
- **Chất liệu:** cuốn sổ lịch học và bảng giờ của sinh viên.
- **Điểm nhấn:** khối buổi học nền nhạt theo màu môn, phủ gạch chéo mảnh như ô tô bút chì trong thời khoá biểu. Mọi thứ quanh nó là chữ trên nền phẳng.
- **Dấu hiệu riêng:** vạch “bây giờ” màu xanh chạy trên trục giờ, kèm giờ hiện tại.

Hai nền tảng dùng chung màu, phông, từ ngữ và ý nghĩa màu. Bố cục và thao tác thiết kế riêng, không sao chép màn hình của nhau.

Quy tắc giữ thông tin: ẩn nút, bộ lọc và thiết lập ít dùng, không ẩn ngày, giờ, phòng, trạng thái hay nguồn.

| Mục | Câu hỏi | Nội dung |
|---|---|---|
| **Hôm nay** | Hôm nay làm gì, ở đâu, lúc nào? | Buổi học, ca thi, hạn nộp và việc riêng theo giờ |
| **Deadline** | Còn những bài nào? | Mọi bài và việc riêng theo ngày |
| **Lịch** | Tuần này và tháng này ra sao? | Lưới tuần hoặc tháng, kèm danh sách ca thi sắp tới |
| **Môn học** | Môn này có gì? | Giữ chức năng hiện có |
| **Tin trường** | Trường thông báo gì? | Dành cho bạn, Tất cả, Đã lưu. Chủ đề nằm trong Lọc |

“Tuần / Tháng” chỉ đổi khoảng thời gian. Lịch thi là một phần nội dung có tiêu đề riêng và lối “Xem tất cả ca thi” mở danh sách đầy đủ hiện có, không phải lựa chọn thứ ba cạnh Tuần và Tháng.

### Desktop: Sổ tay

- **Thanh bên trái 200px**, nền xám nhạt trung tính: logo, ô “Tìm hoặc hỏi” có phím `/`, năm mục kèm số bài đang chờ ở Deadline. Thông báo và Cài đặt nằm cuối. Cửa sổ dưới 940px thu còn 64px, chỉ hiện biểu tượng kèm chú thích khi rê chuột. Bỏ thanh trên cùng và nút Hỏi Lumus nổi.
- **Hôm nay:** tiêu đề là ngày, nút Thêm việc. Dải bảy ngày có số bài hoặc chữ Thi, ngày đang chọn gạch chân xanh. Bên trái là bài gần hạn nhất, không có khung: tên bài chữ lớn đứng đầu, rồi hạn và thời gian còn lại, môn, Nộp bài và Xem đề. Tiếp theo là các việc còn lại rồi Ngày mai. Bên phải là lịch trong ngày theo thứ tự giờ, có vạch bây giờ, khối buổi học, khoảng trống thu gọn và mốc hạn nộp. Không kẻ đủ từng giờ.
- **Deadline:** danh sách 360px bên trái, chi tiết bài bên phải ngay trong trang. Bấm hoặc dùng mũi tên để đổi bài, Enter mở nộp bài, Esc bỏ chọn. Mặc định chọn bài gần hạn nhất. Khi hẹp dưới 940px, chi tiết mở như hiện nay.
- Rê chuột vào dòng mới hiện thao tác phụ. Bàn phím và trình đọc màn hình vẫn tới được các thao tác đó.

### Android: Dòng thời gian

- **Thanh điều hướng dưới cùng** năm mục có chữ, dính đáy, thay thanh nổi và menu cũ. Thanh trên có tối đa ba nút: tìm hoặc hỏi, chuông, Cài đặt.
- **Hôm nay:** tiêu đề là ngày, dải bảy ngày, rồi một dòng thời gian duy nhất: cột giờ bên trái, vạch bây giờ, khối buổi học gạch chéo, hạn nộp là chữ trên nền phẳng. Chỉ bài gần hạn nhất có nút Nộp bài và Xem đề. Việc không có giờ đứng trên dòng thời gian. Ngày mai và Sắp tới nối tiếp bên dưới.
- **Deadline:** ngày lớn ở lề trái, các bài của ngày đó bên phải, ngăn bằng đường mảnh. Ngày sang tháng khác ghi thêm tháng. Nút Lọc mở bảng dưới cùng, gồm trạng thái và nhóm theo môn. Bộ lọc đang bật hiện thành nhãn xoá được.
- Một nút Thêm việc nền xanh nhạt, có chữ, ở Hôm nay và Deadline, thu gọn khi cuộn. Nộp bài là nút xanh đậm duy nhất.
- Giờ ở cột trái thẳng hàng với dòng đầu của mục bên phải.

### Quy tắc chung của Hôm nay

- Dải bảy ngày bắt đầu từ hôm nay để luôn nhìn về phía trước.
- Chọn ngày khác trên dải tuần thì hiện nội dung của ngày đó, không có vạch bây giờ. Có lối về hôm nay.
- Khoảng trống từ 60 phút sau một buổi học, ca thi hoặc sự kiện có giờ gộp thành một dòng “Trống 5 giờ rưỡi”, làm tròn xuống nửa giờ. Không hiện giữa hai hạn nộp. Khoảng trống đang diễn ra chỉ hiện khi mục kế tiếp là buổi học, ca thi hoặc sự kiện, vì hạn nộp đã ghi thời gian còn lại. Chỉ hiện khi đã có thời khoá biểu và ngày đó có buổi học hoặc ca thi. Không hiện khi một nguồn lịch đang lỗi hoặc chưa tải xong.
- Buổi học đã kết thúc thu thành một dòng chữ phụ, không còn khối gạch chéo.
- Khi hôm nay không còn buổi học, Ngày mai hiện đủ giờ, tên và phòng của từng buổi. Khi còn buổi học, Ngày mai chỉ là một dòng tóm tắt mở được.
- Thay đổi lịch hiện trên chính buổi học (“Phòng E202, đổi từ E105”). Mở ra để xem câu gốc và Hoàn tác. Thay đổi cần duyệt hoặc không khớp buổi nào có dòng gọn phía trên. Trên desktop câu gốc hiện khi mở dòng, để bài gần hạn nhất không bị đẩy xuống.
- Tối đa một gợi ý mỗi lần, theo thứ tự: đăng nhập lại nguồn hết phiên, bật nhắc, lấy thời khoá biểu, gợi ý từ thông báo.
- Bài đã nộp và việc đã xong xem được qua một dòng “Đã xong” cuối trang.

### Deadline, Lịch và Môn học trên cả hai nền tảng

- Bài chưa nộp đã quá hạn mà Lumus còn giữ đứng đầu Deadline, ghi “Đã quá hạn” màu đỏ.
- Lưới tuần dùng khối gạch chéo không viền, ca thi là khối đỏ nhạt phẳng, vạch bây giờ màu xanh. Không có chú thích màu, thông tin đầy đủ hiện khi mở khối.
- Dưới lưới là “Ca thi sắp tới” với ngày, giờ, loại, phòng và số ngày còn lại, rồi “Xem tất cả ca thi”.
- Môn học là danh sách phẳng. Mỗi môn có ô ký hiệu gạch chéo ghi tên viết tắt giống trong lưới tuần, để người dùng quen ký hiệu.

### Thông báo và Cài đặt

- Chuông giữ cách gộp nguồn, ghim và xác nhận hạn hiện có. Lọc theo loại nằm trong Lọc. Ghim và xoá nằm trong ⋯, xoá có hoàn tác.
- Tin trường: mỗi dòng có ngày, tiêu đề, chủ đề và hạn nếu nhận ra. Lưu, nhắc và ẩn nằm trong ⋯.
- Cài đặt có ba nhóm: Nguồn dữ liệu (từng nguồn, trạng thái, lần cập nhật), Của bạn (Hồ sơ học tập, Thông báo, Giao diện kèm giá trị đang chọn), Khác (dữ liệu trên máy, trợ giúp và góp ý, nâng cao). Có bản mới thì hiện một dòng Cập nhật ở đầu.

## Lần đầu mở app

1. **Chào bạn. Bạn học khoa nào?** Chạm một khoa là đi tiếp, không cần nút Lưu. Chỉ hỏi chương trình khi lựa chọn đó đổi trang Courses. Hỏi ngành khi người dùng mở chương trình đào tạo. Có lối Xem thử với dữ liệu mẫu.
2. **Lấy deadline từ Courses.** Một nút Đăng nhập Courses, một lối Để sau, hai câu về mật khẩu và dữ liệu.
3. **Hôm nay với dữ liệu thật.** Trong lúc tải hiện khung chờ. Khi có deadline đầu tiên thì hỏi “Nhắc bạn trước hạn một ngày?”. Bấm Bật nhắc mới mở hộp quyền hệ thống. Từ chối thì không hỏi lại, bật được trong Cài đặt.

Chọn Để sau thì Hôm nay ghi “Chưa có dữ liệu. Đăng nhập Courses để xem deadline của bạn.” cùng nút đăng nhập. Việc riêng vẫn dùng được. Người đang dùng app không thấy lại luồng này.

## Hình thức

| Vai trò | Sáng | Tối |
|---|---|---|
| Nền | `#FFFFFF` | `#141519` |
| Thanh bên | `#F5F6F8` | `#1A1B20` |
| Chữ chính, phụ | `#161719`, `#4B505B` | `#F3F4F8`, `#B9BDC9` |
| Đường mảnh | `#E1E4E9` | `#2C2F38` |
| Xanh thao tác | `#1D5FBF` | `#A7CCFF` |
| Dòng đang chọn | `#EAF1FC` | `#222C3D` |
| Hạn hôm nay | `#A8480A` | `#F5B27A` |
| Ca thi, lỗi | `#B42328` | `#FF9C96` cho chữ |

- Khối buổi học dùng bảng 10 màu môn sẵn có. Nền sáng: màu môn pha 9% lên trắng, đường gạch chéo 1px nghiêng 45 độ, cách nhau 8px, màu môn 18%, tên môn là màu môn làm đậm, chữ phụ `#4B505B`. Nền tối: màu môn pha 20% lên nền, gạch chéo sáng 17%, tên môn là màu môn làm sáng. Chữ đạt tương phản 4,5:1 kể cả chỗ có đường gạch. Chỉ buổi học và ô ký hiệu môn có gạch chéo. Tên môn trong danh sách bài để màu chữ phụ.
- Cỡ chữ: tiêu đề màn 26, bài gần hạn nhất 28 trên desktop và 18 trên Android, tên dòng 15 đến 16, chữ phụ 13 đến 14. Hai độ đậm. Số dùng `tabular figures`.
- Khoảng cách theo lưới 4. Dòng ngăn bằng khoảng trống và đường mảnh.
- Không dùng: gradient, nền ám màu, bóng có màu, thẻ bo tròn lồng nhau, viên nhãn trạng thái nhiều màu, chữ nhỏ viết hoa trên tiêu đề, dấu chấm giữa để nối thông tin, vạch màu dọc cạnh thẻ, minh hoạ trang trí, chuyển động lặp.
- Chuyển động chỉ phản hồi thao tác, 120 đến 220ms. Thao tác bằng phím không có chuyển động. Tôn trọng giảm chuyển động.

## Tương thích

- Liên kết và thông báo cũ trỏ tới Lịch thi mở danh sách ca thi trong Lịch, các liên kết khác giữ nguyên. Tab cuối đã lưu được đổi tương ứng trên Android.
- Không đổi định dạng dữ liệu, lõi Rust về nhắc hạn, gộp thông báo, Google Calendar hay MCP.
- Quyền thông báo đã cấp giữ nguyên.

## Phần bị bỏ

- Hai trang giới thiệu, hướng dẫn 10 bước trên Android và 6 bước trên desktop. Trang Hướng dẫn sử dụng vẫn còn và được viết lại ngắn theo năm mục.
- Lịch nhỏ cạnh danh sách, chú thích màu lịch, nút Hỏi Lumus nổi, thanh trên cùng và nút đổi sáng tối trên desktop (đổi trong Cài đặt).

## Thứ tự làm

Desktop và Android làm song song, mỗi mốc được xem lại bằng ảnh chụp app thật.

1. Khung điều hướng, Hôm nay và Deadline, sáng và tối.
2. Lịch kèm ca thi, Môn học, Tin trường, Thông báo.
3. Lần đầu mở app, màn trống trung thực, Cài đặt, trang hướng dẫn và ảnh trong tài liệu.

## Tiêu chí nghiệm thu

1. Từ cài mới tới trang đăng nhập Courses cần hai lần chạm, khoa Công nghệ Thông tin ba lần. Không có hộp quyền nào trước khi người dùng bấm Bật nhắc.
2. Chưa có nguồn thì không màn nào nói là không có deadline.
3. Hôm nay và Deadline trên mỗi nền tảng có ít điều khiển hơn số đã đo. Mỗi màn có một điểm nhấn và tối đa một nút chính tô đặc. Không mất ngày, giờ, phòng, trạng thái hay nguồn so với bản hiện tại.
4. Mọi chức năng cũ, trừ phần bị bỏ, tới được trong tối đa hai tầng từ mục chính hoặc Cài đặt. Kiểm tra bằng danh sách đối chiếu.
5. Kiểm tra sáng, tối, chữ 125% trên desktop và 1.3 trên Android, cửa sổ hẹp, bàn phím, trình đọc màn hình, giảm chuyển động.
6. Toàn bộ kiểm thử Rust và Kotlin đạt, build desktop và APK thành công, chụp lại cả hai bản để so với bản vẽ.
7. Thử với 3 đến 5 sinh viên chưa dùng Lumus. Giao ba việc: tìm hạn gần nhất, tìm phòng thi, bật nhắc. Ghi chỗ họ dừng lại. Chưa có số đo này thì không khẳng định app dễ dùng hơn.
