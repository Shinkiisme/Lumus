# Lệnh ngoại tuyến trên desktop và Android

Đợt kiểm tra ngày 01/01/2027 trên nhánh `feature/edit-and-commands`. Bản cài có sẵn hai mô hình INT8 của bộ đọc E5 và ONNX Runtime CPU 1.32.0. Chín tệp dữ liệu chiếm 50.425.241 byte trước khi nén. Lõi Rust chỉ nạp bộ đọc khi cần, sau đó dùng lại trong cùng tiến trình. Khi có lỗi, người dùng có thể thử lại hoặc sửa lịch bằng tay. Ba tệp trọng số của bộ cũ vẫn còn trong kho để đối chiếu và kiểm tra đóng gói.

## Khi xác nhận lệnh

- Lumus xếp hạng theo kết quả cuối của cả câu. Nếu điểm đầu từ 0,8 trở lên thì đưa ra một cách. Nếu thấp hơn, Lumus có thể thêm tối đa hai cách khác nhau có điểm từ 0,05. Điểm này dùng để quyết định khi nào cần hỏi lại.
- Trên desktop, bấm trực tiếp một lựa chọn có thể lưu ngay nếu nội dung hiển thị đầy đủ cho một mục, không có cảnh báo và không còn bước sau. Gõ số hoặc chọn trên Android thì vẫn cần xác nhận. Mỗi lần lưu có thể hoàn tác.
- Khi lưu, lõi kiểm tra lại các mục liên quan sau khi lấy khoá ghi. Với buổi học, Lumus so cả thời khoá biểu, điều chỉnh và thông tin kết thúc môn. Điều này bảo vệ cả trường hợp chuyển từ một buổi sang cả chuỗi trong lúc sửa thẻ. Nếu môn khác vừa đổi, đôi khi người dùng cũng phải tạo lại đề xuất.
- Sau khi mô hình đọc, `e5/settle.rs` đối chiếu lại với câu và màn hình. "Buổi này", "bài này" là mục đang mở. Trên Android, đó là buổi học, ca thi hoặc bài nộp mà người dùng bấm vào Hỏi Lumus từ trang chi tiết; khung chat ghi "Đang mở: …" và theo mục đó khi nó được dời. Khi người dùng tự sửa lời, chỉ phần nói sau cùng được giữ. Câu chỉ hỏi về một thay đổi thì không tạo thẻ, còn "dời giúp mình được không?" là lời nhờ.
- "Kết thúc môn Giải tích", "đánh dấu tất cả các môn đã kết thúc trừ Giải tích" và "mở lại môn Giải tích" được đọc bằng mẫu câu trong `command/ending.rs`, không qua mô hình. Thẻ ghi số buổi sẽ gỡ khỏi lịch. Tên môn chưa rõ thì Lumus hỏi lại, chưa tải được danh sách môn thì không đánh dấu gì. Các câu như "môn Giải tích nghỉ luôn rồi" hay "môn này không còn buổi nào" cũng được hiểu như vậy. Lịch thi và hạn nộp của môn vẫn giữ. Môn ghi "Đã nghỉ học" cho tới khi thi xong và không còn bài, rồi tự chuyển sang "Đã kết thúc".
- "Thôi" chỉ bỏ thẻ đang hiện. Các yêu cầu còn lại trong câu vẫn được hỏi tiếp. "Thôi bỏ hết" bỏ tất cả.
- Câu dài hơn 300 ký tự phải tách nhỏ. Một số yêu cầu gồm cả tra cứu và chỉnh lịch cần nhập riêng. Mốc nhắc chung chỉ nhận số giờ tròn từ 1 đến 168.

## Hỏi hay nhờ

Ô chat nhận cả câu hỏi lẫn lời nhờ. Trước khi tạo thẻ, Lumus xét câu đó có phải chỉ để hỏi không.

- `command/ask.rs` chấm điểm câu bằng một mô hình tuyến tính 32 KB. Tên môn và tên bài được che trước khi chấm. Trên 0,6 thì Lumus trả lời, không tạo thẻ. Khi có thẻ đang mở, câu hỏi cũng không bị lấy làm câu trả lời cho thẻ hay tên việc mới.
- Câu chỉ muốn xem như “lịch thi”, “tin học phí” được trả lời ngay trong khung chat nếu phần hỏi đáp nhận ra đúng chủ đề. Lumus chỉ chuyển trang khi câu nói mở hoặc vào trang đó, hoặc khi khung chat không trả lời được. Tài liệu môn vẫn mở ở trang môn học.
- Câu không có động từ nhờ và không nêu thay đổi, như “giờ thi Toán”, không tạo thẻ.
- `tell.rs` trả lời từ lịch: buổi nghỉ, đổi phòng, trùng giờ, chỗ bạn đã sửa, lời nhắc đang bật, một ngày có gì. `how.rs` trả lời về cách dùng app. Điểm số, học phí, quy định điểm danh thì Lumus nói rõ là không có và chỉ nơi xem.
- Không tìm thấy gì thì Lumus phân biệt hai trường hợp: đã hết deadline, hoặc chưa kết nối nguồn nên chưa biết. Nếu còn bài khác hoặc bài quá hạn, Lumus nói còn bao nhiêu.
- Thẻ hỏi "Việc nào?" mà không còn gì để chọn thì được thay bằng câu nói rõ là không còn việc nào.
- Khi không có câu trả lời mà câu có nhắc đến một thao tác, Lumus nói rõ là lịch vẫn giữ nguyên và gợi ý cách nhờ.

