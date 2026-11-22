# Khảo sát Courses HCMUS

Khảo sát ngày 22/11/2026 bằng phiên sinh viên đã đăng nhập thủ công trong Brave. Toàn bộ số liệu dưới đây là số đếm. Tên môn, tên bài, ID thật và nội dung bài nộp không được ghi vào kho mã.

## Quan sát trực tiếp

| Hạng mục | Kết quả |
| --- | --- |
| Đăng nhập | `/`, `/my/`, `/my/courses.php` và `/calendar/view.php` trả 303 về trang đăng nhập với phiên khách. Trang đăng nhập công khai có Microsoft và Google. |
| Dashboard | `/my/` trong phiên sinh viên có khối Timeline và Calendar. Gọi được `core/ajax` và `core/str` của chính Moodle. |
| Timeline | Hai trang đầu trả về 8 sự kiện assignment ở 4 môn, gồm 5 sự kiện quá hạn. Trong lần kiểm tra toàn bộ cửa sổ yêu cầu, kích thước trang là 4, 4, 2, 0 và không trùng ID sự kiện. |
| Calendar | Tháng hiện tại có 11 sự kiện hạn assignment, trong đó 4 sự kiện có mặt dù không có `action`. Tháng liền trước có 11 hạn assignment, trong đó 8 sự kiện không có `action`. Có thêm 1 sự kiện thuộc loại khác. |
| Môn học | `core_course_get_enrolled_courses_by_timeline_classification` với `inprogress` và giới hạn 20 trả 19 môn. Số môn Moodle xếp vào `inprogress` tự nó chưa xác nhận môn nào đang được giảng dạy trong học kỳ này. |
| Assignment | HTML trang sinh viên có hàng trạng thái nộp và hàng trạng thái chấm riêng. Có mẫu chưa nộp và mẫu đã nộp. Các chuỗi giao diện được lấy trực tiếp từ `core/str` theo ngôn ngữ của phiên. |
| Quiz | Hai tháng Calendar không có sự kiện đóng quiz. Trang danh sách quiz của 9 môn được phép truy cập không có liên kết quiz mà sinh viên có thể xem. |
| Moodle Mobile | `tool_mobile_get_public_config` báo Mobile service được bật. Cấu hình công khai và cấu hình Dashboard quan sát được đều không công bố phiên bản chính xác. |

Trang đăng nhập và tên Courses có thể đối chiếu công khai. [Courses HCMUS](https://courses.fit.hcmus.edu.vn/login/index.php)

## So sánh các nguồn

| Nguồn | Mức đầy đủ và độ chính xác | Xác thực, độ bền, tải và chạy nền |
| --- | --- | --- |
| Timeline AJAX | Dữ liệu có cấu trúc, duyệt theo cursor. Thích hợp tìm bài đang hiện diện nhanh. Moodle cũng có thể bỏ mục do đóng, thiếu quyền thực hiện hoặc trạng thái completion. | Dùng phiên web, ít request. Đã kiểm tra trong tab thật. Cần kiểm tra cookie với MV3 service worker để xác nhận chạy nền. |
| Calendar AJAX | Bổ sung ứng viên ngoài Timeline, kể cả mục đã nộp. Có trường giờ Unix và URL activity. Cần kiểm tra override theo từng người dùng. | Vẫn dùng cơ chế AJAX phiên web. Chi phí theo số tháng và thường cần thêm bước kiểm chứng trạng thái. |
| Official Web Services | Bản chuẩn có các hàm đọc assignment, submission, quiz và attempt. Dịch vụ Mobile bật trên HCMUS. Quyền cấp token và phạm vi hàm cho sinh viên CourseFlow còn chưa xác minh. | Có thể hoạt động độc lập với tab nếu có phương án cấp quyền được HCMUS hỗ trợ. Cần xác minh cơ chế cấp quyền và điều khoản trước khi dùng. |
| iCal | Hữu ích cho hạn và lịch, thiếu trạng thái nộp riêng cho assignment và quiz. | Cơ chế phân phối lịch độc lập với AJAX. Link lịch cá nhân có thể mang thông tin cấp quyền và cần được giữ trong trình duyệt. |
| HTML sau đăng nhập | Trang assignment có bằng chứng trạng thái trực tiếp cho từng bài. Ưu tiên dùng cho những trường mà nguồn AJAX đã xác nhận không cung cấp. | Chỉ đọc URL canonical, theo giới hạn và tái xác minh khi cần. Selectors phụ thuộc theme và phiên bản. Chi phí tối đa một GET cho mỗi bài được kiểm chứng. |

Định hướng cho collector dựa trên kết quả hiện tại là Calendar và Timeline cho danh sách ứng viên, sau đó kiểm tra bảng trạng thái assignment khi cần quyết định loại bỏ. Mã Moodle 4.5 được dùng để đối chiếu cơ chế upstream. Phiên bản thực tế của HCMUS còn chưa xác định.

[Moodle AJAX](https://moodledev.io/docs/5.2/guides/javascript/ajax) · [Moodle Calendar API](https://moodledev.io/docs/6.0/apis/core/calendar) · [Moodle External Services](https://moodledev.io/docs/5.2/apis/subsystems/external) · [Moodle iCal](https://docs.moodle.org/503/en/Calendar_export) · [Moodle 4.5 service definitions](https://github.com/moodle/moodle/blob/MOODLE_405_STABLE/lib/db/services.php)

## Điều kiện phát hành

Kết quả phiên sinh viên xác nhận khả năng đọc dữ liệu theo quyền tài khoản đang dùng. Cần xác nhận điều khoản của Courses áp dụng cho extension bên thứ ba và hoàn tất công bố quyền truy cập, mục đích thu thập cùng chính sách quyền riêng tư trước khi phát hành công khai. [Chrome Web Store Program Policies](https://developer.chrome.com/docs/webstore/program-policies/policies)
