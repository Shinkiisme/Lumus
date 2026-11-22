# Pilot Assignment

Người dùng đã chọn triển khai assignment trước, với Quiz tiếp tục thuộc phạm vi CourseFlow.

- Extension WXT đọc Dashboard và Calendar trong phiên HCMUS. Calendar bổ sung các bài vắng mặt trên Timeline, nên pilot dùng Calendar cho ứng viên từ tháng trước đến tháng sau. Kiểm tra assignment đã lưu ngoài cửa sổ bằng URL chuẩn. Chỉ lấy tên môn, tên bài, hạn, trạng thái và URL. Bài nhóm và trạng thái lạ được giữ để kiểm tra.
- Website Next.js dùng Supabase Auth Google. Mã ghép nối ngắn hạn dùng một lần, đổi lấy token thiết bị chỉ có quyền đồng bộ. Hash cả hai phía Supabase. Người dùng có thể thu hồi token thiết bị. Token Moodle ở trong trình duyệt.
- PostgreSQL quản lý quyền sở hữu bằng RLS. RPC ghép nối có quyền hẹp. RPC đồng bộ cấp lượt xử lý và áp dụng thay đổi trong giao dịch. Chỉ xóa assignment đã được kiểm chứng đã nộp trong phạm vi đọc thành công. Lỗi mạng, lỗi AJAX và phiên hết hạn giữ nguyên bản ghi trước đó. Assignment thiếu bằng chứng vì giới hạn phạm vi, lỗi quyền riêng lẻ hoặc xung đột hạn không bị loại chỉ vì vắng mặt.
- Dashboard có danh sách theo hạn, số liệu tính từ danh sách, lịch tháng và tuần, bộ lọc, trạng thái đồng bộ, onboarding và thiết lập. Tông graphite và cam trên landing, bố cục phẳng, mật độ gọn trong ứng dụng. Minh họa dùng luồng Courses thật thay cho bảng deadline giả.

## Thứ tự thực hiện

1. Tạo pnpm workspace và migration Auth/RLS, ghép nối và đồng bộ. Chạy migration với cơ sở dữ liệu thử nghiệm riêng. Kiểm tra hai người dùng, token hết hiệu lực và snapshot lỗi.
2. Đóng gói collector WXT, dùng phép thử MV3 làm cơ sở. Kiểm tra thao tác chuẩn hóa, hạn có xung đột, trang lạ, session hết hạn và payload partial.
3. Xây web App Router và kiểm tra gia nhập từ Google, mã ghép, trạng thái rỗng và hiển thị trên điện thoại. PWA và thông báo dùng luồng đăng ký thiết bị có chỉ báo hỗ trợ rõ ràng.
4. Chạy kiểm tra tĩnh, build và kiểm tra trình duyệt. Hạ tầng triển khai cần quyền Supabase Cloud, Google OAuth, Vercel và Chrome Web Store.
