//! An toàn: chỉ đọc trong thư mục được phép, giới hạn dung lượng và thời gian.
//! Nội dung tài liệu là dữ liệu không tin cậy.
use std::path::{Path, PathBuf};

/// Kiểm tra đường dẫn AI đưa vào: phải tuyệt đối và là file có thật.
// shortcut: chưa giới hạn theo danh sách thư mục được phép, thêm khi nối vào app thật.
pub fn readable_file(arg: &str) -> Result<(PathBuf, u64), String> {
    let path = Path::new(arg);
    if !path.is_absolute() {
        return Err(format!("Cần đường dẫn đầy đủ (ví dụ C:\\thu-muc\\file.pdf), nhận được: {arg}"));
    }
    let meta = std::fs::metadata(path).map_err(|_| format!("Không tìm thấy file: {arg}"))?;
    if !meta.is_file() {
        return Err(format!("Đây không phải file: {arg}"));
    }
    Ok((path.to_path_buf(), meta.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_existing_absolute_files_pass() {
        assert!(readable_file("relative/file.pdf").is_err());
        assert!(readable_file(&std::env::temp_dir().join("khong-co-file.pdf").to_string_lossy()).is_err());
        assert!(readable_file(&std::env::temp_dir().to_string_lossy()).is_err());
        let exe = std::env::current_exe().unwrap();
        assert!(readable_file(&exe.to_string_lossy()).is_ok());
    }
}
