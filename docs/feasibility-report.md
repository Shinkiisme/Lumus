# Báo cáo khả thi CourseFlow

Phép thử ngày 22/11/2026 đọc dữ liệu thật từ phiên sinh viên HCMUS. PoC hiện tại xác nhận luồng assignment trên một mẫu có giới hạn. Điều kiện cho collector production còn phụ thuộc vào trường hợp quiz, hạn riêng và hành vi chạy nền.

## Kết quả

| Trạng thái | Hạng mục | Bằng chứng |
| --- | --- | --- |
| Verified | Dữ liệu nhiều môn | Calendar có 22 deadline assignment khác nhau trong hai tháng. PoC đọc trạng thái của 8 bài từ 5 môn. |
| Verified | Assignment đã nộp, chưa nộp | Trong mẫu 8 bài, 4 bài được xác nhận đã nộp và lọc ra, 4 bài chưa nộp tạo thành 4 bản ghi JSON. |
| Verified | Pagination Timeline | Dùng `lastid` đi tiếp qua các trang có 4, 4, 2 và 0 mục. Không có sự kiện trùng giữa các trang. |
| Verified | Session khách | Các trang bảo vệ đã thử trả 303 về trang đăng nhập. PoC yêu cầu đúng origin và Dashboard. |
| Partially verified | Overdue | Cả 4 bài chưa nộp trong mẫu đều đã qua hạn và vẫn có mặt trong kết quả. Khả năng gửi bài sau cutoff tùy cấu hình từng bài. |
| Partially verified | Múi giờ | Deadline sử dụng Unix timestamp của Moodle và chuẩn hóa sang UTC. Test kiểm tra giữ đúng thời điểm. Cần đối chiếu thêm thời gian hiển thị với cấu hình timezone khác của Moodle. |
| Partially verified | Lỗi mạng | Test cục bộ mô phỏng lỗi khi đọc một bài và xác nhận kết quả là partial. Chưa kiểm tra phục hồi kết nối và retry của collector nền. |
| Partially verified | Official Web Services | Public config báo Mobile service bật. Chưa xác nhận đường cấp quyền dùng lại được dành cho CourseFlow, hay quyền từng hàm với token sinh viên. |
| Blocked | Draft và yêu cầu nộp lại | Quy tắc có đối chiếu upstream và test cục bộ cho draft. Phiên kiểm tra chưa có mẫu thật được xác nhận. |
| Blocked | Quiz mới, quiz đã hoàn thành và optional retry | Calendar hai tháng và 9 danh sách quiz đã kiểm tra chưa cho mẫu thật. |
| Blocked | Hạn riêng, đổi hạn, bài ẩn hoặc bị xóa | Chưa có cặp quan sát trước và sau cho các thay đổi này. Không dùng sự vắng mặt trong Timeline để suy ra trạng thái. |
| Blocked | Chính xác phiên bản Moodle HCMUS | Các cấu hình và trang đã kiểm tra không công bố version. |
| Verified | Đồng bộ không mở tab trong Brave | Probe MV3 dùng phiên Brave đang đăng nhập, trả `coursesTabsOpen: 0`, `status: "ok"` và 2 sự kiện Timeline. Chưa chạy cùng phép thử trên Chrome hoặc khi trình duyệt tắt hoàn toàn. |
| Unsupported | Dùng iCal làm nguồn duy nhất để lọc bài đã nộp | Feed lịch cung cấp sự kiện. PoC cần xác nhận trạng thái nộp riêng của từng bài. |
| Assumption | Course-module ID ổn định khi hạn đổi | ID dựa trên đường dẫn hoạt động và độc lập với ID sự kiện Calendar. Cần đối chiếu với lần giảng viên đổi hạn hoặc tạo user override thực tế. |

## Điều kiện để xây dựng và phát hành

Đã chọn phát triển pilot cho assignment cá nhân trên cơ sở dữ liệu thật và phép thử nền trong Brave. Luồng đồng bộ dùng token CourseFlow riêng và bảo toàn bản ghi khi phiên lỗi hoặc phạm vi chưa đầy đủ. Quiz tiếp tục nằm trong phạm vi dự án. Phân loại trạng thái quiz cần mẫu thật trước khi phát hành.

Collector của pilot đọc lại dữ liệu thật trong Brave. Nó chuẩn hóa 12 bài cần làm từ 5 môn và nhận diện 12 bài đã nộp. Tên môn, tên bài và ID được giữ trong phiên, chỉ số đếm được dùng làm bằng chứng.

Website và backend pilot đã deploy lên Vercel và Supabase. Cron gửi nhắc đã chạy thành công trên Supabase. Bản MV3 được đóng gói để cài nội bộ. Việc phân phối qua Chrome Web Store cần hoàn tất điều khoản Courses, tài khoản nhà phát hành và kiểm duyệt của Google. [CourseFlow HCMUS](https://courseflow-hcmus-pilot.vercel.app)

Luồng production đã được kiểm thử với tài khoản Google thử nghiệm, extension CourseFlow 0.1.0 và dữ liệu thật trong Brave. Dashboard đọc 12 deadline của 5 môn từ Supabase, với link canonical về Courses. Lượt đồng bộ kế tiếp cập nhật thời điểm thành công khi có 0 tab Courses. Cron đã gọi worker gửi nhắc qua HTTP 200. Chưa thử giao Web Push đến thiết bị đã đăng ký.
