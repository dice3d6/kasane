// kasane をアプリから呼ぶ入口（GDR-DEV-003）。Rust のライブラリ（staticlib）が持つ。
// 引数は CLI と同じ並び（argv[0] はコマンドの名前で読み飛ばす）。同時に走らせるのは 1 つだけ。
#ifndef KASANE_H
#define KASANE_H

#ifdef __cplusplus
extern "C" {
#endif

// 戻り値: 0 成功・1 失敗・2 使い方の誤り・3 中で止まった（panic）
int kasane_run(int argc, const char *const *argv);

// 最後の kasane_run の誤りの文（UTF-8・1 行。使い方の全文は付けない。なければ空）。次の kasane_run まで有効
const char *kasane_last_error(void);

#ifdef __cplusplus
}
#endif

#endif
