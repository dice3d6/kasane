//! アプリから呼ぶ C の入口（GDR-DEV-003）。引数は CLI と同じ並び。同時に走らせるのは 1 つだけ。

use std::ffi::{CStr, CString, c_char, c_int};
use std::sync::Mutex;

/// 最後の誤りの文（`kasane_last_error` で取り出す）
static LAST: Mutex<Option<CString>> = Mutex::new(None);

/// CLI と同じ引数（argv[0] はコマンドの名前で読み飛ばす）で kasane を走らせる。戻り値は CLI の終了コード
/// （0 成功・1 失敗・2 使い方の誤り。中で panic したら 3）。本体は別のスレッドで走らせ、panic を誤りに変える
///
/// # Safety
/// argv は argc 個の、NUL で終わる UTF-8 の文字列を指すこと
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kasane_run(argc: c_int, argv: *const *const c_char) -> c_int {
    let args: Vec<String> = (1..argc.max(0) as usize)
        .map(|i| unsafe { CStr::from_ptr(*argv.add(i)) }.to_string_lossy().into_owned())
        .collect();
    let res = std::thread::Builder::new().stack_size(64 << 20).spawn(move || crate::run_args(args.into_iter())).map(|h| h.join());
    let (code, msg) = match res {
        Ok(Ok(r)) => r,
        Ok(Err(p)) => {
            let m = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            (3, format!("中で止まりました（panic）: {m}"))
        }
        Err(e) => (3, format!("スレッドを作れません: {e}")),
    };
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = CString::new(msg.replace('\0', " ")).ok();
    code
}

/// 最後の `kasane_run` の誤りの文（なければ空の文字列）。次の `kasane_run` まで有効
#[unsafe(no_mangle)]
pub extern "C" fn kasane_last_error() -> *const c_char {
    let g = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match g.as_ref() {
        Some(c) => c.as_ptr(),
        None => c"".as_ptr(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_error_is_reported() {
        let a: Vec<CString> = ["kasane", "--no-such-option"].iter().map(|s| CString::new(*s).unwrap()).collect();
        let p: Vec<*const c_char> = a.iter().map(|c| c.as_ptr()).collect();
        let code = unsafe { kasane_run(p.len() as c_int, p.as_ptr()) };
        assert_eq!(code, 2);
        let e = unsafe { CStr::from_ptr(kasane_last_error()) }.to_string_lossy().into_owned();
        assert!(e.contains("--no-such-option") || !e.is_empty(), "{e}");
    }
}
