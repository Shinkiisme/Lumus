# Lumus đơn giản hơn trên desktop và Android

## Kết quả người dùng cần thấy

Mở Lumus là biết ngay việc tiếp theo cần làm. Mỗi màn hình trả lời một câu hỏi và có tối đa một nút chính. Người mới thấy deadline thật của mình sau hai lần chạm và một lần đăng nhập (khoa Công nghệ Thông tin thêm một lần chọn chương trình), không phải xem hướng dẫn trước.

Giữ mọi chức năng đang có, logo và tên Lumus, dữ liệu đã lưu. Thay đổi nằm ở cách sắp xếp và thời điểm xuất hiện. Phần bị bỏ được liệt kê riêng ở cuối.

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
| Ít nhưng tốt hơn, chỉ đòi sự chú ý tối thiểu | [Dieter Rams](https://www.vitsoe.com/us/about/good-design), [Calm Technology](https://calmtech.com/) | Màu chỉ dùng khi có ý nghĩa. Màu nhạt cho môn học, xanh cho thao tác và mốc giờ, đỏ cho quá hạn và lỗi. |

## Hướng thiết kế

Một luật đọc cho cả hai app:

- **Khối nhạt có gạch chéo là môn học:** buổi học, ca thi, ô môn.
- **Vòng tròn là bài cần nộp.** Bấm vào là đánh dấu đã nộp.
- **Còn lại là chữ trên nền trắng.** Không khung, không thẻ, không nhãn màu.
- **Xanh chỉ cho thao tác, mục đang mở và mốc giờ.**

Điều hữu ích nhất phải dễ thấy nhất: buổi học kế tiếp, còn bao lâu, ở phòng nào. Hai nền tảng dùng chung màu, phông, từ ngữ và ý nghĩa. Bố cục và thao tác thiết kế riêng.

Quy tắc giữ thông tin: ẩn nút, bộ lọc và thiết lập ít dùng, không ẩn ngày, giờ, phòng, trạng thái hay nguồn.

| Mục | Câu hỏi | Nội dung |
|---|---|---|
| **Hôm nay** | Sắp học gì, ở đâu, tối nay nộp gì? | Các buổi còn lại, bài cần nộp hôm nay, ngày mai |
| **Deadline** | Còn những bài nào? | Mọi bài và việc riêng theo ngày |
| **Lịch** | Tuần này và tháng này ra sao? | Lịch tuần hoặc tháng, ca thi sắp tới |
| **Môn học** | Môn này có gì? | Lưới ô môn, chi tiết môn như hiện có |
| **Tin trường** | Trường thông báo gì? | Dành cho bạn, Tất cả, Đã lưu, chủ đề |

### Hôm nay

- **Tiêu đề là ngày.** Có ca thi trong bảy ngày tới thì thêm một dòng “Thi Cấu trúc dữ liệu, còn 3 ngày”, bấm mở ca thi đó trong Lịch.
- **Mốc giờ** nằm ngay trên khối buổi học kế tiếp: chữ xanh rồi một vạch. Trước giờ học ghi “Còn 20 phút”, vạch chạy dần trong 60 phút cuối. Đang học ghi thời gian còn lại của buổi và khối ghi “Đang học, đến 15:30”.
- **Khối buổi học** chỉ gồm các buổi chưa kết thúc. Buổi kế tiếp là khối lớn nhất. Mỗi khối có tên môn, giờ và số phòng chữ lớn. Phòng vừa đổi ghi “đổi từ E105” ngay trên số phòng, mở khối để xem câu gốc và Hoàn tác. Ca thi hôm nay là khối đặc màu.
- **Hết buổi học trong ngày:** ghi “Hôm nay hết tiết rồi” (hoặc “Hôm nay không có tiết”), mốc giờ đổi thành “Ngày mai” hay tên ngày có tiết kế tiếp, vạch không đếm gì nữa, khối là buổi học đầu tiên của ngày đó.
- **Cần nộp hôm nay** có nút cộng để thêm việc. Bài quá hạn đứng đầu, ghi “Quá hạn” màu đỏ. Đã nộp hết thì ghi “Bạn đã nộp hết” cùng hạn gần nhất kế tiếp.
- **Ngày mai** gồm các buổi học dạng hàng rồi các bài.
- **Cần bạn xác nhận** chỉ hiện khi có thay đổi lịch chờ duyệt, tối đa một khối, có Thêm vào lịch và Bỏ qua.
- Việc riêng có giờ và sự kiện Google của hôm nay là dòng chữ dưới các khối. Việc đã xong nằm sau một dòng “Đã xong” cuối trang.
- Xem ngày khác trong Lịch, Hôm nay không còn dải tuần.
- Tối đa một gợi ý mỗi lần, theo thứ tự: đăng nhập lại nguồn hết phiên, bật nhắc, lấy thời khoá biểu, gợi ý từ thông báo.

### Desktop

- **Thanh trên cùng** 44px: logo và tên bên trái, năm mục trong một viên xám nhạt ở giữa, ba nút tròn bên phải (tìm hoặc hỏi, chuông, Cài đặt). Bỏ thanh bên. Phím `/` mở ô tìm hoặc hỏi.
- **Hôm nay:** các khối xếp ngang theo giờ. Khối kế tiếp rộng nhất, các khối sau thẳng mép với cột phải bên dưới. Bên dưới là hai cột Cần nộp hôm nay và Ngày mai. Cửa sổ từ 1300px có ba cột, thêm một ngày nữa. Dưới 900px còn một cột.
- **Deadline:** danh sách bên trái, chi tiết bên phải mở đầu bằng khối màu của môn. Mũi tên đổi bài, Enter mở nộp bài, Esc bỏ chọn. Dưới 900px chi tiết mở thành hộp như hiện nay.
- **Lịch:** bảy cột bắt đầu từ hôm nay. Chỉ kẻ đường mảnh ở những giờ có tiết bắt đầu. Bài cần nộp là vòng tròn nhỏ dưới số ngày.
- **Môn học:** lưới bốn cột. **Tin trường:** danh sách và bài đọc cạnh nhau.

### Android

- **Thanh dưới cùng** năm mục có chữ. Chuông và Cài đặt chỉ ở Hôm nay, các mục khác chỉ có nút của riêng nó.
- **Hôm nay:** khối kế tiếp cao, các buổi sau là hàng thấp, rồi ca thi, bài cần nộp, ngày mai. Kéo xuống để cập nhật.
- **Deadline:** bài gần hạn nhất là một khối có vòng tròn, trên nó là mốc “Còn 8 giờ”. Các bài sau theo ngày. Bộ lọc mở bằng bảng dưới cùng.
- **Lịch:** dải bảy ngày rồi lịch của ngày đang chọn, chiều cao khối đúng tỉ lệ thời gian. Tháng là lựa chọn thứ hai.
- **Môn học:** lưới hai cột. **Tin trường:** tin đầu có ngày sắp tới thì kèm ô ngày.
- Mở một bài, một tin, Thông báo và Cài đặt là trang riêng có nút quay lại.

### Lịch và ca thi

- “Tuần / Tháng” chỉ đổi khoảng thời gian. Dưới lịch là “Ca thi sắp tới” rồi “Xem tất cả ca thi” mở danh sách đầy đủ hiện có.
- Ca thi là khối đặc màu môn. Buổi đã qua nhạt đi và không có gạch chéo.
- Mốc hiện tại là vạch xanh có chấm tròn.

### Thông báo, Tin trường và Cài đặt

- Thông báo: chấm xanh là chưa đọc. Giữ cách gộp nguồn, ghim và xác nhận hạn hiện có. Lọc, ghim và xoá nằm trong ⋯, xoá có hoàn tác.
- Tin trường: tin có hạn hoặc ngày mở thì có ô ngày và nút Nhắc tôi. Lưu, nhắc và ẩn nằm trong ⋯.
- Cài đặt là danh sách phẳng: Tài khoản, Nhắc nhở, Giao diện (Nền tối, Đóm, Cỡ chữ), Khác (cập nhật, dữ liệu, riêng tư, kết nối AI, góp ý, hướng dẫn, gỡ ứng dụng).

## Đóm

Đóm là con đom đóm mặt đơ đứng trên vạch của mốc giờ. Bản mẫu chạy được là chuẩn cho hình dáng và phản ứng. Mỗi trò gắn với một việc thật:

| Người dùng làm | Đóm làm | App làm |
|---|---|---|
| Bấm vòng tròn của một bài | Bay tới ăn vòng tròn, tròn thêm một chút | Đánh dấu đã nộp, hiện Hoàn tác |
| Bấm Hoàn tác | “Ợ” trả vòng tròn | Bỏ đánh dấu |
| Kéo vạch giờ rồi buông | Bị bắn lên | Cập nhật dữ liệu |
| Bấm giữ Đóm rồi thả | Nín thở phồng lên, phù | Đổi nền sáng hoặc tối |
| Chọc, chọc năm cái liền, nhấc, ném | Nói nhảm, xỉu, giãy, rơi và nảy trên các khối | Không gì cả |
| Ném mạnh ra mép | Trốn, chỉ thò đầu vào | Không gì cả cho tới khi chọc nó |

- **Theo giờ:** còn hai phút thì chạy cuống lên, đang học thì ngủ, hết tiết thì nằm dài, sau 22 giờ mà còn bài hôm nay thì nhìn về phía bài đó.
- **Không cản việc:** chỉ thân nó nhận bấm. Lúc đứng yên không che chữ hay nút. Đang tự bay thì bấm xuyên qua được. Đánh dấu đã nộp có hiệu lực ngay, không đợi nó ăn xong.
- **Không làm phiền:** không âm thanh. Tự nhúc nhích thưa, cách nhau 20 đến 40 giây, ngủ khi không ai động tới, không vẽ lại màn hình khi đứng yên.
- **Tắt được** trong Cài đặt. Tắt rồi thì bấm vòng tròn hiện dấu tích như bình thường, vạch giờ vẫn còn. Bật giảm chuyển động của máy thì nó đứng yên, các thao tác vẫn có hiệu lực.
- Trình đọc màn hình bỏ qua Đóm. Mọi việc nó làm đều có nút hoặc thiết lập tương đương.

## Lần đầu mở app

Hai bước đầu có một mảng thời khoá biểu nghiêng dựng bằng chính các khối môn của app: bên phải trên desktop, phía trên trên Android.

1. **“Hôm nay học gì? Tối nay nộp gì?” rồi “Bạn học khoa nào?”** Chạm một khoa là đi tiếp, không cần nút Lưu. Chỉ hỏi chương trình khi lựa chọn đó đổi trang Courses. Hỏi ngành khi người dùng mở chương trình đào tạo. Có lối Xem thử với dữ liệu mẫu.
2. **“Lấy lịch học và deadline từ Courses”.** Ba dòng: lịch học và phòng, deadline, riêng tư. Một nút Đăng nhập Courses, một lối Để sau.
3. **Hôm nay với dữ liệu thật.** Trong lúc tải hiện khung chờ. Khi có deadline đầu tiên thì hỏi “Nhắc bạn trước hạn một ngày?”. Bấm Bật nhắc mới mở hộp quyền hệ thống. Từ chối thì không hỏi lại, bật được trong Cài đặt.

Chọn Để sau thì Hôm nay ghi “Chưa có dữ liệu. Đăng nhập Courses để xem deadline của bạn.” cùng nút đăng nhập. Việc riêng vẫn dùng được. Người đang dùng app không thấy lại luồng này.

## Hình thức

Phông Be Vietnam Pro, ba độ đậm 400, 500, 600.

| Vai trò | Sáng | Tối |
|---|---|---|
| Nền | `#FFFFFF` | `#0F1218` |
| Nền phụ (dòng đang chọn, nút phụ, viên mục) | `#F1F3F7` | `#1C212B` |
| Mục đang mở trong viên | `#FFFFFF` | `#2B3240` |
| Đường mảnh | `#E8EBF0` | `#262C38` |
| Chữ chính, phụ, mờ | `#121926`, `#5A6372`, `#8C95A3` | `#F0F3F8`, `#A7B0BF`, `#7A8392` |
| Xanh thao tác, chữ trên nó | `#164FDA`, `#FFFFFF` | `#9DB8FF`, `#0B1838` |
| Xanh nhạt | `#E9EFFF` | `#1D2948` |
| Quá hạn, lỗi | `#B42328` | `#FF9D92` |

Mười màu môn, mỗi màu một cặp giấy và mực, dùng chung mọi màn hình. Tối đa mười môn thì không trùng màu.

| | Giấy | Mực | | Giấy | Mực |
|---|---|---|---|---|---|
| 1 | `#CFEEE0` | `#0A4535` | 6 | `#DCEFC4` | `#2F4D0C` |
| 2 | `#D3E6FB` | `#0C3A70` | 7 | `#FAD5E2` | `#6D1440` |
| 3 | `#FBE3B4` | `#5E3B00` | 8 | `#C9ECF2` | `#07454F` |
| 4 | `#FBD8C4` | `#6F2A0C` | 9 | `#EFCFF3` | `#5A1A66` |
| 5 | `#E2DAFA` | `#3B2580` | 10 | `#E6D8BF` | `#4D350F` |

- **Khối:** nền chuyển rất nhẹ từ nửa giấy nửa trắng sang giấy theo hướng 150 độ. Gạch chéo nghiêng 62 độ, cách 5,8px, dày dần từ 0 ở chỗ có chữ tới 1,75px ở góc dưới phải, màu mực 27%. Nền tối dùng mực pha vào nền tối, chữ và gạch màu giấy, gạch 21%. Ca thi đảo lại: nền mực, chữ giấy. Chỉ khối kế tiếp có bóng.
- Vòng tròn 24px, viền 2px màu môn, ruột màu giấy.
- Chữ đạt tương phản 4,5:1 kể cả chỗ có gạch, viền vòng tròn đạt 3:1.
- Tên môn trong danh sách bài để màu chữ phụ.
- Không dùng: nền ám màu sau trang, khung quanh nhóm, thẻ lồng nhau, viên nhãn trạng thái, chữ nhỏ viết hoa trên tiêu đề, dấu chấm giữa để nối thông tin, vạch màu cạnh thẻ, hình vẽ riêng cho từng môn, chữ khổng lồ.
- Chuyển động chỉ phản hồi thao tác, 120 đến 220ms, trừ Đóm. Tôn trọng giảm chuyển động.

## Tương thích

- Liên kết và thông báo cũ trỏ tới Lịch thi mở danh sách ca thi trong Lịch, các liên kết khác giữ nguyên. Tab cuối đã lưu được đổi tương ứng trên Android.
- Không đổi định dạng dữ liệu, lõi Rust về nhắc hạn, gộp thông báo, Google Calendar hay MCP.
- Quyền thông báo đã cấp giữ nguyên.

## Phần bị bỏ

- Hai trang giới thiệu, hướng dẫn 10 bước trên Android và 6 bước trên desktop. Trang Hướng dẫn sử dụng vẫn còn và được viết lại ngắn theo năm mục.
- Dải tuần trên Hôm nay, dòng “Trống 5 giờ rưỡi” và thanh bên trên desktop.
- Lịch nhỏ cạnh danh sách, chú thích màu lịch, nút Hỏi Lumus nổi và nút đổi sáng tối trên thanh của desktop (đổi trong Cài đặt).

## Thứ tự làm

Desktop và Android làm song song, mỗi mốc được xem lại bằng ảnh chụp app thật.

1. Màu, phông, khối gạch chéo, khung điều hướng, Hôm nay, Deadline và chi tiết bài.
2. Lịch, Môn học, Tin trường, Thông báo, Cài đặt, lần đầu mở app và các màn còn lại.
3. Đóm. Phần tính toán chuyển động viết một lần bằng Rust, hai app cùng dùng.
4. Ảnh trong tài liệu, README và trang hướng dẫn.

## Tiêu chí nghiệm thu

1. Từ cài mới tới trang đăng nhập Courses cần hai lần chạm, khoa Công nghệ Thông tin ba lần. Không có hộp quyền nào trước khi người dùng bấm Bật nhắc.
2. Chưa có nguồn thì không màn nào nói là không có deadline.
3. Hôm nay và Deadline trên mỗi nền tảng có ít điều khiển hơn số đã đo. Mỗi màn có một điểm nhấn và tối đa một nút chính tô đặc. Không mất ngày, giờ, phòng, trạng thái hay nguồn so với bản hiện tại.
4. Mọi chức năng cũ, trừ phần bị bỏ, tới được trong tối đa hai tầng từ mục chính hoặc Cài đặt. Kiểm tra bằng danh sách đối chiếu.
5. Kiểm tra sáng, tối, chữ 125% trên desktop và 1.3 trên Android, cửa sổ hẹp, bàn phím, trình đọc màn hình, giảm chuyển động.
6. Toàn bộ kiểm thử Rust và Kotlin đạt, build desktop và APK thành công, chụp lại cả hai bản để so với bản vẽ.
7. Thử với 3 đến 5 sinh viên chưa dùng Lumus. Giao ba việc: tìm hạn gần nhất, tìm phòng thi, bật nhắc. Ghi chỗ họ dừng lại. Chưa có số đo này thì không khẳng định app dễ dùng hơn.
