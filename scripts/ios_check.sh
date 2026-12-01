#!/bin/zsh
# iOS 向けに作れること・動くことを確かめる（GDR-DEV-003）。
# Rust のライブラリ（staticlib）と Swift の層を iOS シミュレータ向けに作ってつなぎ、起動中のシミュレータで kasane を走らせる。
# 使い方: scripts/ios_check.sh 入力の絵 出力の場所（例: /tmp/ios） [足す引数…]  … 起動中のシミュレータが要る（xcrun simctl boot …）
# 足す引数は kasane にそのまま渡す（例: --parts-music 曲.wav。ファイルは出力の場所に写して渡す）
set -e
cd ${0:A:h}/..
IN=${1:?入力の絵}; OUT=${2:?出力の場所}
mkdir -p $OUT
cargo rustc --lib --release --target aarch64-apple-ios --crate-type staticlib
cargo rustc --lib --release --target aarch64-apple-ios-sim --crate-type staticlib
xcrun --sdk iphoneos swiftc -emit-library -static -parse-as-library -O -swift-version 5 -module-name KasanePlatform -target arm64-apple-ios15.0 platform/swift/*.swift -o $OUT/libkasane_platform_ios.a
xcrun --sdk iphonesimulator swiftc -emit-library -static -parse-as-library -O -swift-version 5 -module-name KasanePlatform -target arm64-apple-ios15.0-simulator platform/swift/*.swift -o $OUT/libkasane_platform_sim.a
cat > $OUT/main.c <<'C'
#include <stdio.h>
#include "kasane.h"
int main(int argc, const char **argv) {
    int r = kasane_run(argc, argv);
    printf("kasane_run = %d %s\n", r, kasane_last_error());
    return r;
}
C
SDK=$(xcrun --sdk iphonesimulator --show-sdk-path); TC=${$(xcrun --find swiftc):h:h}
xcrun --sdk iphonesimulator clang -target arm64-apple-ios15.0-simulator -Iplatform/include $OUT/main.c target/aarch64-apple-ios-sim/release/libkasane.a $OUT/libkasane_platform_sim.a \
  -L$SDK/usr/lib/swift -L$TC/lib/swift/iphonesimulator -framework Foundation -framework CoreGraphics -framework ImageIO -framework CoreText \
  -framework AVFoundation -framework CoreMedia -framework CoreVideo -o $OUT/kasane_sim
cp $IN $OUT/in.${IN:e}
xcrun simctl spawn booted $OUT/kasane_sim $OUT/in.${IN:e} $OUT/out.svg --style mosaic -n 150 --parts $OUT/parts.mp4 --parts-texts quiz --aspect 16:9 --title "何の絵でしょう？|当ててみて" "${@:3}"
