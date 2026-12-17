# Lumus Android, trải nghiệm hằng ngày và lịch tổng hợp

Ngày 17/12/2026

Giữ năm tab hiện có, giao diện sáng và tối, cỡ chữ hệ thống và cách nhập ngày giờ hiện tại. Không dùng dấu chấm giữa để ngăn cách thông tin. Mỗi đợt phải dùng được với dữ liệu đã lưu của bản Android trước. Không yêu cầu đăng nhập lại. Hai nền tảng dùng chung quy tắc Rust, mỗi thiết bị lưu dữ liệu riêng.

## Đợt 1. Thao tác hằng ngày

- Trong Deadline, Môn học và Lịch thi, nút tìm kiếm mở ô nhập ngay trong tab. So khớp không phân biệt hoa thường, dấu tiếng Việt hay đ/Đ với d. Tìm theo tên bài, tên hoặc mã môn, lớp và phòng khi có. Tìm trong phạm vi bộ lọc hiện tại. Xoá truy vấn để trở về danh sách. Hiện rõ khi không có kết quả.
- Deadline mặc định nhóm theo ngày, có thể đổi sang nhóm theo môn. Giữ quy tắc lọc quá hạn hiện tại. Không gộp nhầm hai môn trùng tên ở hai nguồn. Việc riêng có nhóm riêng. Mỗi bài vẫn mở được chi tiết.
- Trong chi tiết Môn học, xác nhận trước khi đánh dấu kết thúc. Cho phép mở lại. Theo quy tắc Ended của desktop, ẩn buổi học và học bù từ hôm nay theo mã môn và học kỳ. Nếu thiếu định danh, chỉ đổi trạng thái trong danh sách. Giữ nguyên bài, tài liệu và lịch thi.
- Mỗi tài liệu đang tải hiển thị tiến độ theo số byte nếu biết dung lượng, nếu không thì dùng chỉ báo đang tải. Khi lỗi, cho thử lại và giữ bản đã tải thành công. Mở Kế hoạch năm học từ Lịch thi, Chương trình đào tạo từ Môn học. Dùng hồ sơ học tập để chọn PDF, tải khi người dùng mở, dùng bản lưu khi mất mạng và cho biết nếu chưa có bản lưu.
- Chuông mở hộp thông báo. Cho đọc toàn văn, mở nguồn, đánh dấu đã đọc hoặc chưa đọc, đánh dấu tất cả đã đọc, ghim hoặc bỏ ghim và xoá có xác nhận. Ghim lên đầu, mới nhất trước trong mỗi nhóm. Mở chi tiết đánh dấu đã đọc. Hôm nay chỉ hiện thông báo chưa đọc. Xoá khỏi hộp thư không xoá bài, lịch hoặc làm thông báo cũ được gửi lại.
- Nhớ tab chính gần nhất qua lần mở app. Ưu tiên màn thiết lập bắt buộc và đích của thông báo đẩy. Nếu tab lưu không hợp lệ, mở Hôm nay.

## Đợt 2. Lịch và thay đổi lịch

Từ Hôm nay mở Lịch ngay cả khi chưa kết nối Portal. Dùng lại màn lịch tuần trong Timetable.kt. Chuyển Tuần hoặc Tháng giữ nguyên ngày chọn. Có nút về hôm nay, lùi và tiến theo khoảng đang xem. Tuần bắt đầu thứ Hai. Lưới tháng phân biệt ngày có sự kiện bằng ký hiệu kèm mô tả cho trình đọc màn hình. Bên dưới là danh sách theo giờ của ngày chọn, gồm buổi học, ca thi, hạn nộp và việc riêng. Mở chi tiết và quay lại giữ ngày đang xem. Giữ cả các sự kiện trùng giờ. Môn chưa có ca vẫn ở Lịch thi.

