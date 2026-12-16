//! An toàn: chỉ đọc trong thư mục được phép, giới hạn dung lượng và thời gian.
//! Nội dung tài liệu là dữ liệu không tin cậy.
use std::path::{Path, PathBuf};

/// Biến môi trường liệt kê thư mục được đọc và ghi, cách nhau như PATH (Windows `;`). Không đặt = đọc được mọi nơi.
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

/// Thư mục để ghi vào: tuyệt đối, không có `..`, nằm trong thư mục được phép; chưa có thì tạo.
pub fn writable_dir(arg: &str) -> Result<PathBuf, String> {
    let roots = std::env::var_os(ROOTS_ENV).map(|v| std::env::split_paths(&v).collect::<Vec<_>>());
    make_dir(arg, roots.as_deref())
}

fn make_dir(arg: &str, roots: Option<&[PathBuf]>) -> Result<PathBuf, String> {
    let path = Path::new(arg);
    if !path.is_absolute() || path.components().any(|c| c == std::path::Component::ParentDir) {
        return Err(format!("Absolute folder path without \"..\" required, got: {arg}"));
    }
    if let Some(roots) = roots {
        // Xét phần đã có sẵn (đã gỡ liên kết tắt) trước khi tạo, để không tạo gì bên ngoài.
        let existing = path.ancestors().find_map(|a| a.canonicalize().ok());
        if !existing.is_some_and(|real| roots.iter().filter_map(|r| r.canonicalize().ok()).any(|r| real.starts_with(r))) {
            return Err(format!("Folder is outside the allowed folders: {arg}"));
        }
    }
    std::fs::create_dir_all(path).map_err(|e| format!("Cannot create folder {arg}: {e}"))?;
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_only_made_inside_the_allowed_ones() {
        let base = std::env::temp_dir().join(format!("docsift-test-{}", std::process::id()));
        let inside = base.join("cho-phep");
        std::fs::create_dir_all(&inside).unwrap();
        let roots = [inside.clone()];
        assert!(make_dir(&inside.join("moi").to_string_lossy(), Some(&roots)).unwrap().is_dir());
        assert!(make_dir(&base.join("ngoai").to_string_lossy(), Some(&roots)).is_err());
        assert!(make_dir(&inside.join("..").join("ne").to_string_lossy(), Some(&roots)).is_err());
        assert!(make_dir("tuong/doi", None).is_err());
        assert!(!base.join("ngoai").exists() && !base.join("ne").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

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
