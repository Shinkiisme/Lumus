# Đọc thông báo chung của trường

Mã nằm ở `apps/desktop/src/school_changes.rs`, dùng chung cho desktop và Android.

## Đọc được gì

| Thông báo | Thẻ đề xuất |
| --- | --- |
| Nghỉ học, nghỉ lễ, nghỉ Tết có ngày | Các buổi của bạn trong những ngày đó |
| Đổi phòng có tên hoặc mã môn | Buổi đó, hoặc mọi buổi từ ngày ghi trong tin |
| Dời thứ, dời giờ, học bù | Buổi cũ và giờ mới |
| Học trực tuyến | Các buổi trong khoảng ngày đó |
| Đổi ngày, giờ, phòng thi của một môn | Ca thi mới của môn đó |
| Dời cả kỳ thi, hoặc chi tiết chỉ có trong tệp | Nhắc mở thông báo, trong 14 ngày |

Lumus chỉ xét tin dành cho khoa, chương trình, khoá và năm học của bạn. Không có buổi nào trùng thì không có thẻ. Lịch chỉ đổi khi bạn chọn **Thêm vào lịch**. **Hoàn tác** trả lại mọi buổi của thông báo đó.

## Kết quả đo ngày 01/01/2027

Tin công khai thật từ các trang của trường và khoa, do người đọc độc lập gán nhãn trước. Mỗi tin được chấm cho hai sinh viên giả định (chương trình chuẩn và chất lượng cao).

| | Bộ 1 (120 tin) | Bộ 2 (173 tin) |
| --- | --- | --- |
| Đúng trọn ở lần chấm đầu, chưa sửa theo bộ đó | 216/240 | 329/346 |
| Buổi báo sai ở lần chấm đầu | 174, từ một tin năm 2021 | 312, từ một tin năm 2020 |
| Đúng trọn sau khi sửa | 233/240 | 335/346 |
| Buổi báo sai sau khi sửa | 0 | 0 |

Phần lớn tin không có gì để báo, nên tỉ lệ chung dễ cao. Ở lần chấm đầu của bộ 2, trong 25 cặp có nội dung cần báo, Lumus đọc đúng trọn 10. Cả hai bộ đã được xem khi sửa lỗi, nên lần đo sau cần tin mới. Trên 1.443 tin khác, Lumus tạo thẻ cho hai tin. Cả hai đều có nhắc đến thay đổi lịch.

## Chưa đọc được

- Tệp PDF, ảnh và bảng tính đính kèm.
- Tin chỉ ghi “Thời khóa biểu (cập nhật)”. Hãy đồng bộ lại Portal.
- Tin nghỉ không có ngày cụ thể, như “nghỉ sau khi thi xong”.
- Môn bị hủy vì ít sinh viên.
