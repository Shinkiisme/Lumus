# Nộp bài trên CourseFlow và qua MCP

## Mục tiêu

Sinh viên có thể nộp tệp, văn bản hoặc liên kết từ chi tiết bài tập trên Linux và Windows. Trợ lý AI có thể chuẩn bị yêu cầu qua MCP. Người dùng luôn quyết định trong cửa sổ CourseFlow trước khi ứng dụng gửi tệp, ghi bản nháp hay nộp bài. Không thay đổi cách đồng bộ, nhắc hạn và đọc bài hiện có.

## Màn hình duyệt chung

Từ chi tiết bài, chọn **Nộp bài** hoặc tiếp tục dùng **Mở trên Courses**. Màn soạn hiển thị trang Courses, môn, tên bài, hạn nộp theo giờ địa phương và trạng thái hiện tại. Chỉ hiện cách nộp mà bài hỗ trợ. Cho chọn nhiều tệp qua hộp thoại hệ thống, kéo thả, bỏ từng tệp và nhập văn bản hoặc liên kết dưới dạng văn bản. Hiện dung lượng, số tệp và giới hạn do trường cung cấp. Báo lỗi ngay tại mục cần sửa.

**Xem lại** mở bản duyệt có nguồn yêu cầu, danh sách tệp, đường dẫn trên máy, dung lượng và toàn bộ văn bản. Nội dung cũ, phần giữ lại và phần sẽ thay thế phải phân biệt được bằng chữ. Trên cửa sổ hẹp, xếp dọc và cho cuộn phần dài. Giữ phong cách CourseFlow, màu nhấn vừa phải và vùng rê chuột nhỏ. Nút quay lại bảo toàn nội dung đang soạn. Huỷ trước khi gửi không làm thay đổi bài trên trường.

- **Bài nhóm** hiện nhóm và phạm vi tác động. Người dùng phải xác nhận riêng việc thay đổi bài chung. Nếu cần từng thành viên xác nhận, chỉ xác nhận cho người đang đăng nhập. Hiện trạng thái còn chờ sau khi gửi.
- **Bài có nội dung** hiển thị những gì đang có, kể cả bản nháp. Mặc định giữ nội dung cũ. Chỉ thay hoặc bỏ khi đã chọn rõ và xác nhận riêng. Nếu vừa là bài nhóm vừa ghi đè, cần cả hai xác nhận. Không thay âm thầm nội dung có định dạng hoặc tệp nhúng mà ứng dụng không thể bảo toàn.
- **Cam kết nộp bài** hiển thị lời cam kết của trường khi bắt buộc. Người dùng tự đánh dấu đồng ý. Mỗi lần sửa hoặc đổi bài đều huỷ các xác nhận trước đó.
- **Lưu nháp** chỉ hiện khi Courses hỗ trợ. Nếu lưu đồng nghĩa với nộp ngay, chỉ hiện **Nộp bài**. Nút cuối mô tả chính xác hành động. Không dùng Enter mặc định để gửi.

## Truyền dữ liệu

Một mô-đun Rust dùng chung quản lý trạng thái từ soạn, duyệt, gửi đến đối chiếu. Định danh bằng trang, tài khoản, mã bài, lần nộp và nhóm nếu có. Đọc cấu hình bài, quyền sửa và trạng thái trực tiếp từ Courses khi mở và ngay trước khi ghi. Không suy ra quyền ghi chỉ từ danh sách API hoặc dữ liệu lưu trên máy. Kiểm tra loại tệp, số lượng, kích thước, giới hạn từ, hạn chót và khoá bài theo thông tin máy chủ. Nếu thiếu quyền, không rõ nhóm, không xác định được nội dung cần bảo toàn hoặc gặp loại bài chưa hỗ trợ, dừng và cho mở đúng bài trên Courses.

Sau khi xác nhận, dùng đúng phiên của trang đã chọn, tải tệp lên vùng tạm của Moodle, lưu nội dung qua mod_assign_save_submission và gọi mod_assign_submit_for_grading khi cần nộp chính thức từ bản nháp. Giữ nguyên tệp cũ bằng vùng nháp đã đối chiếu hoặc bản sao đã kiểm chứng. Kiểm tra lại phiên bản bài trước khi lưu. Nếu có thay đổi từ thành viên khác, yêu cầu duyệt lại. Không bảo đảm khoá đồng thời giữa các thiết bị.

Chỉ gửi nội dung đã duyệt. Khoá nút gửi trong lúc xử lý. Khi có lỗi, báo bước đã hoàn tất, kể cả tệp đã tải hoặc nháp đã lưu. Không tự gửi lại khi mất kết nối. Đọc lại mod_assign_get_submission_status, phân biệt bản nháp, đã nộp, chờ nhóm và chưa xác minh. Cập nhật danh sách khi trạng thái được xác nhận.

## Kết nối AI

Thêm **Cài đặt → Kết nối AI (MCP)**, mặc định tắt. Máy chủ cục bộ chạy bằng tham số --mcp qua stdio. Cho phép riêng việc đọc danh sách bài, xem yêu cầu và chuẩn bị bài nộp. Nêu rõ dữ liệu được chia sẻ với trợ lý có thể được nhà cung cấp AI xử lý. Phạm vi tập trung vào bài tập.

MCP cung cấp list_assignments, get_assignment và prepare_submission. Chỉ nhận mã bài thuộc tài khoản đã kết nối, văn bản và đề xuất tệp. Chuyển yêu cầu sang ứng dụng qua kênh cục bộ của người dùng, có giới hạn kích thước và thời gian chờ. Người dùng chọn hoặc xác nhận tệp trong ứng dụng trước khi đọc. Không cung cấp công cụ xác nhận, đọc tệp tuỳ ý hoặc trả mã đăng nhập, đường dẫn riêng và nội dung tệp cho MCP. Từ chối yêu cầu hết hạn, bị lặp hoặc bị thu hồi quyền. Không ghi nội dung bài hay thông tin đăng nhập vào nhật ký. Phản hồi phân biệt đang chờ duyệt với đã nộp.

## Nghiệm thu

Kiểm thử bằng máy chủ giả với bài cá nhân, nhóm, thay tệp, cam kết, lưu là nộp ngay, lỗi mạng từng bước, thay đổi đồng thời và bấm hai lần. Kiểm tra MCP bị tắt, quyền riêng, huỷ, phát lại và kết quả trả về. Kiểm tra giao diện sáng, tối, 640×460 và kích thước thường, bàn phím và nội dung dài. Chạy kiểm thử và Clippy trên các đích hỗ trợ. Cập nhật hướng dẫn, quyền riêng tư và README. Không dùng bài thật để thử ghi dữ liệu.
