# Tích hợp Moodle trong CourseFlow

## Luồng đã thực thi

1. Dùng Dashboard HCMUS đã đăng nhập. Gọi `core_calendar_get_calendar_monthly_view` cho tháng hiện tại và tháng liền trước. Ngày tháng được xác định theo `Asia/Ho_Chi_Minh`.
2. Lọc sự kiện `modulename=assign` và `eventtype=due`. Lấy course ID và tên từ `course`, tên bài từ `activityname`, hạn từ `timestart`.
3. Kiểm tra link cùng origin. Lấy course-module ID từ `/mod/assign/view.php?id=<cmid>` và dùng `assign:<cmid>` làm ID. Xóa mọi tham số hành động khỏi link chuẩn.
4. Kiểm tra trạng thái trên trang xem assignment. Đọc đúng hàng `submissionstatus` bằng nhãn bản địa hóa từ `core/str`.
5. Loại bài có trạng thái nộp rõ ràng. Giữ bài chưa nộp, draft, reopened hoặc trạng thái chưa xác định trong kết quả của mẫu. Với lỗi đọc, hạn mâu thuẫn hoặc extension chưa đọc được timestamp, bỏ bản ghi đó khỏi mẫu và ghi số đếm riêng.
6. Chuẩn hóa JSON có `external_id`, `course_id`, `course_name`, `activity_type`, `title`, `due_at`, `source_url`, `completion_state` và `last_synced_at`. Timestamp mang ISO 8601 UTC.

PoC lấy tối đa 4 bài có `action` và 4 bài không có `action` mỗi lần. Kết quả luôn có `scope.complete=false`, kể cả khi mọi request trong mẫu đều thành công.

## Nguồn và quy tắc cần kiểm chứng trước tích hợp

- Timeline `core_calendar_get_action_events_by_timesort` hỗ trợ `timesortfrom`, `limitnum` và `aftereventid`. Dùng `lastid` từ trang trước để tiếp tục và phát hiện cursor lặp. Trang rỗng hoàn tất lần duyệt trong cửa sổ đã yêu cầu. Bài có thể vắng mặt vì nhiều lý do, nên sự vắng mặt không đủ bằng chứng hoàn thành. [Moodle Timeline upstream](https://github.com/moodle/moodle/blob/MOODLE_405_STABLE/calendar/externallib.php)
- Calendar trả theo tuần và ngày. Khi nhiều sự kiện cùng trỏ đến một activity mà có giờ khác nhau, PoC báo xung đột. Cần kiểm chứng user override, group override và bảng extension của assignment trước khi chọn hạn hiệu lực. [Moodle Assignment overrides](https://docs.moodle.org/502/en/Assignment_grading_%28tutorial%29)
- Assignment cá nhân dùng các class `submissionstatussubmitted`, `submissionstatusdraft`, `submissionstatusreopened`. Hàng chấm điểm, nhóm và tùy chọn của nhóm cần được xử lý riêng. PoC giữ trạng thái nhóm là chưa xác định. [Moodle Assignment renderer](https://github.com/moodle/moodle/blob/MOODLE_405_STABLE/mod/assign/classes/output/renderer.php)
- Quiz upstream có thể bỏ khỏi Timeline sau khi đóng hoặc sau attempt đã kết thúc. Chờ dữ liệu thật để xác định dấu hiệu attempt hoàn thành, bị bỏ dở, yêu cầu làm lại và thời hạn cá nhân tại HCMUS. [Moodle Quiz calendar callback](https://github.com/moodle/moodle/blob/MOODLE_405_STABLE/mod/quiz/lib.php)

## Chạy lại PoC

Mở [Dashboard Courses](https://courses.fit.hcmus.edu.vn/my/) trong phiên đã đăng nhập. Chạy nội dung [scripts/moodle-poc.js](../scripts/moodle-poc.js) trong ngữ cảnh của tab Courses bằng trình duyệt kiểm thử hoặc DevTools. Script mặc định chỉ trả số đếm. Có thể đặt `includeDeadlines: true` khi cần xem JSON deadline của chính mình tại chỗ.

```sh
node --check scripts/moodle-poc.js
node --test scripts/moodle-poc.test.cjs
```

### Chẩn đoán MV3

Tải thư mục [scripts/background-probe](../scripts/background-probe) bằng **Load unpacked** tại `brave://extensions` hoặc `chrome://extensions`. Trong trình duyệt đã đăng nhập Courses, đóng các tab Courses đang mở, mở popup của extension thử nghiệm và bấm **Kiểm tra đồng bộ nền**.

Worker chỉ cần host permission chính xác của Courses. Nó kiểm tra số tab Courses rồi thử đọc `/my/` và gọi một phương thức Timeline chỉ đọc. Cookie do trình duyệt đính kèm, còn `sesskey` chỉ đi từ Dashboard trở lại endpoint Moodle. Popup chỉ nhận trạng thái và số đếm. Chrome ghi nhận host permission có thể tác động đến xử lý cookie cùng site và cài đặt chặn cookie vẫn có thể ảnh hưởng tới phép thử. [Chrome extension storage and cookies](https://developer.chrome.com/docs/extensions/develop/concepts/storage-and-cookies)

Nếu popup trả `status: "ok"` và `coursesTabsOpen: 0`, có bằng chứng truy cập Moodle từ worker với phiên và cài đặt lưu trữ đã dùng. Nếu trả `login-required`, hãy kiểm tra xem Courses còn phiên ở cùng trình duyệt trước khi kết luận về hỗ trợ nền.
