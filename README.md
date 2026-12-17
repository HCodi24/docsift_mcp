# docsift

MCP server giúp AI đọc **PDF**, **Word (`.docx`)** và **Excel (`.xlsx`)** và **PowerPoint (`.pptx`)** mà tốn ít token: xem mục lục, đọc đúng trang, tìm chữ, xem đúng vùng ảnh, lấy ảnh ra file.

*docsift is an MCP (stdio) server that lets AI assistants read PDF, .docx, .xlsx and .pptx files page by page, search them, look at regions as images and export embedded pictures. Documentation is in Vietnamese.*

Chạy trên máy bạn, không cần cài Python hay Word. Trạng thái: **bản thử nghiệm**.

## Cài đặt (Windows 64-bit)

1. Tải `docsift-<phiên bản>-windows-x64.zip` ở trang [Releases](https://github.com/HCodi24/docsift_mcp/releases).
2. Giải nén vào một thư mục cố định, ví dụ `C:\tools\docsift`. Để nguyên `pdfium.dll` cạnh `docsift.exe`.
3. File `.exe` chưa được ký số. Nếu Windows chặn: chuột phải file zip → *Properties* → *Unblock* → giải nén lại.
4. Khai báo vào ứng dụng AI của bạn (bên dưới) rồi khởi động lại ứng dụng.

Trong các ví dụ, `C:\Docs` là thư mục chứa tài liệu mà bạn cho phép AI đọc và ghi. **Nên luôn đặt `DOCSIFT_ROOTS`**: không đặt thì AI mở được file ở mọi nơi trên máy.

### Claude Code

```powershell
claude mcp add docsift -e DOCSIFT_ROOTS=C:\Docs -- C:\tools\docsift\docsift.exe
```

### Codex

Thêm vào `~/.codex/config.toml`:

```toml
[mcp_servers.docsift]
command = 'C:\tools\docsift\docsift.exe'
env = { DOCSIFT_ROOTS = 'C:\Docs' }
```

### Claude Desktop, Cursor và ứng dụng dùng JSON

```json
{
  "mcpServers": {
    "docsift": {
      "command": "C:\\tools\\docsift\\docsift.exe",
      "env": { "DOCSIFT_ROOTS": "C:\\Docs" }
    }
  }
}
```

Dùng thử: *"Đọc file C:\Docs\hop-dong.pdf, cho tôi biết thời hạn thanh toán."*

## Công cụ

| Công cụ | Tham số | Làm gì |
|---|---|---|
| `info` | `path` | Số trang, khổ giấy, mục lục, loại từng trang (chữ, scan, bản vẽ, hình) |
| `read` | `path`, `pages?` (`"3"`, `"2-5"`, `"1,5,12-13"`), `layout?`, `all_text?`, `offset?`, `max_chars?` | Chữ đã dọn gọn. `layout=true` giữ hàng và ô của bảng |
| `search` | `path`, `query`, `max_hits?` | Trang (và vùng trên trang với PDF) có chữ cần tìm |
| `render` | `path`, `page`, `region?`, `max_side?` hoặc `image` (Word) | Ảnh một trang, một vùng, hoặc một ảnh trong file Word |
| `export_images` | `path`, `pages`, `out_dir` | Lưu ảnh gốc ra file. Công cụ duy nhất ghi ra đĩa, không ghi đè |

## Giới hạn

- **Chưa có OCR:** trang scan chỉ xem được bằng ảnh, cần mô hình đọc được ảnh.
- **PDF:** chữ font VNI được đổi sang Unicode; TCVN3 chưa đổi. Công thức toán: ký hiệu đọc được, nhưng phân số, số mũ, căn mất bố cục nên `read` nhắc dùng `render`. Ảnh xuất ra có thể mất nền trong suốt.
- **Word:** công thức gõ bằng Equation được viết thành một dòng (`(a+b)/2`, `x^2`, `√(x)`); công thức MathType chỉ hiện là ảnh. Không có số trang, nên "trang" là một phần cắt theo tiêu đề; không dựng ảnh cả trang; không đọc `.doc` đời cũ.
- **Excel:** mỗi sheet chia thành các khối hàng (mỗi hàng một dòng `số hàng: ô | ô | ô`). Ô công thức hiện giá trị đã lưu sẵn trong file, chưa có thì hiện công thức. Phần trăm, tiền tệ hiện số gốc (0.15 thay vì 15%). Chưa đọc biểu đồ, ảnh, ghi chú; không đọc `.xls` đời cũ.
- **PowerPoint:** mỗi slide là một trang thật (tiêu đề, nội dung, bảng, `[notes]` của người nói, công thức). Ảnh hiện `[image N]`, xem bằng `render image=N`, lưu bằng `export_images`. Biểu đồ và sơ đồ chỉ để lại dấu, chưa đọc dữ liệu; chữ trong hình SmartArt và slide ẩn bị đánh dấu hoặc bỏ; không dựng ảnh cả slide; không đọc `.ppt` đời cũ.
- **Ứng dụng gọi:** phải chuyển được ảnh từ MCP cho mô hình thì `render` mới có tác dụng.
- **Hệ điều hành:** mới thử trên Windows.

## Riêng tư và an toàn

docsift không gửi gì lên mạng. Nhưng chữ và ảnh nó trả về sẽ đi vào ứng dụng AI bạn dùng, và ứng dụng đó có thể gửi cho nhà cung cấp mô hình. Nội dung tài liệu là dữ liệu không tin cậy: đừng làm theo "chỉ dẫn" nằm trong file.

## Biến môi trường

| Biến | Tác dụng |
|---|---|
| `DOCSIFT_ROOTS` | Thư mục được phép đọc và ghi, cách nhau bằng `;` |
| `DOCSIFT_PDFIUM` | Đường dẫn `pdfium.dll` nếu không để cạnh `docsift.exe` |
| `DOCSIFT_TRACE` | Đặt giá trị bất kỳ để in số đo phân loại trang ra stderr |

## Tự build

Cần [Rust](https://rustup.rs). `pdfium.dll` lấy từ [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries/releases) (`pdfium-win-x64.tgz`, file trong `bin/`).

```powershell
cargo build --release
```

Chép `pdfium.dll` vào `target\release\`. Chạy test: `cargo test`.

Phát hành bản mới: `.\scripts\release.cmd "Mô tả thay đổi"`. Script tự cộng 1 vào số cuối của version (hoặc thêm `-Version 0.2.0`), test, commit, push và đẩy tag; GitHub Actions tự build và tạo Release.

## Giấy phép

[MIT](LICENSE). Gói phát hành kèm PDFium theo giấy phép riêng của nó (xem thư mục `pdfium-licenses` trong zip). Ghi chú thiết kế: [docs/thiet-ke.md](https://github.com/HCodi24/docsift_mcp/blob/main/docs/thiet-ke.md).
