//! macOS 向けのときだけ、Swift の層（platform/swift）を swiftc で静的ライブラリにしてつなぐ（GDR-DEV-003）。
//! iOS 向けでは何もしない（同じ Swift のファイルをアプリがつなぐ）。Apple 以外では Swift の層なし。

use std::process::Command;

fn out(cmd: &mut Command) -> Option<String> {
    let o = cmd.output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn main() {
    println!("cargo:rerun-if-changed=platform/swift");
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let dir = std::env::var("OUT_DIR").unwrap();
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        a => panic!("この CPU（{a:?}）向けの Swift の層は作れません"),
    };
    // OS の最小の版は rustc の既定（aarch64 は 11.0・x86_64 は 10.12）に合わせ、Swift の側は 11.0 を下限にする
    let min = std::env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| "11.0".into());
    let mut swift: Vec<String> = std::fs::read_dir("platform/swift")
        .expect("platform/swift がありません")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "swift"))
        .map(|p| p.display().to_string())
        .collect();
    swift.sort();
    let Some(swiftc) = out(Command::new("xcrun").args(["--find", "swiftc"])) else {
        panic!("Swift のコンパイラ（swiftc）が見つかりません。Xcode か Command Line Tools を入れてください（xcode-select --install）");
    };
    let Some(sdk) = out(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"])) else {
        panic!("macOS の SDK が見つかりません（xcrun --sdk macosx --show-sdk-path）");
    };
    let lib = format!("{dir}/libkasane_platform.a");
    let st = Command::new(&swiftc)
        .args(["-sdk", &sdk])
        .args(["-emit-library", "-static", "-parse-as-library", "-O", "-swift-version", "5", "-module-name", "KasanePlatform"])
        .args(["-target", &format!("{arch}-apple-macosx{min}")])
        .args(&swift)
        .args(["-o", &lib])
        .status()
        .expect("swiftc を呼べません");
    assert!(st.success(), "Swift の層のコンパイルに失敗しました");
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=static=kasane_platform");
    // Swift の実行時ライブラリ（OS の /usr/lib/swift）と、互換のための静的ライブラリ（ツールの lib/swift/macosx）
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    println!("cargo:rustc-link-search=native=/usr/lib/swift");
    if let Some(tc) = std::path::Path::new(&swiftc).parent().and_then(|p| p.parent()) {
        println!("cargo:rustc-link-search=native={}", tc.join("lib/swift/macosx").display());
    }
    for f in ["Foundation", "CoreGraphics", "ImageIO", "CoreText", "CoreMedia", "CoreVideo", "AVFoundation"] {
        println!("cargo:rustc-link-lib=framework={f}");
    }
}
