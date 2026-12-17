# Google Calendar trên Lumus desktop và Android

## Mục tiêu và phạm vi

Dùng Google Calendar để chia sẻ sự kiện cá nhân giữa Lumus desktop và Android mà không cần máy chủ riêng. Cả hai bản dùng chung quy tắc xử lý trong Rust. Giữ khoảng đồng bộ hiện hành từ hôm qua đến hết 35 ngày tới theo múi giờ địa phương. Hiển thị rõ khoảng này trong Cài đặt. Không đồng bộ thông tin đăng nhập Courses, tài liệu, trạng thái đọc hay hồ sơ học tập.

## Kết nối và chọn lịch

Cài đặt → Google Calendar hiển thị tài khoản, lịch Lumus đang kết nối, lần thành công gần nhất, lỗi và nút Đồng bộ ngay. Android dùng cơ chế cấp quyền của Google trên thiết bị, không đưa thông tin bí mật của desktop vào APK. Người dùng tự chọn tài khoản và cấp quyền.

- Ưu tiên lịch Lumus hoặc CourseFlow đã liên kết qua ID. Thiết bị thứ hai phải chọn đúng lịch có sẵn, xác minh quyền và nguồn trước khi ghi. Không dùng tên lịch làm căn cứ duy nhất. Nếu chưa xác minh được lịch cũ, yêu cầu chọn hoặc tạo mới rõ ràng.
- Chỉ xin quyền nhận diện tài khoản, xem danh sách lịch và quản lý lịch do ứng dụng tạo.
- Ngắt kết nối dừng đồng bộ và giữ việc cá nhân cục bộ. Không xoá lịch trên Google. Không đề nghị xoá toàn bộ lịch có chứa sự kiện cá nhân khi ngắt kết nối.
- Tách dữ liệu theo tài khoản và ID lịch. Khi đổi tài khoản, không tự đẩy việc của tài khoản trước lên tài khoản mới. Không ghi mã truy cập, liên kết riêng hoặc nội dung lịch vào log.

## Quy tắc dữ liệu

| Nguồn | Hành vi |
|---|---|
| Sự kiện cá nhân trên lịch Lumus | Tạo, sửa và xoá theo hai chiều giữa hai thiết bị và Google. Hiển thị trên Hôm nay, lịch tuần và tháng. |
| Việc riêng có hạn do Lumus tạo | Giữ liên kết theo ID ổn định, nhận thay đổi tiêu đề và thời gian. Giữ trạng thái hoàn thành, ghi chú và liên kết tin trường khi Google không thay đổi các trường này. Phân biệt hoàn thành với xoá. |
| Lịch học, thi, hạn nộp Courses | Lấy dữ liệu trường làm gốc. Khi phát hiện sửa hoặc xoá từ Google, hiện nội dung đối chiếu để chọn giữ bản trường hoặc áp dụng ngoại lệ cá nhân. Không ghi vào Courses hay Portal. |
| Lịch Google khác | Không tải, hiển thị hay sửa sự kiện trên các lịch này. |

Sự kiện có thời lượng giữ cả giờ bắt đầu và kết thúc, không ép thành deadline. Phân biệt sự kiện cả ngày, qua đêm, nhiều ngày và chuỗi lặp. Hiển thị đúng ngoại lệ dời hoặc huỷ một lần. Khi sửa chuỗi, phân biệt một lần với cả chuỗi. Giữ thuộc tính ngoài phạm vi Lumus như khách mời và đường dẫn họp. Sự kiện cá nhân dùng ký hiệu Việc riêng, có nhãn nguồn khi mở. Không gửi nhắc trùng cho lịch ngoài.

## An toàn khi đồng bộ

Đọc thay đổi từ Google trước khi xuất, kể cả lúc dữ liệu cục bộ không đổi. Dùng ID tài khoản, lịch, sự kiện và lần lặp để khớp. Giữ dấu nhận diện Lumus và CourseFlow cũ. Lần kết nối đầu tiên nhập và đối chiếu trước khi cho phép xoá. Cần xác minh khả năng dùng chung lịch giữa dự án Google của desktop và Android trước khi bật ghi trên thiết bị thứ hai.

So với lần đồng bộ thành công gần nhất để phân biệt sửa một phía, sửa cả hai phía và xoá. Không suy ra việc xoá từ sự kiện biến mất khỏi khoảng ngày, hồ sơ chưa tải, máy chưa đăng nhập Portal, lỗi quyền hoặc kết quả thiếu trang. Chỉ lan truyền xoá khi có bằng chứng rõ ràng. Nếu hai bên thay đổi khác nhau, giữ cả hai phiên bản và chờ chọn. Kiểm tra lại phiên bản ngay trước khi ghi. Không tự khôi phục sự kiện cá nhân đã bị xoá.

Lưu thay đổi ngoại tuyến vào hàng đợi bền vững. Thử lại an toàn sau lỗi, tránh tạo trùng khi ứng dụng bị ngắt giữa lúc Google nhận yêu cầu và lúc lưu kết quả. Không nâng mốc đồng bộ nếu tải thiếu trang. Khi mất quyền, giữ bản lưu an toàn và yêu cầu kết nối lại. Dùng lịch chạy nền sẵn có và nút đồng bộ thủ công, không cam kết cập nhật tức thời.

## Kiểm chứng và bàn giao

1. Kiểm thử Rust với dữ liệu giả cho phân trang, mất mạng, đổi tài khoản, đọc thiếu, xoá, hoàn thành, xung đột, lịch lặp, cả ngày, múi giờ và nâng cấp bản cũ. Xác nhận không có yêu cầu ghi nào tới lịch khác.
2. Kiểm thử giao diện hai nền tảng, gồm từ chối quyền, chọn lịch, phân biệt nguồn, xem chi tiết, thay đổi ngoại tuyến và xử lý xung đột. Cập nhật tài liệu và mô tả quyền riêng tư.
3. Chạy test, clippy, Gradle và build APK. Cài đè lên vivo bằng install -r, kiểm tra thời điểm cài đầu, mở app và log crash. Không gỡ ứng dụng hay xoá dữ liệu.
4. Thử đồng bộ qua hai thiết bị với lịch thử sau khi được cấp quyền. Không dùng lịch thật để thử xoá. Báo riêng mọi phần chưa xác minh được do thiếu cấu hình Google, quyền hoặc thiết bị.