Dùng dữ liệu cục bộ khi đổi ngày. Chỉ lấy buổi học cho khoảng đang hiển thị qua lessons, kể cả ngày đầu và cuối lưới tháng. Portal bổ sung thời khoá biểu. Xem lịch thi công khai không yêu cầu Portal. Các mục khác vẫn hoạt động khi thiếu lịch học. Không nhân đôi kỳ thi đã được bộ xử lý lịch thi hợp nhất.

Sau khi có tin diễn đàn hoặc tin trường mới, dùng bộ nhận diện của desktop trên thiết bị. Xử lý nghỉ học, học bù, đổi phòng một buổi hoặc dài hạn, ca thi riêng và gia hạn việc đã tạo từ tin trường. Tôn trọng công tắc từng loại trong phần tuỳ chỉnh thông báo. Không dời bài Moodle hoặc việc tự nhập không liên kết tin.

- Khi đạt điều kiện tự áp dụng của desktop, cập nhật lịch và hiện thay đổi cùng nút Hoàn tác trên Hôm nay. Nếu thiếu căn cứ hoặc có nhiều ca, hiện đề xuất với nguồn, trích đoạn, thời gian và nút Áp dụng hoặc Bỏ qua. Không tự chọn thay người dùng.
- Kiểm tra lại trạng thái theo định danh khi thao tác. Không ghi đè lựa chọn thủ công mới hơn. Chỉ hoàn tác gia hạn nếu việc vẫn mang hạn đã áp dụng. Nếu dữ liệu đã đổi, giữ phiên bản hiện tại và báo cho người dùng.
- Đồng bộ lại cùng một tin không tạo thêm sự kiện hoặc hiện lại đề xuất đã bỏ qua. Khi lưu lỗi không báo thành công. Sau thay đổi cập nhật Hôm nay, Lịch thi, Deadline, lịch tổng hợp và dữ liệu dùng để nhắc hạn.

## Cách tích hợp

Tận dụng các mô-đun adjust, subjects, school, reminders và portal đã có. Tách phần xử lý gắn với Iced khi cần để hai nền tảng dùng cùng quy tắc. Viết thêm các hàm UniFFI trong core Android cho dữ liệu và thao tác còn thiếu. Compose hiển thị từ LumusModel. Thực hiện đọc ghi và tải trên luồng nền. Không ghi đè dữ liệu đang có nếu đọc tệp thất bại. Giữ tương thích dữ liệu cũ bằng giá trị mặc định cho trường mới. Trạng thái đọc, ghim và xoá phải nhận diện đúng thông báo kể cả khi nhiều tin đến cùng giây. Không ghi thông tin đăng nhập vào log.

Không thêm tab, không chuyển giao diện Iced sang Android, không thêm dịch vụ máy chủ. Nộp bài, Google Calendar và phát hành APK có chữ ký ở ngoài hai đợt.

## Kiểm chứng trước khi bàn giao

1. Test Rust cho đọc dữ liệu cũ, môn kết thúc và mở lại, thay đổi lịch trùng, nhiều ca, bỏ qua, hoàn tác, sửa tay sau gia hạn và lỗi lưu. Chạy test và clippy cho desktop lẫn core Android.
2. Test Kotlin cho tìm không dấu, lọc và nhóm, tab khôi phục, thông báo trùng giờ, tuần qua năm, tháng nhuận, sự kiện trùng giờ và lịch khi thiếu Portal.
3. Build APK debug và chạy thử trên máy ảo ở cả hai giao diện. Kiểm tra bàn phím, màn hình hẹp, mất mạng, tiến độ tải, mở lại sau khi đóng và điều hướng từ thông báo. Dùng dữ liệu thử cho tác vụ thay đổi lịch hoặc xoá tin. Ghi rõ phần chưa thể xác minh bằng tài khoản thật.
4. Cập nhật hướng dẫn Android theo tính năng đã kiểm chứng và phân biệt nguồn lịch thi với thời khoá biểu Portal.
