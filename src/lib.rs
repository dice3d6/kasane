//! kasane：画像を、半透明の回転した楕円（既定）・三角形・長方形を重ねて模写し、SVG に書き出す。
//! 層に分けて動かすために、描く範囲と、埋めてから描く穴（多角形か白黒の絵）を指定できる。
//! 層の設定ファイルで複数の層を一度に描き、動かして見るプレビューの HTML も書ける。
//! 精度を段階で選べ（GDR-CLI-001）、制作の過程を MP4 の動画に書ける（GDR-IO-003）。クイズの演出の動画も書ける（GDR-IO-005）。エフェクトの動画（GDR-ANIM-017）も書ける。

mod anim;
mod audio;
mod bmp;
mod camera;
mod cli;
mod effect;
mod ffi;
mod finale;
mod fit;
mod geom;
mod bits;
mod dgrid;
mod digit;
mod glyph;
mod grain;
mod ground;
mod hype;
mod iocheck;
mod layers;
mod mask;
mod morph;
mod movie;
mod opts;
mod order;
mod palette;
mod parts;
mod platform;
mod prep;
mod quiz;
mod rng;
mod scenario;
mod silhouette;
mod synth;
mod textsrc;

pub use cli::{cli_main, run_args};
