# Google Classroom trên Lumus desktop và Android

## Hành vi chung

Giữ bước chọn khoa và chương trình hiện tại. Sau bước này, người dùng vào Cài đặt → Google Classroom để kết nối một tài khoản, xem lần cập nhật thành công gần nhất, làm mới, quản lý lớp hoặc ngắt kết nối. Không yêu cầu đăng nhập Courses hay bật Google Calendar. Desktop và Android lưu lựa chọn riêng trên từng máy.

Lớp đang theo dõi xuất hiện trong Môn học với nhãn Classroom. Mỗi bài có tên, trạng thái và liên kết mở trực tiếp trên Classroom để xem hoặc nộp bài. Bài không có hạn vẫn xuất hiện trong môn, không tự gán ngày. Bài có hạn đi vào Hôm nay, Deadline và lịch trong ứng dụng theo bộ lọc thời gian hiện có. Khi bài mất hạn, xoá lịch nhắc tương ứng. Không gửi dữ liệu Classroom sang Google Calendar trong lần tích hợp này.

## Quản lý lớp

Mỗi lớp có lựa chọn Tự động, Theo dõi hoặc Tắt. Lưu theo tài khoản và ID lớp. Hiển thị lý do phân loại và cho phép quay lại Tự động. Không thay đổi lớp trên Google.

| Dấu hiệu ở chế độ Tự động | Nhóm và hành vi |
| --- | --- |
| Google đã lưu trữ lớp | Đã kết thúc, ngừng nhắc. Xét lại khi Google mở lớp. |
| Dấu hiệu mâu thuẫn, chẳng hạn mã kỳ cũ nhưng có hạn mới | Chưa xác định, hiện để xem xét và giữ các hạn sắp tới |
| Tên hoặc phân lớp ghi rõ kỳ hiện tại, hoặc có hạn phía trước | Đang học, theo dõi |
| Có bài đăng trong kỳ, kể cả bài không hạn | Có khả năng đang học, theo dõi |
| Lớp có từ kỳ trước, không có hoạt động trong kỳ và không có hạn sắp tới | Có thể đã kết thúc, thu gọn trong Quản lý lớp, tiếp tục kiểm tra bài mới |
| Thiếu bằng chứng | Chưa xác định, vẫn theo dõi |

Dùng lịch học kỳ theo khoa, chương trình và bộ nhận diện mã kỳ hiện có. Lấy ngày đăng bài từ thời điểm tạo bài. Không suy ra hoạt động giảng dạy chỉ từ thời điểm sửa thông tin lớp. Xét lại khi học kỳ thay đổi hoặc đồng bộ thành công. Lớp cũ tự động có bài mới phải xuất hiện lại để người dùng xem xét. Theo dõi thủ công giữ lớp đang hoạt động trong danh sách qua các kỳ. Tắt thủ công luôn ưu tiên, kể cả khi có hạn mới. Không gợi ý bật lại chỉ vì có bài mới.

## Đồng bộ và bảo mật

Dùng chung mã Rust đọc Classroom, phân trang, ghép bài với trạng thái nộp, phân loại, lưu bản gần nhất và tính nhắc hạn. Android gọi lõi qua UniFFI. Tách kho Classroom khỏi Moodle. Định danh bài theo nguồn, tài khoản, mã lớp và mã bài. Không ghép theo tên. Đổi giờ UTC sang giờ địa phương khi hiển thị và tính nhắc.

Desktop dùng OAuth trình duyệt với PKCE và lưu mã làm mới riêng trong kho bảo mật hệ điều hành. Android dùng Google Play Services với tài khoản đã chọn, không đưa cấu hình bí mật desktop vào APK. Chỉ xin quyền đọc lớp, bài của bản thân và thông tin nhận diện tài khoản cần thiết. Chấp nhận cả hai tên quyền bài tập đã thấy trong thử nghiệm. Không tải điểm, không ghi thông tin xác thực hay nội dung bài vào log. Cập nhật tài liệu và trang quyền riêng tư.

Đồng bộ lúc kết nối, làm mới thủ công và theo tác vụ nền sẵn có. Không mở trình duyệt hay hộp thoại cấp quyền từ nền. Khi mất quyền, yêu cầu kết nối lại trong Cài đặt. Khi lỗi mạng hoặc thiếu trang dữ liệu, giữ bản thành công trước đó và báo trạng thái cũ. Chỉ thay thế đầy đủ sau khi đọc thành công. Chặn kết quả đến muộn sau khi đổi hoặc ngắt tài khoản. Ngắt kết nối xoá phiên, dữ liệu, lựa chọn và nhắc Classroom cục bộ, giữ nguyên Courses và Calendar.

## Nhắc hạn và kiểm thử

Dùng cài đặt mốc nhắc và giờ yên lặng hiện có. Đã nộp và đã trả bài dừng nhắc, phân biệt hai trạng thái khi hiển thị. Huỷ nộp trước hạn cho phép nhắc lại ở mốc phù hợp. Khi chưa xác định trạng thái, hiển thị rõ để sinh viên kiểm tra. Không nhắc trùng sau lần tải lặp.

Kiểm thử chung với lớp cũ chuyển kỳ, bài mới không hạn, lớp tắt thủ công, tín hiệu mâu thuẫn, hạn qua nửa đêm, đổi hoặc bỏ hạn, nộp và huỷ nộp, lỗi phân trang, đổi tài khoản và ngắt trong lúc tải. Kiểm tra cả tình huống đã gặp trên Gmail thật với một lớp và bốn bài không hạn. Chạy kiểm thử Rust desktop, lõi Android và build ứng dụng Android. Ghi riêng kết quả trên dữ liệu mô phỏng và thiết bị thật. Không tự phát hành.
