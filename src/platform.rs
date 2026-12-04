//! Swift の層（platform/swift）の関数の宣言と、Rust の型への包み（GDR-DEV-003）。
//! macOS は build.rs がつなぎ、iOS はアプリがつなぐ。Apple 以外では「使えない」を返す。

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod sys {
    use std::ffi::c_void;
    unsafe extern "C" {
        pub fn kp_image_load(bytes: *const u8, len: usize, w: *mut usize, h: *mut usize) -> *mut u8;
        pub fn kp_free(p: *mut c_void);
        pub fn kp_video_open(path: *const std::ffi::c_char, w: usize, h: usize, fps: i32, bitrate: usize, mode: i32, arate: i32, ach: i32, abitrate: usize) -> *mut c_void;
        pub fn kp_video_push_audio(e: *mut c_void, p: *const f32, frames: usize) -> i32;
        pub fn kp_video_end_audio(e: *mut c_void) -> i32;
        pub fn kp_audio_duration(path: *const std::ffi::c_char, err: *mut *mut std::ffi::c_char) -> f64;
        pub fn kp_audio_read(path: *const std::ffi::c_char, start: f64, len: f64, rate: i32, ch: i32, frames: *mut usize, err: *mut *mut std::ffi::c_char) -> *mut f32;
        pub fn kp_video_push(e: *mut c_void, rgb: *const u8) -> i32;
        pub fn kp_video_close(e: *mut c_void, cancel: i32, err: *mut *mut std::ffi::c_char) -> i32;
        pub fn kp_video_error(e: *mut c_void) -> *mut std::ffi::c_char;
        pub fn kp_text_render(spec: *const std::ffi::c_char, w: usize, h: usize, out: *mut u8, err: *mut *mut std::ffi::c_char) -> i32;
        pub fn kp_vread_info(path: *const std::ffi::c_char, w: *mut usize, h: *mut usize, dur: *mut f64, rot: *mut i32, fps: *mut f64, audio: *mut i32, err: *mut *mut std::ffi::c_char) -> i32;
        pub fn kp_vread_open(path: *const std::ffi::c_char, start: f64, w: usize, h: usize, err: *mut *mut std::ffi::c_char) -> *mut c_void;
        pub fn kp_vread_next(r: *mut c_void, out: *mut u8, pts: *mut f64) -> i32;
        pub fn kp_vread_close(r: *mut c_void);
        pub fn kp_glyph_outline(name: *const std::ffi::c_char, chars: *const std::ffi::c_char, out: *mut *mut std::ffi::c_char, err: *mut *mut std::ffi::c_char) -> i32;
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
        let px = std::slice::from_raw_parts(p, w * h * 4).as_chunks::<4>().0.iter().map(|c| [c[0], c[1], c[2], c[3]]).collect();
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

/// フォント（PostScript 名）の字の輪郭の列（GDR-FIT-016。書式は platform/swift/Glyph.swift の頭）
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn glyph_outline(font: &str, chars: &str) -> Result<String, String> {
    let (f, c) = (std::ffi::CString::new(font).map_err(|_| "フォントの名前に NUL があります".to_string())?, std::ffi::CString::new(chars).map_err(|_| "字に NUL があります".to_string())?);
    let (mut out, mut err) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: 戻りの列と誤りの文は malloc で返り、ここで放す
    let ok = unsafe { sys::kp_glyph_outline(f.as_ptr(), c.as_ptr(), &mut out, &mut err) } == 1;
    let (o, e) = unsafe { (sys::take(out), sys::take(err)) };
    if ok { o.ok_or_else(|| "字の輪郭を取れません".into()) } else { Err(e.unwrap_or_else(|| "字の輪郭を取れません".into())) }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub fn glyph_outline(_font: &str, _chars: &str) -> Result<String, String> {
    Err("数字の図形はこの OS では使えません（フォントの字形を取るのに macOS か iOS が要ります）".into())
}

/// 音のファイルの長さ（秒。GDR-IO-017）
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn audio_duration(path: &str) -> Result<f64, String> {
    let c = std::ffi::CString::new(path).map_err(|_| format!("{path}: 名前に NUL があります"))?;
    let mut err = std::ptr::null_mut();
    // SAFETY: 誤りの文は malloc で返り、ここで放す
    let d = unsafe { sys::kp_audio_duration(c.as_ptr(), &mut err) };
    let e = unsafe { sys::take(err) };
    if d > 0.0 { Ok(d) } else { Err(e.unwrap_or_else(|| format!("{path}: 音として読めません"))) }
}

/// 音のファイルの start 秒から len 秒を、rate Hz・ch ch の f32（左右を交互）に読む（GDR-IO-017）
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn audio_read(path: &str, start: f64, len: f64, rate: u32, ch: usize) -> Result<Vec<f32>, String> {
    let c = std::ffi::CString::new(path).map_err(|_| format!("{path}: 名前に NUL があります"))?;
    let (mut frames, mut err) = (0usize, std::ptr::null_mut());
    // SAFETY: 戻りは frames*ch 個の f32 の malloc の領域で、写した後に放す。誤りの文も放す
    unsafe {
        let p = sys::kp_audio_read(c.as_ptr(), start, len, rate as i32, ch as i32, &mut frames, &mut err);
        let e = sys::take(err);
        if p.is_null() {
            return Err(e.unwrap_or_else(|| format!("{path}: 音を読めません")));
        }
        let v = std::slice::from_raw_parts(p, frames * ch).to_vec();
        sys::kp_free(p.cast());
        Ok(v)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub fn audio_duration(_path: &str) -> Result<f64, String> {
    Err("音はこの OS では読めません（macOS か iOS が要ります）".into())
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub fn audio_read(_path: &str, _start: f64, _len: f64, _rate: u32, _ch: usize) -> Result<Vec<f32>, String> {
    Err("音はこの OS では読めません（macOS か iOS が要ります）".into())
}

/// MP4 の書き手（GDR-IO-013）。finish せずに放すと書くのをやめる
pub struct Mp4 {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    h: *mut std::ffi::c_void,
    len: usize,
    /// 音の ch の数（音なしは 1）
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    ch: usize,
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
impl Mp4 {
    /// path に w×h・fps コマ毎秒・bitrate ビット毎秒の H.264 の MP4 で書き始める。
    /// alpha なら ProRes 4444 の QuickTime（コマは RGBA・straight。GDR-IO-016）
    /// audio は音の入力（周波数・ch の数・ビットレート（ビット毎秒）。GDR-IO-017）。None なら音なし（今までと同じ設定）
    pub fn open(path: &str, w: usize, h: usize, fps: i32, bitrate: usize, alpha: bool, audio: Option<(u32, usize, usize)>) -> Result<Mp4, String> {
        let c = std::ffi::CString::new(path).map_err(|_| format!("{path}: 名前に NUL があります"))?;
        let mode = i32::from(alpha);
        let (ar, ac, ab) = audio.map_or((0, 0, 0), |(r, c, b)| (r as i32, c as i32, b));
        // SAFETY: c は呼び出しの間だけ生きていればよい。戻りは必ず放す（Drop）
        let m = Mp4 { h: unsafe { sys::kp_video_open(c.as_ptr(), w, h, fps, bitrate, mode, ar, ac, ab) }, len: w * h * if alpha { 4 } else { 3 }, ch: ac.max(1) as usize };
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

    /// 音を足す（ch の数ぶん交互の f32。GDR-IO-017）
    pub fn push_audio(&mut self, pcm: &[f32]) -> Result<(), String> {
        // SAFETY: pcm は frames*ch 個の f32
        if unsafe { sys::kp_video_push_audio(self.h, pcm.as_ptr(), pcm.len() / self.ch) } == 1 {
            Ok(())
        } else {
            Err(unsafe { sys::take(sys::kp_video_error(self.h)) }.unwrap_or_else(|| "音を足せません".into()))
        }
    }

    /// 音を全部渡し終えた（GDR-IO-017）
    pub fn end_audio(&mut self) -> Result<(), String> {
        // SAFETY: open で得た書き手
        if unsafe { sys::kp_video_end_audio(self.h) } == 1 {
            Ok(())
        } else {
            Err(unsafe { sys::take(sys::kp_video_error(self.h)) }.unwrap_or_else(|| "音を足せません".into()))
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
    pub fn open(_path: &str, _w: usize, _h: usize, _fps: i32, _bitrate: usize, _alpha: bool, _audio: Option<(u32, usize, usize)>) -> Result<Mp4, String> {
        Err("動画はこの OS では書けません（macOS か iOS が要ります）".into())
    }
    pub fn push(&mut self, _rgb: &[u8]) -> Result<(), String> {
        unreachable!()
    }
    pub fn push_audio(&mut self, _pcm: &[f32]) -> Result<(), String> {
        unreachable!()
    }
    pub fn end_audio(&mut self) -> Result<(), String> {
        unreachable!()
    }
    pub fn finish(self) -> Result<(), String> {
        let _ = self.len;
        unreachable!()
    }
}

/// 動画の形（GDR-IO-022）: 幅・高さ（向きを直す前）・長さ（秒）・向き（度）・コマの速さ・音の道があるか
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoInfo {
    pub w: usize,
    pub h: usize,
    pub dur: f64,
    pub rot: i32,
    pub fps: f64,
    pub audio: bool,
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn video_info(path: &str) -> Result<VideoInfo, String> {
    let c = std::ffi::CString::new(path).map_err(|_| format!("{path}: ファイルの名前に NUL があります"))?;
    let mut v = VideoInfo { w: 0, h: 0, dur: 0.0, rot: 0, fps: 0.0, audio: false };
    let mut a = 0i32;
    let mut err = std::ptr::null_mut();
    // SAFETY: 書き先はどれも有効。err は malloc の文字列か NULL
    let ok = unsafe { sys::kp_vread_info(c.as_ptr(), &mut v.w, &mut v.h, &mut v.dur, &mut v.rot, &mut v.fps, &mut a, &mut err) };
    if ok == 0 {
        return Err(unsafe { sys::take(err) }.unwrap_or_else(|| format!("{path}: 動画として読めません")));
    }
    v.audio = a != 0;
    Ok(v)
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub fn video_info(path: &str) -> Result<VideoInfo, String> {
    Err(format!("{path}: この OS では動画を読めません"))
}

/// 動画のコマを前から順に読む口（GDR-IO-022）。w×h（向きを直す前の向き）の RGB
pub struct VideoReader {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    r: *mut std::ffi::c_void,
    pub w: usize,
    pub h: usize,
}

// SAFETY: 読み手は 1 本のスレッドからだけ使う（持ち主が動くだけ。同時には呼ばない）
unsafe impl Send for VideoReader {}

impl VideoReader {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    pub fn open(path: &str, start: f64, w: usize, h: usize) -> Result<VideoReader, String> {
        let c = std::ffi::CString::new(path).map_err(|_| format!("{path}: ファイルの名前に NUL があります"))?;
        let mut err = std::ptr::null_mut();
        // SAFETY: c は NUL 終わり。戻りは読み手か NULL
        let r = unsafe { sys::kp_vread_open(c.as_ptr(), start, w, h, &mut err) };
        if r.is_null() {
            return Err(unsafe { sys::take(err) }.unwrap_or_else(|| format!("{path}: 動画を読めません")));
        }
        Ok(VideoReader { r, w, h })
    }

    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    pub fn open(path: &str, _start: f64, _w: usize, _h: usize) -> Result<VideoReader, String> {
        Err(format!("{path}: この OS では動画を読めません"))
    }

    /// 次のコマを buf（w×h×3）に書き、時刻（秒）を返す。終わりは None
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    pub fn next(&mut self, buf: &mut [u8]) -> Result<Option<f64>, String> {
        assert_eq!(buf.len(), self.w * self.h * 3);
        let mut pts = 0.0;
        // SAFETY: buf は w*h*3 バイト書ける
        match unsafe { sys::kp_vread_next(self.r, buf.as_mut_ptr(), &mut pts) } {
            1 => Ok(Some(pts)),
            0 => Ok(None),
            _ => Err("動画のコマを読めません".into()),
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    pub fn next(&mut self, _buf: &mut [u8]) -> Result<Option<f64>, String> {
        Ok(None)
    }
}

impl Drop for VideoReader {
    fn drop(&mut self) {
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        // SAFETY: r は open が返した読み手で、ここで 1 度だけ閉じる
        unsafe {
            sys::kp_vread_close(self.r)
        };
    }
}

