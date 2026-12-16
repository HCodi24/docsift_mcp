# Ghi chú thiết kế

Ý tưởng và lộ trình ban đầu; phần mô tả dự định, không phải lúc nào cũng khớp code. Cách dùng hiện tại xem [README](../README.md).

## Nguyên tắc

Không đổ cả file thành một `.md`. Xử lý theo yêu cầu, lưu kết quả lại, và chỉ đưa cho AI phần nó hỏi.

Ba cam kết:

1. **Không mất âm thầm.** Mọi thứ trên trang hoặc thành chữ, hoặc được ghi là một vùng để xem ảnh.
2. **Không sai âm thầm.** Chữ đáng ngờ thì đánh dấu và chuyển sang ảnh.
3. **Không tốn thừa.** AI chỉ nhận phần nó cần.

Lõi **không được có quy tắc riêng cho một file hay một ngành**. Quy tắc riêng (nếu cần) làm thành mô-đun bật thêm, sau khi lõi chung đã ổn.

## Ba tầng đầu ra

| Tầng | AI nhận gì |
|---|---|
| 1. Mục lục | Mỗi trang một dòng: số trang, loại, mã (nếu có), tiêu đề |
| 2. Nội dung | Chữ và bảng gọn; hình chỉ là một mã vùng kèm mô tả ngắn |
| 3. Ảnh | Ảnh đúng vùng AI yêu cầu |

## Xử lý theo khối, không theo loại file

| Khối trên trang | Đầu ra |
|---|---|
| Chữ (một hay nhiều cột) | Markdown đúng thứ tự đọc, có tiêu đề |
| Bảng | Hàng phân cách gọn, đặt trong ngoặc kép khi ô có dấu phẩy |
| Ảnh, biểu đồ, sơ đồ, bản vẽ | Mã vùng và chú thích |
| Trang scan | OCR; chưa có OCR thì ảnh |
| Biểu mẫu | `tên ô: giá trị` |
| Công thức, chữ ký, con dấu | Ảnh cắt |
| Không nhận ra | Ảnh cắt |

## Tiết kiệm token

- Dòng lặp cùng vị trí trên nhiều trang (đầu trang, chân trang, khung tên) chỉ ghi một lần.
- Mục lục lấy từ bookmark; không có thì suy từ cỡ chữ.
- Không đệm khoảng trắng trong bảng, không đổ số kích thước rời rạc ra chữ.
- Mỗi câu trả lời có trần; phần dư lấy tiếp.
- Lưu kết quả theo mã băm của file.

## Lộ trình

1. (xong) `info` và `render`. Khai vào app, thử ngay với Claude CLI, Codex và một nguồn API xem **ảnh có đến được AI không**.
2. (xong một phần: có `search`, `read`, phát hiện chữ lỗi mã hóa; chữ font VNI đã đổi sang Unicode; chưa đổi TCVN3, chưa phát hiện chữ lặp/viết dọc) `search` và `read` cho chữ thường; phát hiện chữ rác (font thiếu bảng mã, VNI, TCVN3), chữ bị lặp, chữ viết dọc bị đảo.
3. (tạm xong, dạng đơn giản) Bảng: ghép theo hàng bằng `layout`; chưa nhận diện đường kẻ, chưa xuất bảng markdown, chưa xử lý ô gộp.
4. Chia vùng tự động, nhiều cột, bảng không kẻ viền.
5. OCR tiếng Việt.
6. Định dạng khác (Excel, Word, PowerPoint).

## Đo chất lượng

Gom bộ mẫu đa dạng **trước khi làm phần khó**: văn bản thường, báo cáo hai cột, hợp đồng scan, hóa đơn, bảng kéo qua nhiều trang, slide xuất PDF, biểu mẫu, bản vẽ. Mỗi file kèm vài câu hỏi có đáp án.

Mỗi lần sửa, chạy lại cả bộ và ghi hai số: **tỷ lệ trả lời đúng** và **số token**. So với cách đưa cả file `.md` (ví dụ MarkItDown).

File mẫu có thể chứa thông tin riêng: **không commit vào repo** nếu chưa được phép.

## Thư viện đang cân nhắc

| Việc | Thư viện | Ghi chú |
|---|---|---|
| Đọc và dựng ảnh PDF | `pdfium-render` | Cần `pdfium.dll` đi kèm hoặc liên kết tĩnh |
| Excel | `calamine` | Giai đoạn sau |

## Chưa kiểm chứng

- Chưa thử `pdfium-render`: tiếng Việt, chữ viết dọc, tốc độ dựng ảnh.
- Nhận diện bảng có lẽ phải tự viết trong Rust. Đây là rủi ro lớn nhất.
- Chưa thử ảnh trả từ MCP qua Claude CLI hay Codex CLI.
- Chưa khảo sát các PDF MCP server đã có.
- Mẫu đầu ra mới được mô phỏng bằng Python (`pdfplumber`) trên **một** bộ bản vẽ kết cấu, phần lớn loại trang và vùng được gán tay.
