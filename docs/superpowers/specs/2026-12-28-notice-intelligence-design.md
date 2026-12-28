# Giai đoạn 1 · Gộp thông báo và nhận diện hạn trên Lumus

## Kết quả người dùng cần thấy

Trên mỗi thiết bị, cùng một thông báo xuất hiện ở nhiều nguồn chỉ tạo một thẻ trong hộp thông báo và một lần báo cho cùng sự kiện. Thẻ mở được từng bản gốc. Nếu nội dung có hạn nộp, Lumus áp dụng phương án B. Khi có đủ bằng chứng, Lumus tự tạo hoặc cập nhật hạn và áp dụng lịch nhắc đã chọn. Khi còn nghi ngờ, người dùng xem câu gốc và xác nhận. Tin mới, thay đổi thực sự và từng mốc nhắc đã cấu hình là các sự kiện khác nhau.

Ví dụ, FIT đăng tin đăng ký HK2 đợt 1 và diễn đàn Courses đăng lại kèm liên kết đến đúng bài. Người dùng thấy một thẻ với hai nguồn. Hạn 17h ngày 05/01/2027 xuất hiện một lần. Nếu chính FIT cập nhật bài để gia hạn đến 17h ngày 07/01/2027 cho đúng đợt đó, thẻ hiện cả hạn cũ và mới, chỉ báo thay đổi một lần. Đợt 2 vẫn có thẻ riêng.

## Phạm vi dữ liệu

- Dùng các tin trường và khoa đang được theo dõi, diễn đàn và bài tập Courses, bài Classroom đang theo dõi. Dùng thông tin kỳ, lớp và lịch thi từ Portal để đối chiếu khi có. Portal hiện chưa cung cấp luồng tin văn bản riêng trong dữ liệu lịch. Giữ nguyên quy trình cập nhật lịch học và lịch thi.
- Hợp nhất ở hộp thông báo và trước khi gửi thông báo hệ thống. Giữ nguyên bài gốc, danh sách tin từng nguồn, mã bài, liên kết nộp, trạng thái đã nộp và dữ liệu môn. Hai nơi nộp độc lập vẫn có hai nghĩa vụ, kể cả khi môn đã gộp hoặc trùng giờ. Một tin nhắc về bài đã có chỉ liên kết tới bài đó.
- Xử lý tại máy trên desktop và Android bằng lõi Rust dùng chung. Phạm vi này chưa bao gồm Gmail, Outlook, huấn luyện mô hình mới, phân hạng cá nhân hay tóm tắt. Không gửi nội dung lên dịch vụ AI.

## Quyết định gộp

Chọn cách kết hợp phân tích tiếng Việt sẵn có với kiểm tra định danh. So khớp URL đơn thuần bỏ sót bản đăng lại ở trang khác. Chỉ dùng điểm tương đồng ngữ nghĩa dễ gộp nhầm những bài cùng mẫu. Mô hình hiện có hỗ trợ nhận diện ý định trong thông báo, chưa được kiểm chứng như bộ phân loại cặp văn bản.

1. Sau khi lọc theo tài khoản, nguồn, lớp và tuỳ chọn thông báo, lấy định danh gốc, liên kết cụ thể, tiêu đề, nội dung khả dụng và ngày đăng. Phân biệt ngày đăng với thời điểm tải về. Giữ mã môn, kỳ, năm, khoá, lớp, nhóm, đợt, số bài và đối tượng áp dụng khi chuẩn hoá. Trang chủ, trang môn và liên kết chung đến biểu mẫu dùng nhiều lần không đủ định danh.
2. Xét quan hệ với sự kiện gốc. Khác đối tượng, khác đợt hoặc khác yêu cầu nộp thì giữ riêng. Không gộp bắc cầu qua tin thiếu thông tin. Bản cùng định danh phải được kiểm tra thay đổi nội dung trước khi loại trùng.
3. Cùng liên kết cụ thể hoặc mã thông báo trong cùng phạm vi, nội dung tương thích, hoặc cùng nội dung đầy đủ có chi tiết phân biệt và cùng phạm vi rõ ràng thì gộp. Đối với tin diễn đạt khác, dùng kết quả phân tích hành động, đối tượng và thời gian để tìm ứng viên. Nếu thiếu bằng chứng định danh, chỉ đề xuất gộp. Cùng ngày giờ hoặc tiêu đề chung như “Bài tập tuần 3” chưa đủ.
4. Phân biệt bản sao, cập nhật, huỷ, liên quan và độc lập. Bản sao đến sau bổ sung nguồn âm thầm. Bản cập nhật làm thay đổi việc cần làm thì báo một lần. Tin liên quan, chẳng hạn công bố kết quả sau đợt đăng ký, vẫn đứng riêng. Cho phép tách gộp nhầm, ghi nhớ quyết định cho các bản đó qua lần đồng bộ sau.