Hai bộ câu do một công cụ độc lập viết, mỗi bộ 150 câu hỏi và 150 lời nhờ, được chấm lần đầu khi mã đã chốt. Bản cũ là 0.17.0.

| | Bộ một, cũ | Bộ một, mới | Bộ hai, cũ | Bộ hai, mới |
| --- | ---: | ---: | ---: | ---: |
| Câu hỏi bị coi là lời nhờ | 18/150 | 7/150 | 21/150 | 11/150 |
| Lời nhờ bị coi là câu hỏi | 12/150 | 12/150 | 23/150 | 28/150 |

Sau đó cả hai bộ được thêm vào dữ liệu dạy và ngưỡng hạ từ 0,7 xuống 0,6, nên bản cuối chưa có bộ câu mới để đo. Trên 582 câu nhờ dài mà mô hình chưa thấy, khoảng 15 câu bị coi là câu hỏi, phần lớn là lệnh có điều kiện như “lớp nào đụng giờ thi thì cho nghỉ”. Dạy lại bằng `scripts/command/train_ask.py`.

Phần trả lời được thử trên 120 câu hỏi mới do một công cụ độc lập viết, chấm lần đầu khi mã đã chốt. Có 62 câu được trả lời theo cách mới, 48 câu đúng theo người đọc lại. 14 câu trả lời sai hoặc thiếu ý và 12 câu bị bỏ sót được dùng để sửa các mẫu chung, nên bộ này không còn dùng để đo được nữa. 39 câu do phần tra cứu cũ đảm nhận và chưa được chấm.

## Cách đo độ đúng

Dùng lại năm lịch tổng hợp `t06`–`t10` của `teach14`, đặt thời điểm tại 14h20 ngày 10/03/2027. Trong 750 câu, 620 câu thuộc phạm vi so sánh cũ sau khi loại các yêu cầu chỉ xem lịch, tìm giờ trống hoặc tìm buổi học theo bộ lọc. Mỗi câu tính một lần, phải đúng cả yêu cầu. Đây là dữ liệu đã dùng để đánh giá trước đây. Chưa đo trên câu do sinh viên gửi. Không dùng đáp án để chọn ngưỡng, dạy lại hoặc sửa dự đoán.

| Bước đo | Đúng cách đầu | Có cách đúng trong tối đa ba cách |
| --- | ---: | ---: |
| Xếp hạng trước khi lọc, so khớp chặt | 441/620 (71,1%) | 486/620 (78,4%) |
| Thẻ do bộ đọc tạo, so khớp chặt | 396/620 (63,9%) | 407/620 (65,6%) |
| Thẻ do bộ đọc tạo, bỏ qua hoa thường và dấu ở tên việc mới | 435/620 (70,2%) | 449/620 (72,4%) |
| Mô phỏng xác nhận trên bản sao lịch, so khớp chặt | 390/620 (62,9%) | 404/620 (65,2%) |
| Mô phỏng xác nhận, bỏ qua hoa thường và dấu ở tên việc mới | **397/620 (64,0%)** | **412/620 (66,5%)** |

Khi mô phỏng xác nhận, 159/620 câu (25,6%) cần làm rõ hoặc chọn cách hiểu. Trong đó, 73 câu có nhiều phương án. Có 32 câu bị chặn ngay khi xử lý. Với cách chấm bỏ qua hoa thường và dấu ở tên việc mới, 123/460 đề xuất đầu làm thay đổi lịch (26,7%) cho kết quả sai hoặc thiếu bước. Tỷ lệ này giả định đồng ý với mọi thẻ trong phương án đầu. Người dùng thật có thể từ chối hoặc sửa thẻ.

**Bước xếp hạng** lấy tối đa ba kết quả khác nhau. **Bước tạo thẻ** dùng `command::understand` sau khi lọc theo điểm và khả năng biểu diễn lệnh. Hai phép đo ở mã `32d3e26` dùng chung mã đọc Rust trong một trình thử tối ưu hoá. 156/620 câu cần làm rõ hoặc chọn cách hiểu, trong đó 72 câu có nhiều cách. Trong 466 đề xuất đầu có thay đổi, 100 đề xuất sai theo cách chấm bỏ qua dấu ở tên việc mới. Các đề xuất này chưa ghi vào lịch.

