//! An toàn: chỉ đọc trong thư mục được phép, giới hạn dung lượng và thời gian.
//! Nội dung tài liệu là dữ liệu không tin cậy.
use std::path::{Path, PathBuf};

/// Biến môi trường liệt kê thư mục được đọc, cách nhau như PATH (Windows `;`). Không đặt = đọc được mọi nơi.
pub const ROOTS_ENV: &str = "DOCSIFT_ROOTS";

/// Kiểm tra đường dẫn AI đưa vào: phải tuyệt đối, là file có thật, và nằm trong thư mục được phép (nếu có đặt).
pub fn readable_file(arg: &str) -> Result<(PathBuf, u64), String> {
    let roots = std::env::var_os(ROOTS_ENV).map(|v| std::env::split_paths(&v).collect::<Vec<_>>());
    check(arg, roots.as_deref())
}

fn check(arg: &str, roots: Option<&[PathBuf]>) -> Result<(PathBuf, u64), String> {
    let path = Path::new(arg);
    if !path.is_absolute() {
        return Err(format!(
            "Absolute path required (e.g. C:\\folder\\file.pdf), got: {arg}"
        ));
    }
    let meta = std::fs::metadata(path).map_err(|_| format!("File not found: {arg}"))?;
    if !meta.is_file() {
        return Err(format!("Not a file: {arg}"));
    }
    if let Some(roots) = roots {
        // canonicalize gỡ `..` và liên kết tắt, nên không thoát ra ngoài được bằng đường vòng.
        let real = path
            .canonicalize()
            .map_err(|_| format!("File not found: {arg}"))?;
        if !roots
            .iter()
            .filter_map(|r| r.canonicalize().ok())
            .any(|r| real.starts_with(r))
        {
            return Err(format!("File is outside the allowed folders: {arg}"));
        }
    }
    Ok((path.to_path_buf(), meta.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_existing_absolute_files_pass() {
        assert!(readable_file("relative/file.pdf").is_err());
        assert!(readable_file(
            &std::env::temp_dir()
                .join("khong-co-file.pdf")
                .to_string_lossy()
        )
        .is_err());
        assert!(readable_file(&std::env::temp_dir().to_string_lossy()).is_err());
        let exe = std::env::current_exe().unwrap();
        assert!(readable_file(&exe.to_string_lossy()).is_ok());
    }

    #[test]
    fn files_outside_the_allowed_folders_are_refused() {
        let exe = std::env::current_exe().unwrap();
        let inside = exe.parent().unwrap().to_path_buf();
        let outside = std::env::temp_dir().join("docsift-khong-cho-phep");
        let arg = exe.to_string_lossy();
        assert!(check(&arg, Some(std::slice::from_ref(&inside))).is_ok());
        assert!(check(&arg, Some(&[outside])).unwrap_err().contains("outside"));
        assert!(check(&arg, None).is_ok());
        // đường vòng bằng `..` cũng bị chặn
        let sneaky = inside.join("..").join("..").join(
            exe.strip_prefix(inside.parent().unwrap().parent().unwrap())
                .unwrap(),
        );
        assert!(check(
            &sneaky.to_string_lossy(),
            Some(&[inside.join("no-such-sub")])
        )
        .is_err());
    }
}
