//! Swift の層（platform/swift）の関数の宣言と、Rust の型への包み（GDR-DEV-003）。
//! macOS は build.rs がつなぎ、iOS はアプリがつなぐ。Apple 以外では「使えない」を返す。

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod sys {
    use std::ffi::c_void;
    unsafe extern "C" {
        pub fn kp_image_load(bytes: *const u8, len: usize, w: *mut usize, h: *mut usize) -> *mut u8;
        pub fn kp_free(p: *mut c_void);
    }
}

/// Swift の層があるか（Apple の OS のとき）
pub const AVAILABLE: bool = cfg!(any(target_os = "macos", target_os = "ios"));

/// 絵のバイト列を読み、向きを直した RGBA（α を掛けない・上の行から）にする（GDR-IO-012）。読めなければ None
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn image_load(bytes: &[u8]) -> Option<(usize, usize, Vec<[u8; 4]>)> {
    let (mut w, mut h) = (0usize, 0usize);
    // SAFETY: bytes は len バイト読める。戻りは w*h*4 バイトの malloc の領域で、写した後に放す
    unsafe {
        let p = sys::kp_image_load(bytes.as_ptr(), bytes.len(), &mut w, &mut h);
        if p.is_null() {
            return None;
        }
        let px = std::slice::from_raw_parts(p, w * h * 4).chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
        sys::kp_free(p.cast());
        Some((w, h, px))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub fn image_load(_bytes: &[u8]) -> Option<(usize, usize, Vec<[u8; 4]>)> {
    None
}