**Mô phỏng xác nhận** dùng `Talk`, `Book::preview` và `Book::apply_checked` ở mã `e902160`. Mỗi lựa chọn được thử riêng trên bản sao lịch, lần lượt đồng ý với các thẻ rồi so thay đổi cuối. Không ghi xuống đĩa. Phép đo này đi qua quy tắc của ứng dụng nhưng không mô phỏng việc người dùng chỉnh lại thẻ hoặc trả lời câu hỏi tiếp theo.

Lịch mẫu thiếu một số trường của ứng dụng. Mỗi buổi được dựng thành một lớp một ngày riêng, nên không suy ra chuỗi lặp. Hạn thiếu giờ được gán 23h59. Bài của môn học đã xong được coi là đã nộp trên hệ thống trường, nên không thể bỏ trạng thái này bằng cách gỡ dấu hoàn thành cục bộ. Những giả định này có thể làm lệch kết quả. Vì vậy chỉ có thể so sánh gần đúng giữa phép đo thẻ và mô phỏng xác nhận.

### Câu ngắn hằng ngày

Bước đối chiếu với câu và màn hình được thêm sau các phép đo trên. Hai bộ câu mới do một công cụ độc lập viết, mỗi bộ được chấm lần đầu khi mã đã chốt. Bản cũ là `3f976b9`.

| Loại câu | Bộ một, cũ | Bộ một, mới | Bộ hai, cũ | Bộ hai, mới |
| --- | ---: | ---: | ---: | ---: |
| Lệnh | 29/80 | 48/80 | 58/110 | 81/110 |
| Trong đó, về mục đang mở | 16/46 | 35/46 | 25/46 | 37/46 |
| Tự sửa lời trong câu | 12/40 | 22/40 | 19/45 | 25/45 |
| Câu hỏi, không tạo thẻ | 35/40 | 39/40 | 37/45 | 41/45 |

Sau bộ một, mã được sửa thêm về lời nhờ lịch sự và cách tự sửa rồi mới chấm bộ hai. Sau bộ hai còn một lượt sửa nhỏ, chưa có bộ câu mới để đo. Hai bộ này cố ý chọn các kiểu câu khó cho bộ đọc nên không đại diện cho mọi câu của sinh viên. Trên 620 câu dài, mã cuối đúng 433 câu ở bước tạo thẻ (trước là 435) và 395 câu khi mô phỏng xác nhận (trước là 397).

### Đối chiếu khi phát triển

- Trên 200 câu phát triển, kết quả đứng đầu của Rust và bản tham chiếu Python trùng 200 lần. Danh sách ba cách theo thứ tự trùng 192 lần. Trên sáu câu đối chiếu chi tiết, điểm 192 phương án của hai mô hình khớp trong sai số 0,001.
- Trong 139 đầu ra lưu từ bộ đọc nhỏ, 115 đầu ra trùng, 24 đầu ra khác được lưu riêng trong [reader-differences.json](../apps/desktop/src/command/fixtures/reader-differences.json). Bộ kiểm thử giữ cả 139 câu gốc và kiểm tra từng sai khác. Các đầu ra cũ là mốc so sánh hành vi, không đủ để kết luận 24 thay đổi đều đúng hoặc đều sai.

### Cách chạy lại

Dữ liệu tổng hợp nằm ngoài kho mã. Mỗi thư mục lịch cần có `calendar.jsonl` và `test.jsonl`. Từ gốc kho trên Linux, dùng Python 3.10 trở lên và đặt `DATASET` trỏ đến thư mục chứa `t01`–`t10`. Chọn thư mục kết quả mới cho mỗi lần chạy. Chỉ lịch, câu và thời điểm được chuyển cho Rust. Python đọc đáp án để tính điểm. Không dùng seed ngẫu nhiên.

```sh
python3 scripts/command/runtime.py --host --out apps/android/core/target/ort
export LUMUS_TEST_ORT_DIR="$PWD/apps/android/core/target/ort"
binary=$(cargo test --locked --manifest-path apps/android/core/Cargo.toml --lib --no-run --message-format=json |
  python3 -c 'import json,sys; print(next(r["executable"] for r in map(json.loads,sys.stdin) if r.get("executable") and r["target"]["name"] == "lumus_core"))')
out=$(mktemp -d)
python3 scripts/command/compare_e5.py --binary "$binary" --dataset "$DATASET" --split eval --out "$out/reader"
python3 scripts/command/compare_e5.py --binary "$binary" --dataset "$DATASET" --split eval --book --out "$out/book"
```

