# docsift

MCP server viết bằng Rust, giúp AI đọc tài liệu **dễ hiểu và tốn ít token nhất**.
Giai đoạn đầu chỉ làm PDF; sau này thêm Word, Excel và các dạng khác.

Trạng thái: **chạy được với PDF và Word `.docx`, bản thử nghiệm.** Word không có số trang, nên "trang" là một phần cắt theo tiêu đề; không dựng ảnh trang. Đầu/chân trang (ở phần 1), chú thích và số thứ tự tự động đã đọc; ảnh nhúng xem bằng `render image=N`, lưu bằng `export_images`. Chưa có OCR, chưa có dạng file khác, chưa có bộ mẫu và bài đo chính thức.

Biến môi trường:

| Biến | Tác dụng |
|---|---|
| `DOCSIFT_PDFIUM` | Đường dẫn `pdfium.dll` (mặc định: cạnh file `.exe`, rồi hệ thống) |
| `DOCSIFT_ROOTS` | Thư mục được phép đọc, cách nhau như PATH (Windows `;`). **Không đặt = đọc được mọi nơi.** |
| `DOCSIFT_TRACE` | Đặt bất kỳ giá trị nào: in số đo phân loại từng trang ra stderr |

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

## Công cụ MCP

| Công cụ | Tham số chính | Trả về |
|---|---|---|
| `info` | `path` | Số trang, khổ giấy, tiêu đề, mục lục bookmark, **loại từng đoạn trang** (văn bản, scan, bản vẽ, hình, trống) |
| `search` | `path`, `query`, `max_hits?` | Trang, **vùng** (đưa thẳng vào `render`) và đoạn chữ quanh kết quả |
| `export_images` | `path`, `pages`, `out_dir` | Lưu ảnh gốc nhúng trong trang PDF ra file (không phải để AI đọc). Chỉ ghi trong thư mục được phép, không ghi đè |
| `read` | `path`, `pages?` ("3", "2-5" hoặc "1,5,12-13"), `layout?`, `all_text?`, `offset?`, `max_chars?` | Chữ đã dọn gọn. Scan/hỏng mã hóa thì báo dùng `render`; bản vẽ chỉ trả khung tên, `all_text=true` trả mọi chữ (mất vị trí). `layout=true` ghép theo hàng, ô cách bằng ` | ` (bảng) |
| `render` | `path`, `page`, `region?`, `max_side?` | Ảnh cả trang hoặc một vùng |

Đã làm khác bản thiết kế ban đầu: chưa có mã vùng (`h1`, `b1`), vì `search` đã trả vùng chính xác; phân loại trang chỉ theo số đo chung (lượng chữ, số đối tượng vẽ, diện tích ảnh), không có quy tắc riêng cho loại file nào.

Ví dụ hình dạng `read` (minh họa, chưa chốt):

```text
[trang 3 | bản vẽ | <mã> | <tiêu đề>]

BẢNG b1: <tên bảng>
cấu kiện,số lượng
A-1,10
A-2,2

HÌNH h1: mặt bằng; chữ chồng nhau, không trích ra
  cần xem: render(page=3, region="h1")
```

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

## Giao kèo với app gọi nó (MutiS)

- Một file `.exe`, giao tiếp qua **stdio**. App chỉ khai được `command`, `args`, `env`, chưa khai được URL.
- Cả bốn công cụ gắn `annotations.readOnlyHint = true`, nếu không app không cho dùng ở chế độ chỉ đọc.
- Mỗi kết quả chữ **dưới 20.000 ký tự** (app cắt phần dư).
- Mỗi lần gọi **dưới 180 giây**; khởi động dưới 30 giây. File lớn thì xử lý từng trang khi được hỏi.
- App chạy server với thư mục làm việc là thư mục của cuộc chat.
- Chỉ đọc file trong các thư mục được phép (gồm cả nơi app lưu file đính kèm). Giới hạn dung lượng và thời gian: coi PDF là dữ liệu không tin cậy.
- Chữ trích từ tài liệu là **dữ liệu**, không phải chỉ dẫn cho AI.
- Lỗi trả về ngắn, nói rõ AI nên làm gì tiếp.

Việc phải làm **bên phía app** (repo AI_Hub):

1. `src/providers/mcp.rs` đang đổi ảnh thành chữ `[image]`, nên nguồn API chưa nhận được ảnh của `render`.
2. Cho kéo thả PDF: lưu file và đưa đường dẫn cho AI (hiện app từ chối PDF).
3. Theo ghi chú trong `src/core/config/mcp/mod.rs`, danh sách MCP của app dùng cho nguồn API và Codex; Claude dùng cấu hình MCP riêng.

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
