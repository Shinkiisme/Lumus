# Lumus dùng bộ đọc lệnh E5 trên desktop và Android

## Kết quả người dùng cần thấy

Bản cài có sẵn bộ đọc lớn. Ngay lần đầu mở Hỏi Lumus khi mất mạng, người dùng có thể gõ một câu, xem đề xuất, sửa hoặc huỷ và hoàn tác thay đổi đã xác nhận. Không có bước tải thêm, công tắc chọn mô hình hay đường chạy dự phòng qua bộ nhỏ. Khi bộ lớn gặp lỗi, Lumus báo lỗi và giữ nguyên lịch.

Giữ các chức năng hiện có, gồm hỏi đáp, mở màn hình, tìm tài liệu, chỉnh lời nhắc, sửa chi tiết trên thẻ và xử lý nhiều yêu cầu trong một câu. Không thay đổi dữ liệu đã lưu, quy tắc đồng bộ hay quyền truy cập. Việc tích hợp không bao gồm huấn luyện, phát hành hay thay bản cài đang dùng.

## Bộ đọc được chọn

Bản tham chiếu là vòng 13 trong `/mnt/data/lenh-thu/agent/v8/exec13`. Đã đối chiếu hai gói `h1/pack`, `h2/pack` và `sealed/ranker.json` với `sealed/frozen.sha256`. Dùng phần lập kế hoạch Rust trên nhánh nghiên cứu tại `2ae2812`, gồm bản sửa đệ quy khi đọc “đêm 17”. Các đường dẫn này chỉ dùng để đối chiếu khi tích hợp. Máy xây dựng và bản cài phải hoạt động độc lập với thư mục nghiên cứu.

| Dữ liệu đầu vào | Dung lượng, byte |
|---|---:|
| Hai tệp `int8.onnx` | 45.658.442 |
| Hai tệp `weights.npz` | 4.306.896 |
| Một bản `tokenizer.json` và `labels.json` dùng chung | 460.895 |
| Bộ xếp hạng | 3.660 |
| Tổng trước khi đóng gói và thêm thư viện chạy mô hình | 50.429.893 |

## Kiến trúc và đóng gói

- Dùng một bộ đọc trong lõi Rust mà `apps/desktop/src/command.rs` và `apps/android/core/src/lib.rs` đang chia sẻ. Chạy hai mô hình INT8 bằng ONNX Runtime trên CPU. Đóng gói thư viện theo từng nền tảng để app không cần Python, dịch vụ mạng hay thư viện người dùng tự cài. Cách này giữ cùng phép tính với bản nghiên cứu và chỉ cần một nơi triển khai việc giải mã và xếp hạng. Đổi lại, mỗi bản cài lớn hơn và cần kiểm tra thư viện native trên từng kiến trúc.
- Gắn phiên bản và mã băm cho dữ liệu, kiểm tra khi đóng gói, giữ tệp nhị phân nguyên byte và kèm thông tin giấy phép phân phối của mô hình cùng thư viện. Bản dựng thiếu dữ liệu phải báo lỗi. Không đưa trọng số huấn luyện, bản FP32, lịch mẫu nghiên cứu hay ba tệp `intent.bin`, `tagger.bin`, `split.bin` vào app. Giữ nguyên các tệp nghiên cứu gốc.
- Chỉ khởi tạo bộ đọc khi có câu cần phân tích. Dùng lại phiên suy luận trong tiến trình, giới hạn số lượt chạy đồng thời. Khởi động, đồng bộ và nhắc hạn nền không khởi tạo mô hình. Tách suy luận khỏi luồng giao diện desktop tại `command_ui.rs`, giữ lời gọi Android qua `io` trong `LumusModel.kt`. Chỉ nhận kết quả còn khớp với lượt hội thoại và tài khoản hiện hành.

## Từ câu tiếng Việt đến thẻ

