# 作風の見本の一覧を作る: 1 つの絵から作風をすべて（か選んだものを）描き、名前の付いた一覧の PNG にする。
# 使い方: python3 -I styles.py 入力の絵 出力ディレクトリ [作風,作風,…] [列の数]
# 書くもの: 出力ディレクトリに 作風.svg と 作風.png（sips で描く）、一覧 contact_sheet.png（元の絵 + 作風。名前付き）
# kasane は PATH か、リポジトリの target/release/kasane を使う。図形の数は作風の既定（-q は付けない）
# 出力ディレクトリに 作風.png がすでにあれば描き直さない（消すと描き直す。一覧だけ作り直すときに使う）
import base64
import os
import re
import shutil
import subprocess
import sys
import time

ALL = ['poster', 'woodcut', 'lowpoly', 'mosaic', 'abstract', 'icon', 'brush', 'sketch', 'pencil', 'pointillism', 'watercolor',
       'mono', 'sepia', 'blueprint', 'chalk', 'popart', 'comic', 'stainedglass', 'colorpencil', 'neon', 'pixelart', 'placeholder']
inp, out = sys.argv[1], sys.argv[2]
styles = sys.argv[3].split(',') if len(sys.argv) > 3 and sys.argv[3] else ALL
cols = int(sys.argv[4]) if len(sys.argv) > 4 else 6
here = os.path.dirname(os.path.abspath(__file__))
kasane = shutil.which('kasane') or os.path.join(here, '..', 'target', 'release', 'kasane')
if not os.path.exists(kasane):
    sys.exit('kasane が見つかりません（PATH に置くか、cargo build --release してください）')
os.makedirs(out, exist_ok=True)


def run(args):
    return subprocess.run(args, capture_output=True, text=True)


def size(p):
    r = run(['sips', '-g', 'pixelWidth', '-g', 'pixelHeight', p]).stdout
    return int(re.search(r'pixelWidth: (\d+)', r).group(1)), int(re.search(r'pixelHeight: (\d+)', r).group(1))


orig = os.path.join(out, '00_original.png')
run(['sips', '-s', 'format', 'png', inp, '--out', orig])
iw, ih = size(orig)
rows_info = []
for st in styles:
    svg, png = os.path.join(out, f'{st}.svg'), os.path.join(out, f'{st}.png')
    if os.path.exists(png) and os.path.exists(svg):
        rows_info.append((st, 0.0, os.path.getsize(svg)))
        continue
    t0 = time.time()
    r = run([kasane, inp, svg, '--style', st])
    if r.returncode != 0:
        print(f'{st}: 描けません: {r.stderr.strip()}', file=sys.stderr)
        continue
    run(['sips', '-s', 'format', 'png', svg, '--out', png])
    rows_info.append((st, time.time() - t0, os.path.getsize(svg)))
    print(f'{st}\t{time.time() - t0:.1f} 秒\t{os.path.getsize(svg) / 1024:.0f}KB')

# 一覧: 小さくした PNG を SVG に埋め込んで並べ、名前を下に書いて sips で PNG にする（ほかの道具は要らない。
# sips は SVG から別のファイルの画像を読まないので、data: で埋め込む）
names = [('元の絵', orig)] + [(st, os.path.join(out, f'{st}.png')) for st, _, _ in rows_info]
cw = 240
chh = round(cw * ih / iw)
lh = 30
n = len(names)
rows = (n + cols - 1) // cols
W, H = cols * (cw + 8) + 8, rows * (chh + lh + 8) + 8
parts = [f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{W}" height="{H}"><rect width="{W}" height="{H}" fill="#202226"/>']
for k, (name, p) in enumerate(names):
    x, y = 8 + (k % cols) * (cw + 8), 8 + (k // cols) * (chh + lh + 8)
    small = os.path.join(out, '.small.png')
    run(['sips', '-Z', str(max(cw, chh)), p, '--out', small])
    data = base64.b64encode(open(small, 'rb').read()).decode()
    os.remove(small)
    parts.append(f'<image x="{x}" y="{y}" width="{cw}" height="{chh}" preserveAspectRatio="xMidYMid meet" xlink:href="data:image/png;base64,{data}"/>')
    parts.append(f'<text x="{x + cw / 2}" y="{y + chh + 21}" font-family="Hiragino Sans" font-size="16" fill="#f0f0f0" text-anchor="middle">{name}</text>')
parts.append('</svg>')
sheet_svg = os.path.join(out, 'contact_sheet.svg')
open(sheet_svg, 'w').write(''.join(parts))
run(['sips', '-s', 'format', 'png', sheet_svg, '--out', os.path.join(out, 'contact_sheet.png')])
os.remove(sheet_svg)
print(f'{out}/contact_sheet.png（{len(rows_info)} 作風）')