## Hạn và thay đổi

Dùng phân tích ngoại tuyến trong `intelligence.rs`, bộ trích ngày và câu dẫn trong `news_deadlines.rs`, kết quả PDF đã có và luồng đề xuất trong `adjust.rs`. Khi AI bị tắt hoặc mô hình không khả dụng, vẫn đối chiếu định danh và hạn có cấu trúc. Chuyển các suy luận cần mô hình sang duyệt. Không dùng điểm phân loại ý định làm xác suất hai sự kiện trùng nhau.

| Bằng chứng | Hành động |
|---|---|
| Bài Courses hoặc Classroom có hạn chính thức | Giữ hạn và trạng thái từ đúng bài. Tin đăng lại không tạo việc riêng. |
| Văn bản đầy đủ có một hành động áp dụng rõ cho người dùng, một hạn tương lai có ngày, năm và giờ rõ ràng, câu dẫn khớp, không mâu thuẫn hay trùng việc đã có | Tự tạo một hạn cục bộ có liên kết nguồn, cho sửa hoặc hoàn tác ngay trên thẻ. |
| Ngày mở đăng ký, ngày công bố kết quả, lịch nghỉ, câu phủ định hoặc thời hạn đã qua | Không tự tạo hạn hay nhắc quá hạn. |
| Tin chỉ có tiêu đề, nội dung bị cắt, thiếu giờ, mốc tương đối, nhiều nghĩa vụ hoặc chưa xác định đúng đối tượng | Hiện đề xuất nếu có căn cứ. Cho bổ sung phần thiếu, lưu hoặc bỏ qua. Không mặc định 23h59. Khi chỉ có tiêu đề, có thể phân tích lại khi tải được nội dung. |
| Cùng sự kiện có đính chính hoặc gia hạn rõ ràng từ chính nguồn, phiên bản mới xác định được, khớp hạn đang lưu | Cập nhật đúng hạn tự tạo còn mở và chưa bị sửa tay, giữ mã việc, tính lại lịch nhắc và bỏ mốc cũ. Xử lý cả thay đổi chỉ khác giờ trong cùng ngày. |
| Hai nguồn khác hạn, chưa rõ phiên bản nào thay thế, tin báo huỷ hoặc việc đã sửa tay | Hiện các bằng chứng cạnh nhau và yêu cầu xác nhận. Giữ nguyên hạn và lịch nhắc đang có trong lúc chờ. Không tự xoá việc hoặc đánh dấu đã nộp. |

Tách từng hành động trong một tin trước khi so ngày. Khi người dùng duyệt, kiểm tra lại phiên bản nguồn, hạn cũ và trạng thái hoàn thành. Không ghi đè thay đổi mới hơn. Không tạo lại việc đã xoá, hoàn tác, bỏ qua hoặc hoàn thành khi đồng bộ lại cùng phiên bản. Nếu có bài chính thức đến sau, chỉ thay thế hạn tự tạo khi liên kết đúng bài và việc chưa bị sửa. Trường hợp khác đưa ra duyệt.

## Tích hợp và lưu trạng thái

