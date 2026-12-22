//! 読むファイルと書き出すファイルの確かめ（GDR-CLI-007）。ここは比べ方だけを持ち、どのオプションが何を読み書きするかは
//! `src/cli/check/files.rs`（`inputs`・`outputs`）が集めて渡す。名前の字面だけの確かめ（`names`）は引数を読んだ最後に、ファイルシステムに聞く確かめ（`files`）は
//! 描く前に行う
use std::path::{Component, Path, PathBuf};

/// 1 つのファイル: どのオプションのものか（誤りの文に出す名前）と、パス
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub opt: String,
    pub path: String,
}

impl File {
    pub fn new(opt: impl Into<String>, path: impl Into<String>) -> File {
        File { opt: opt.into(), path: path.into() }
    }
}

/// 拡張子が exts（`.svg` など。小文字で書く）のどれかか（大文字小文字は区別しない）
pub fn ext_is(path: &str, exts: &[&str]) -> bool {
    let p = path.to_lowercase();
    exts.iter().any(|e| p.ends_with(e) && p.len() > e.len())
}

/// 動画と同じ名前の横のファイル（`a.mp4` → `a.txt`・`a.cues.txt`）。拡張子 .mp4・.mov（大文字小文字は問わない）を外して tail を付ける
pub fn sidecar(video: &str, tail: &str) -> String {
    let stem = match video.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !s.ends_with('/') && ["mp4", "mov"].contains(&e.to_lowercase().as_str()) => s,
        _ => video,
    };
    format!("{stem}{tail}")
}

