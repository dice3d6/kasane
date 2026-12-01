//! Swift の層（platform/swift）の関数の宣言と、Rust の型への包み（GDR-DEV-003）。
//! macOS は build.rs がつなぎ、iOS はアプリがつなぐ。Apple 以外では「使えない」を返す。

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod sys {
    use std::ffi::c_void;
    unsafe extern "C" {
        pub fn kp_image_load(bytes: *const u8, len: usize, w: *mut usize, h: *mut usize) -> *mut u8;
        pub fn kp_free(p: *mut c_void);
        pub fn kp_video_open(path: *const std::ffi::c_char, w: usize, h: usize, fps: i32, bitrate: usize, mode: i32) -> *mut c_void;
        pub fn kp_video_push(e: *mut c_void, rgb: *const u8) -> i32;
        pub fn kp_video_close(e: *mut c_void, cancel: i32, err: *mut *mut std::ffi::c_char) -> i32;
        pub fn kp_video_error(e: *mut c_void) -> *mut std::ffi::c_char;
        pub fn kp_text_render(spec: *const std::ffi::c_char, w: usize, h: usize, out: *mut u8, err: *mut *mut std::ffi::c_char) -> i32;
    }

    /// malloc の C の文字列を String にして放す
    pub unsafe fn take(p: *mut std::ffi::c_char) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let s = unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned();
        unsafe { kp_free(p.cast()) };
        Some(s)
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

/// 描く指示の列（GDR-IO-014）を w×h の RGBA（α を掛けない・上の行から）にする
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn text_render(spec: &str, w: usize, h: usize) -> Result<Vec<[u8; 4]>, String> {
    let c = std::ffi::CString::new(spec).map_err(|_| "文字の指示に NUL があります".to_string())?;
    let mut out = vec![[0u8; 4]; w * h];
    let mut err = std::ptr::null_mut();
    // SAFETY: out は w*h*4 バイト。誤りの文は malloc で返り、ここで放す
    let ok = unsafe { sys::kp_text_render(c.as_ptr(), w, h, out.as_mut_ptr().cast(), &mut err) } == 1;
    let e = unsafe { sys::take(err) };
    if ok { Ok(out) } else { Err(e.unwrap_or_else(|| "文字の絵を作れません".into())) }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub fn text_render(_spec: &str, _w: usize, _h: usize) -> Result<Vec<[u8; 4]>, String> {
    Err("文字の絵はこの OS では作れません（macOS か iOS が要ります）".into())
}

/// MP4 の書き手（GDR-IO-013）。finish せずに放すと書くのをやめる
pub struct Mp4 {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    h: *mut std::ffi::c_void,
    len: usize,
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
impl Mp4 {
    /// path に w×h・fps コマ毎秒・bitrate ビット毎秒の H.264 の MP4 で書き始める。
    /// alpha なら ProRes 4444 の QuickTime（コマは RGBA・straight。GDR-IO-016）
    pub fn open(path: &str, w: usize, h: usize, fps: i32, bitrate: usize, alpha: bool) -> Result<Mp4, String> {
        let c = std::ffi::CString::new(path).map_err(|_| format!("{path}: 名前に NUL があります"))?;
        let mode = i32::from(alpha);
        // SAFETY: c は呼び出しの間だけ生きていればよい。戻りは必ず放す（Drop）
        let m = Mp4 { h: unsafe { sys::kp_video_open(c.as_ptr(), w, h, fps, bitrate, mode) }, len: w * h * if alpha { 4 } else { 3 } };
        match unsafe { sys::take(sys::kp_video_error(m.h)) } {
            Some(e) => Err(e),
            None => Ok(m),
        }
    }

    /// コマを 1 つ足す（上の行から RGB。透明なら RGBA）
    pub fn push(&mut self, rgb: &[u8]) -> Result<(), String> {
        assert_eq!(rgb.len(), self.len);
        // SAFETY: rgb は w×h×3（透明なら ×4）バイト
        if unsafe { sys::kp_video_push(self.h, rgb.as_ptr()) } == 1 {
            Ok(())
        } else {
            Err(unsafe { sys::take(sys::kp_video_error(self.h)) }.unwrap_or_else(|| "コマを足せません".into()))
        }
    }

    /// 書き終える
    pub fn finish(mut self) -> Result<(), String> {
        let h = std::mem::replace(&mut self.h, std::ptr::null_mut());
        let mut err = std::ptr::null_mut();
        // SAFETY: h は open で得たもので、ここで放す（Drop では放さない）
        let ok = unsafe { sys::kp_video_close(h, 0, &mut err) } == 1;
        let e = unsafe { sys::take(err) };
        if ok { Ok(()) } else { Err(e.unwrap_or_else(|| "動画を書き終えられません".into())) }
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
impl Drop for Mp4 {
    fn drop(&mut self) {
        if !self.h.is_null() {
            let mut err = std::ptr::null_mut();
            // SAFETY: まだ放していない書き手。誤りの文は捨てる
            unsafe {
                sys::kp_video_close(self.h, 1, &mut err);
                sys::take(err);
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
impl Mp4 {
    pub fn open(_path: &str, _w: usize, _h: usize, _fps: i32, _bitrate: usize, _alpha: bool) -> Result<Mp4, String> {
        Err("動画はこの OS では書けません（macOS か iOS が要ります）".into())
    }
    pub fn push(&mut self, _rgb: &[u8]) -> Result<(), String> {
        unreachable!()
    }
    pub fn finish(self) -> Result<(), String> {
        let _ = self.len;
        unreachable!()
    }
}