Dùng `--split dev` cho `t01`–`t05`. Hai tệp `config.json` và `metrics.json` ghi lại cấu hình, mã băm đầu vào và số liệu. Không so thời gian của bản kiểm thử debug với bản tối ưu hoá.

## Dung lượng và tốc độ

Các số đo dùng MB thập phân cho tệp và MiB cho RAM. Đo trên máy Linux x86_64, Intel Core i7-13620H, trong lúc máy còn chạy tác vụ biên dịch.

- Bộ đọc Rust tối ưu hoá mất 329 ms cho câu đầu. Sau 5 câu làm nóng, trung vị là 57 ms và phân vị 95 là 353 ms trên 200 câu phát triển. Chỉ tính thời gian gọi bộ đọc, chưa gồm dựng giao diện.
- Bản Linux 0.16.1 đang dùng làm mốc có tệp thực thi 40.589.360 byte. Bản sao chạy ở chế độ mẫu dùng khoảng 29 MiB RSS khi mở cửa sổ. Ctrl+K ở bản này mở tìm kiếm, nên không có số đo tương đương cho lệnh đầu.
- Với bản Linux mới, RSS ở cửa sổ mẫu là 46 MiB. Khi mở Hỏi Lumus, RSS là 54 MiB và chưa nạp ONNX Runtime. Sau lệnh đầu tiên, RSS là 215 MiB. Mỗi số là một lần đo với Xvfb. Thay đổi từ 0.16.1 còn bao gồm các tính năng khác trên nhánh phát triển.
- Máy ảo Android 36 x86_64 ở chế độ máy bay mất 476 ms để tạo thẻ đầu tiên qua UniFFI. PSS tăng từ 120 lên 279 MiB. Đây là một lượt chạy bản debug, chưa đo trên điện thoại. PSS phân bổ bộ nhớ dùng chung giữa các tiến trình, nên không so trực tiếp với RSS.

| Gói thử nghiệm | Dung lượng tải | Sau cài đặt |
| --- | ---: | ---: |
| Linux x86_64, tar.gz | 76.922.477 byte | 133.499.551 byte |
| Android ARM64, APK chưa ký | 117.960.630 byte | Chưa đo |
| Android x86_64, APK chưa ký | 129.498.878 byte | Chưa đo |

Dung lượng cài Linux gồm chương trình, công cụ Portal, thư viện, thông báo giấy phép, biểu tượng, mục menu và tác vụ nhắc nền. Thư mục giải nén là 133.520.267 byte. Riêng tệp thực thi chính là 96.928.800 byte và thư viện là 34.824.680 byte. Bản dựng cục bộ cần glibc 2.44. Quy trình phát hành Linux trên Ubuntu 22.04 kiểm tra giới hạn glibc 2.35 riêng.

### Kết quả trên các loại bộ xử lý

Trọng số được lưu ở dạng uint8 bằng `scripts/command/unsigned.py`. Bản int8 đầu tiên bị tràn số trên bộ xử lý x86 không có VNNI, khiến Lumus đọc sai một số câu, ví dụ “chuyển nền sáng” thành nền tối. Sau khi đổi, kết quả trên Haswell giả lập trùng từng bit với máy có VNNI. Mỗi lượt chạy mô hình với câu 40 mảnh từ tăng từ khoảng 5,5 lên 9 ms.

ARM64 không bị tràn số nhưng làm tròn số thực hơi khác. Trên máy macOS của GitHub, 1 trong 139 câu của bộ đối chiếu cho kết quả khác x86. Độ chính xác trên bộ câu khó chưa được đo riêng cho ARM64.

## Phạm vi kiểm chứng

- Linux đã chạy với mạng bị cô lập, cài thử hai lần trong thư mục tạm với dịch vụ hệ thống giả lập. Tệp trùng tên của ứng dụng khác được giữ nguyên. Mở bản di động qua liên kết tượng trưng vẫn nạp đúng thư viện. Tác vụ nhắc hạn chạy với hồ sơ trống không nạp ONNX Runtime. Đã thử xác nhận, hoàn tác và khôi phục sau khi thiếu thư viện trên bản thử trước khi rà soát.
- Hai APK có đủ dữ liệu mới và thư viện đúng kiến trúc. Bài kiểm thử máy ảo qua UniFFI đã tạo thẻ, huỷ và kiểm tra không còn đề xuất. Chưa kiểm thử giao diện trên điện thoại ARM64 thật.
- Đã kiểm tra bố cục Flatpak bằng gói tối giản, cùng tệp thư viện Windows và macOS. Chưa dựng và chạy trọn bộ trên Windows, macOS hoặc với SDK Flatpak. Chưa thử đồng bộ trực tiếp với tài khoản thật.