/// 親のフォルダ（名前だけのときは `.`）
fn parent(path: &str) -> &Path {
    Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

/// 字面で整えた親のフォルダ（`.` の段を除く。`..` はそのまま）と、小文字にしたファイルの名前
fn name_key(path: &str) -> (PathBuf, String) {
    let dir: PathBuf = parent(path).components().filter(|c| !matches!(c, Component::CurDir)).collect();
    let name = Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    (dir, name.to_lowercase())
}

/// 文の中のオプションの名前（`--movie` のように英字で終われば、続く日本語との間に空白を置く）
fn w(opt: &str) -> String {
    if opt.ends_with(|c: char| c.is_ascii()) { format!("{opt} ") } else { opt.to_string() }
}

/// 文の中ほどのオプションの名前（前後とも、英字なら空白を置く）
fn mid(opt: &str) -> String {
    if opt.starts_with(|c: char| c.is_ascii()) { format!(" {}", w(opt)) } else { w(opt) }
}

/// 2 つのファイルの名前が同じだったときの誤りの文（大文字小文字だけが違えばそう添える）
fn clash(a: &File, b: &File, case_only: bool) -> String {
    let note = if case_only { "（大文字小文字だけが違う名前です）" } else { "" };
    if a.path == b.path {
        format!("{}と{}が同じ名前です: {}{note}", w(&a.opt), mid(&b.opt), a.path)
    } else {
        format!("{}と{}が同じ名前です: {}・{}{note}", w(&a.opt), mid(&b.opt), a.path, b.path)
    }
}

/// ファイル名の最後の段が大文字小文字だけ違うか
fn case_only(a: &str, b: &str) -> bool {
    let n = |p: &str| Path::new(p).file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    n(a) != n(b) && n(a).to_lowercase() == n(b).to_lowercase()
}

/// 名前の字面だけで見る重なり（ファイルシステムに触らない）: 書き出しどうしと、書き出しと入力。
/// 親のフォルダは `.` の段を除いて比べ、ファイルの名前は大文字小文字を区別しない
pub fn names(ins: &[File], outs: &[File]) -> Result<(), String> {
    for (i, a) in outs.iter().enumerate() {
        let ka = name_key(&a.path);
        for b in outs[..i].iter().chain(ins) {
            if name_key(&b.path) == ka {
                return Err(clash(b, a, case_only(&a.path, &b.path)));
            }
        }
    }
    Ok(())
}

/// ファイルシステムに聞く確かめ（描く前）:
/// 1. 入力が無い・フォルダである
/// 2. 書き出し先のフォルダが無い・書き出し先がフォルダである
/// 3. 書き出しが入力と同じファイル（すでにあるファイルは canonicalize の答えで比べる。リンク・大文字小文字も、ファイルシステムの答えでそろう）
/// 4. 書き出しどうしが同じファイル（親のフォルダを canonicalize し、ファイルの名前は大文字小文字を区別しない）
///
/// 親のフォルダを権限などで調べられないとき（無いのでないとき）は誤りにせず、字面の比べに落とす
pub fn files(ins: &[File], outs: &[File]) -> Result<(), String> {
    let mut real_in = Vec::new();
    for f in ins {
        match std::fs::metadata(&f.path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(format!("{}のファイルがありません: {}", w(&f.opt), f.path)),
            Ok(m) if m.is_dir() => return Err(format!("{}はフォルダです（ファイルを指定します）: {}", w(&f.opt), f.path)),
            _ => {}
        }
        if let Ok(c) = std::fs::canonicalize(&f.path) {
            real_in.push((f, c));
        }
    }
    let mut keys: Vec<(&File, (PathBuf, String))> = Vec::new();
    for f in outs {
        let dir = parent(&f.path);
        let cdir = match std::fs::canonicalize(dir) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(format!("{}の書き出し先のフォルダがありません: {}", w(&f.opt), dir.display())),
            Err(_) => dir.to_path_buf(),
        };
        if Path::new(&f.path).is_dir() {
            return Err(format!("{}の書き出し先がフォルダです（ファイルの名前を指定します）: {}", w(&f.opt), f.path));
        }
        if let Ok(c) = std::fs::canonicalize(&f.path)
            && let Some((g, _)) = real_in.iter().find(|(_, r)| *r == c)
        {
            return Err(format!("{}が{}と同じファイルです（読むファイルを上書きします）: {}", w(&f.opt), mid(&g.opt), f.path));
        }
        let name = Path::new(&f.path).file_name().map_or_else(|| f.path.clone(), |n| n.to_string_lossy().into_owned());
        let key = (cdir, name.to_lowercase());
        if let Some((g, _)) = keys.iter().find(|(_, k)| *k == key) {
            return Err(clash(g, f, case_only(&g.path, &f.path)));
        }
        keys.push((f, key));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(o: &str, p: &str) -> File {
        File::new(o, p)
    }

    #[test]
    fn ext_and_sidecar() {
        assert!(ext_is("a.svg", &[".svg"]) && ext_is("A.SVG", &[".svg"]) && ext_is("d/a.htm", &[".html", ".htm"]));
        assert!(!ext_is("a.png", &[".svg"]) && !ext_is(".svg", &[".svg"]) && !ext_is("a", &[".svg"]));
        assert_eq!(sidecar("d/m.mp4", ".txt"), "d/m.txt");
        assert_eq!(sidecar("m.Mp4", ".cues.txt"), "m.cues.txt");
        assert_eq!(sidecar("m.MOV", ".cues.txt"), "m.cues.txt");
        assert_eq!(sidecar("m.v.mp4", ".txt"), "m.v.txt");
        assert_eq!(sidecar("m", ".txt"), "m.txt");
        assert_eq!(sidecar("d.x/m", ".txt"), "d.x/m.txt");
    }

    /// 字面の比べ（ファイルシステムに触らないので、どのボリュームでも同じ）
    #[test]
    fn names_by_letters() {
        let ins = [f("入力", "in.jpg")];
        assert!(names(&ins, &[f("出力", "a.svg"), f("--movie", "m.mp4")]).is_ok());
        let e = names(&ins, &[f("出力", "a.svg"), f("--movie", "d/./x.mp4"), f("--quiz", "d/x.mp4")]).unwrap_err();
        assert!(e.contains("--movie と --quiz が同じ名前です"), "{e}");
        let e = names(&ins, &[f("出力", "a.svg"), f("--quiz", "Q.MP4"), f("--movie", "q.mp4")]).unwrap_err();
        assert!(e.contains("大文字小文字だけ"), "{e}");
        let e = names(&ins, &[f("出力", "./in.jpg")]).unwrap_err();
        assert!(e.contains("入力と出力"), "{e}");
        // 親の道筋が違えば別（`..` は解かない。それはファイルシステムの確かめで見る）
        assert!(names(&[], &[f("出力", "a/x.svg"), f("--preview", "b/x.svg")]).is_ok());
    }

    #[test]
    fn files_on_disk() {
        let d = std::env::temp_dir().join(format!("kasane_iocheck_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let p = |s: &str| d.join(s).to_string_lossy().into_owned();
        std::fs::write(p("in.jpg"), b"x").unwrap();
        std::fs::write(p("msg.txt"), b"x").unwrap();
        let ins = [f("入力", &p("in.jpg")), f("--digit-order-file", &p("msg.txt"))];
        assert!(files(&ins, &[f("出力", &p("a.svg")), f("--parts", &p("msg.mp4"))]).is_ok());
        // 書き出しが入力と同じ（字面が違っても）
        let e = files(&ins, &[f("出力", &p("a.svg")), f("--parts の区切りの表", &p("sub/../msg.txt"))]).unwrap_err();
        assert!(e.contains("--digit-order-file と同じファイル"), "{e}");
        // 書き出しどうし
        let e = files(&ins, &[f("出力", &p("a.svg")), f("--movie", &p("sub/../m.mp4")), f("--quiz", &p("m.mp4"))]).unwrap_err();
        assert!(e.contains("--movie と --quiz"), "{e}");
        // 入力が無い・フォルダ
        assert!(files(&[f("--to", &p("nai.jpg"))], &[]).unwrap_err().contains("--to のファイルがありません"));
        assert!(files(&[f("--to", &p("sub"))], &[]).unwrap_err().contains("フォルダです"));
        // 書き出し先のフォルダが無い・書き出し先がフォルダ
        assert!(files(&[], &[f("出力", &p("nai/a.svg"))]).unwrap_err().contains("書き出し先のフォルダがありません"));
        assert!(files(&[], &[f("出力", &p("sub"))]).unwrap_err().contains("書き出し先がフォルダです"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
