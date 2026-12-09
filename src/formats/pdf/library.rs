//! Nạp thư viện PDFium một lần cho cả tiến trình.
use pdfium_render::prelude::*;
use std::{env, path::PathBuf, sync::OnceLock};

static PDFIUM: OnceLock<Result<Pdfium, String>> = OnceLock::new();

/// Thứ tự tìm: biến `DOCSIFT_PDFIUM` (đường dẫn tới file thư viện), cạnh file chạy, rồi thư viện hệ thống.
pub fn pdfium() -> Result<&'static Pdfium, String> {
    PDFIUM.get_or_init(load).as_ref().map_err(Clone::clone)
}

fn load() -> Result<Pdfium, String> {
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(path) = env::var_os("DOCSIFT_PDFIUM") {
        places.push(path.into());
    }
    if let Some(dir) = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
    {
        places.push(Pdfium::pdfium_platform_library_name_at_path(&dir));
    }
    for place in &places {
        if place.is_file() {
            return Pdfium::bind_to_library(place)
                .map(Pdfium::new)
                .map_err(|e| format!("Cannot load PDFium from {}: {e}", place.display()));
        }
    }
    Pdfium::bind_to_system_library().map(Pdfium::new).map_err(|_| {
        "PDFium library not found. Put pdfium.dll next to docsift or set DOCSIFT_PDFIUM to its path.".to_owned()
    })
}