- Dùng một quyết định chung cho hộp thông báo, tác vụ nền và khi làm mới. Đối chiếu cả trong cùng đợt và với lịch sử đã lưu trước bước tổng hợp thông báo trong `reminders.rs`. Giữ riêng khoá nhóm sự kiện và khoá lần báo gồm phiên bản thay đổi hoặc mốc nhắc. Việc tự tạo từ tin vừa báo không phát thêm một thông báo “việc mới”. Thứ tự nguồn trả về không làm đổi nhóm. Tôn trọng giờ yên lặng, nguồn bị tắt, tin ẩn, mốc cài đặt và cơ chế bỏ qua tin cũ lần đầu.
- Giữ định dạng thông báo cũ và các mục đã ghim. Lưu liên hệ giữa các bản gốc, phiên bản, quyết định duyệt và mã việc theo tài khoản trên thiết bị. Mở thẻ từ mọi liên kết thông báo cũ còn hợp lệ. Danh sách, bộ đếm và thao tác đọc dùng cùng nhóm. Khi gỡ nguồn, bỏ dữ liệu thuộc nguồn đó và giữ bản còn được phép xem. Nếu mất nguồn cuối, ngừng nhắc hạn tự tạo chưa xác nhận. Giữ việc người dùng đã xác nhận hoặc sửa, gỡ liên kết và trích dẫn riêng tư của nguồn đã ngắt. Không chuyển dữ liệu qua tài khoản. Dọn dữ liệu phụ theo vòng đời thông báo và việc, kể cả khi xoá dữ liệu ứng dụng.
- Tận dụng luồng việc riêng và nhắc hạn, bổ sung dấu nhận biết hạn suy ra tự động. Các hạn này hiển thị trong Hôm nay, Deadline và Lịch. Chặn xuất tự động sang Google Calendar cho đến khi người dùng xác nhận, kể cả khi đã bật đồng bộ việc riêng. Giữ nguyên quy tắc đồng bộ của việc do người dùng tự tạo.
- Dùng khoá ghi và lưu nguyên tử hiện có. Xử lý lại cùng đầu vào phải cho cùng kết quả. Lỗi gửi không được đánh dấu đã gửi. Lỗi đọc lịch sử không được ghi đè bằng danh sách trống. Khi thiếu dữ liệu để đối chiếu, ưu tiên giữ thông báo và hạn gốc. Kiểm tra lại tài khoản trước khi ghi và gửi. Hai thiết bị vẫn có lịch sử gửi riêng.
- Desktop và Android hiển thị cùng kết quả qua Rust và UniFFI. Chi tiết thẻ có danh sách nguồn, câu dẫn, hạn cũ và mới nếu có, cùng thao tác xác nhận, sửa hoặc bỏ qua phù hợp. Tận dụng luồng duyệt thay đổi và biểu mẫu hiện có. Không hiển thị hai đề xuất từ hai bộ phát hiện cho cùng một thay đổi.

## Tiêu chí nghiệm thu

1. Phát lại cùng tin từ hai nguồn trong một lần và hai lần đồng bộ, đảo thứ tự, khởi động lại và thử lại sau lỗi gửi. Kiểm tra số thẻ, nguồn, lần gửi, việc và mốc nhắc riêng biệt.
2. Kiểm tra K24/K25, HK1/HK2, đợt 1/2, bài 1/10, hai nơi nộp riêng, tin trung gian thiếu mã, tiêu đề giống nhau và hai việc cùng hạn. Không mất nghĩa vụ nào.
3. Thử ngày mở, hạn đóng, ngày công bố trong cùng tin, hạn thiếu giờ, phủ định, nhiều hạn, PDF, cùng URL được sửa, gia hạn cùng ngày, huỷ và nguồn cũ đến muộn. Kiểm tra cả khi tắt AI.
4. Kiểm tra sửa tay, hoàn tác, tách nhóm, bỏ qua, đã nộp, huỷ nộp, giờ yên lặng, đổi tài khoản, ngắt kết nối, dữ liệu cũ, ghim, lỗi lưu và đồng bộ Calendar. Không gửi lại hoặc tự xuất hạn chưa duyệt.
5. Chạy kiểm thử Rust trên cả hai đích, Kotlin và build debug. Kiểm tra trực quan thẻ và phần duyệt trên desktop và Android. Đánh giá riêng gộp đúng, gộp nhầm, hạn đúng và cập nhật sai trên bộ tình huống tiếng Việt. Nếu hiệu chỉnh mô hình, tách train/dev/eval và chỉ chọn ngưỡng trên dev. Chưa có số đo để cam kết độ chính xác.