1. `Talk` tiếp tục xử lý chọn bằng số, đồng ý, huỷ và sửa thẻ đang mở. Câu mới đi qua bộ lớn. Giữ các hàm xác định ngày giờ, đối tượng và quyền sửa dùng chung. Gỡ các đường gọi mô hình nhỏ cả khi người dùng nói tiếp.
2. Lấy ảnh chụp lịch qua `Book::world`, gồm giờ địa phương, tên môn, biệt danh và mục đang mở. Tách từ, đánh dấu các mục khớp lịch rồi mã hoá chữ thường. Lấy tên việc và phòng từ nguyên văn. Nếu câu vượt khả năng xử lý, yêu cầu chia câu trước khi đề xuất thay đổi.
3. Tái hiện `choose_new.py` trong Rust. H1 đọc theo vế với trọng số cục bộ 0,45. H2 đọc toàn câu. Mỗi bên tạo tối đa 16 cách hiểu trước khi liên kết các bước. Thử từng phương án trên bản sao lịch, cho bước sau đọc kết quả tạm của bước trước. Bộ xếp hạng chấm cả phương án. Với các phương án có cùng kết quả, giữ điểm cao nhất rồi chuẩn hoá bằng softmax trên các kết quả riêng biệt.
4. Giữ mỗi phương án cùng toàn bộ chuỗi bước của nó cho đến khi người dùng chọn. Không trộn bước đầu của phương án này với phần còn lại của phương án khác. Ví dụ, “dời sang 15h rồi dời thêm 30 phút” phải cho thấy giờ cuối là 15h30. Với nhiều việc độc lập, giữ thứ tự thẻ hiện có. Khi một bước phụ thuộc bị huỷ hoặc sửa, kiểm tra lại các bước sau trước khi đưa ra thẻ mới.
5. Giữ mốc hiện có trong `edit_form.rs`. Nếu phương án đầu đạt 0,8 thì hiện một thẻ. Dưới mức đó, hiện tối đa ba cách khác nhau, bỏ lựa chọn phụ dưới 0,05. Đây là điểm tương đối để chọn cách hiển thị. Nếu chỉ còn một cách thì hiện thẻ đó. Nếu thiếu thông tin, hỏi đúng mục còn thiếu. Không áp dụng ngưỡng lần thứ hai cho từng bước.

## Xác nhận, lỗi và hoàn tác

- Việc đọc câu chỉ tạo đề xuất. Giữ hành vi chọn trên từng nền tảng. Trên desktop, chạm một lựa chọn đã mô tả đầy đủ một thay đổi và không có cảnh báo vẫn được tính là xác nhận. Chọn bằng số, có cảnh báo hoặc còn bước chưa hiển thị thì phải xem thẻ trước khi lưu. Android giữ luồng chọn rồi xác nhận. Không tự chấp nhận các thẻ tiếp theo.
- Trước khi ghi, đối chiếu mục, giá trị cũ và quyền sửa với lịch hiện tại. Nếu đồng bộ đã làm thay đổi nội dung người dùng vừa xem, yêu cầu xem lại. Chỉ cho xoá việc cá nhân. Dùng đường lưu hiện có qua `Book::apply` và Hoàn tác cho mỗi lần xác nhận. Không ghi riêng từ bộ đọc.
- Một câu hỏi thông thường vẫn đến phần hỏi đáp. Nếu thiếu dữ kiện hoặc không biểu diễn đủ thay đổi bằng các thao tác app hỗ trợ, hỏi lại hoặc báo giới hạn, không âm thầm bỏ một phần yêu cầu đã nhận diện.
- Khi không nạp được một trong hai mô hình, lỗi suy luận hoặc dữ liệu đầu ra không hợp lệ, trả về lỗi riêng qua giao diện desktop và UniFFI. Hiện “Chưa đọc được câu lệnh. Lịch của bạn vẫn giữ nguyên.” Không chuyển câu lỗi sang hỏi đáp, thực thi lựa chọn cũ hay ghi nội dung lịch vào nhật ký. Cho phép thử lại và tiếp tục sửa lịch bằng tay.

## Điều kiện kiểm chứng

- So sánh đầu ra Rust với bản tham chiếu trên cùng lịch, thời điểm và câu phát triển. Kiểm tra dấu tiếng Việt, tên phòng B1-305, phủ định, “đêm 17”, loại trừ, xoá đúng việc cá nhân, đổi ý, nhiều vế, câu tra cứu và câu cần hỏi lại. Đối chiếu đối tượng và giá trị cuối của cả câu, thứ tự ba cách hiểu và quyết định hỏi lại.
- Chạy kiểm tra lõi desktop và Android. Thử ngắt mạng từ lần mở đầu, lỗi riêng từng mô hình, chọn bằng số, đổi tài khoản trong khi đọc, đồng bộ giữa xem và lưu, huỷ giữa chuỗi và hoàn tác. Xác minh lịch không đổi khi gặp lỗi hoặc chưa xác nhận.
- Kiểm tra gói Linux, Flatpak, Windows, macOS và APK arm64-v8a, x86_64. Xác minh không còn bộ nhỏ, thư viện chạy mô hình nạp được và giao diện vẫn phản hồi khi hỏi lần đầu. Báo riêng các nền tảng chưa thể chạy thực tế.
- Đo dung lượng tải và sau cài đặt, RAM trước và sau lần hỏi đầu, độ trễ lần đầu và các lần sau. Báo độ đúng lựa chọn đầu, độ đúng trong ba cách, tỷ lệ hỏi lại và đề xuất sai. Mốc 71% trên 620 câu tổng hợp là kết quả nghiên cứu cũ. Cần đo lại trong app. Giữ riêng dữ liệu phát triển và kiểm tra, không dùng đáp án kiểm tra để chỉnh cách đọc, chọn ngưỡng hoặc sửa dự đoán.
