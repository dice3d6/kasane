# 図形の枚数と画質の関係を測る（教材の道具）。描いた SVG を頭から k 枚で切り、それぞれを sips で描いて入力との PSNR を測る。
# SVG は図形を置いた順に並んでいるので、途中の絵は頭から k 枚の絵と同じ。1 枚で描いた SVG だけ（--layers の SVG は不可）
# 使い方: python3 curve.py 入力.bmp 描いた.svg 出力ディレクトリ
# 書くもの: curve.tsv（枚数・PSNR・SVG の大きさ）、curve.png（グラフ）、steps.png（途中の絵を並べたもの）。表は標準出力にも出す
import math
import os
import re
import subprocess
import sys

inp, svg_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
here = os.path.dirname(os.path.abspath(__file__))
os.makedirs(out, exist_ok=True)
svg = open(svg_path).read()
if svg.count('<g id=') > 0:
    sys.exit("層に分けた SVG は測れません（1 枚で描いた SVG か、層ごとの SVG を渡してください）")
shapes = list(re.finditer(r'<(ellipse|polygon|rect)\b[^>]*/>', svg))
# 初めの <rect> は下地（塗りつぶし）なので図形に数えない
if shapes and shapes[0].group(1) == 'rect' and 'width="100%"' not in shapes[0].group(0) and ' x=' not in shapes[0].group(0):
    shapes = shapes[1:]
n = len(shapes)
if n == 0:
    sys.exit("図形が見つかりません")
head, tail = svg[:shapes[0].start()], svg[shapes[-1].end():]
m = re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', svg)
vw, vh = float(m.group(1)), float(m.group(2))


def size(p):
    r = subprocess.run(['sips', '-g', 'pixelWidth', '-g', 'pixelHeight', p], capture_output=True, text=True).stdout
    return int(re.search(r'pixelWidth: (\d+)', r).group(1)), int(re.search(r'pixelHeight: (\d+)', r).group(1))


iw, ih = size(inp)


def cut(k):
    body = svg[shapes[0].start():shapes[k - 1].end()] if k > 0 else ''
    s = head + body + tail
    return re.sub(r'(<svg[^>]*?) width="[^"]*" height="[^"]*"', r'\1', s, count=1).replace('<svg ', f'<svg width="{iw}" height="{ih}" ', 1)


ks = [0]
k = 1
while k < n:
    for f in (1, 3):
        if k * f < n:
            ks.append(k * f)
    k *= 10
ks.append(n)
rows = []
for k in ks:
    p = os.path.join(out, f'cut_{k}.svg')
    open(p, 'w').write(cut(k))
    b = os.path.join(out, f'cut_{k}.bmp')
    subprocess.run(['sips', '-s', 'format', 'bmp', p, '--out', b], capture_output=True, check=True)
    r = subprocess.run([sys.executable, '-I', os.path.join(here, 'psnr.py'), inp, b], capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(r.stderr or r.stdout)
    db = float(re.search(r'PSNR ([\d.]+)', r.stdout).group(1))
    rows.append((k, db, os.path.getsize(p)))
    os.remove(b)
with open(os.path.join(out, 'curve.tsv'), 'w') as f:
    f.write('枚数\tPSNR(dB)\tSVG(バイト)\n')
    for k, db, sz in rows:
        f.write(f'{k}\t{db:.2f}\t{sz}\n')
print('枚数\tPSNR(dB)\tSVG(KB)')
for k, db, sz in rows:
    print(f'{k}\t{db:.2f}\t{sz / 1024:.1f}')

# グラフ（横は枚数の対数。0 枚（下地だけ）は表だけに書く）
W, H, L, R, T, B = 720, 420, 70, 30, 30, 60
x_of = lambda k: L + (W - L - R) * (math.log10(max(k, 1)) / math.log10(max(n, 10)))
lo = math.floor(min(db for _, db, _ in rows) / 5) * 5
hi = math.ceil(max(db for _, db, _ in rows) / 5) * 5
y_of = lambda db: T + (H - T - B) * (1 - (db - lo) / max(hi - lo, 1))
g = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">',
     f'<rect width="{W}" height="{H}" fill="#ffffff"/>',
     '<g font-family="Hiragino Sans" font-size="13" fill="#444">']
for v in range(int(lo), int(hi) + 1, 5):
    y = y_of(v)
    g.append(f'<line x1="{L}" y1="{y:.1f}" x2="{W - R}" y2="{y:.1f}" stroke="#e4e4e4"/><text x="{L - 8}" y="{y + 4:.1f}" text-anchor="end">{v}</text>')
e = 0
while 10 ** e <= n:
    x = x_of(10 ** e)
    g.append(f'<line x1="{x:.1f}" y1="{T}" x2="{x:.1f}" y2="{H - B}" stroke="#e4e4e4"/><text x="{x:.1f}" y="{H - B + 20}" text-anchor="middle">{10 ** e}</text>')
    e += 1
g.append(f'<text x="{(L + W - R) / 2}" y="{H - 12}" text-anchor="middle">図形の枚数（対数）</text>')
g.append(f'<text x="18" y="{(T + H - B) / 2}" text-anchor="middle" transform="rotate(-90 18 {(T + H - B) / 2})">PSNR（dB。高いほど元に近い）</text>')
rows_g = [r for r in rows if r[0] > 0]
pts = ' '.join(f'{x_of(k):.1f},{y_of(db):.1f}' for k, db, _ in rows_g)
g.append(f'<polyline points="{pts}" fill="none" stroke="#2f6fb3" stroke-width="2.5"/>')
for k, db, _ in rows_g:
    g.append(f'<circle cx="{x_of(k):.1f}" cy="{y_of(db):.1f}" r="4" fill="#2f6fb3"/>')
g.append('</g></svg>')
gp = os.path.join(out, 'curve_graph.svg')
open(gp, 'w').write('\n'.join(g))
subprocess.run(['sips', '-s', 'format', 'png', gp, '--out', os.path.join(out, 'curve.png')], capture_output=True, check=True)

# 途中の絵を並べる（10・100・1000…と全部。入れ子の SVG を 1 枚に）
# 全部の枚数に近すぎる段（2 倍に満たない）は並べない
pick = [k for k in ks if k in (10, 100, 1000, 10000, 100000) and k * 2 <= n] + [n]
cw = 360
chh = cw * vh / vw
cols = min(len(pick), 3)
rows_n = math.ceil(len(pick) / cols)
TW, TH = cols * (cw + 10) + 10, rows_n * (chh + 36) + 10
s = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{TW:.0f}" height="{TH:.0f}" viewBox="0 0 {TW:.0f} {TH:.0f}"><rect width="{TW:.0f}" height="{TH:.0f}" fill="#ffffff"/>']
for i, k in enumerate(pick):
    x, y = 10 + (i % cols) * (cw + 10), 10 + (i // cols) * (chh + 36)
    inner = cut(k)
    inner = re.sub(r'<svg[^>]*>', f'<svg x="{x}" y="{y}" width="{cw}" height="{chh:.1f}" viewBox="0 0 {vw:g} {vh:g}">', inner, count=1)
    inner = re.sub(r'<metadata>.*?</metadata>', '', inner, flags=re.S)
    db = dict((a, b) for a, b, _ in rows)[k]
    s.append(inner)
    s.append(f'<text x="{x + cw / 2}" y="{y + chh + 24:.1f}" text-anchor="middle" font-family="Hiragino Sans" font-size="15" fill="#333">{k} 枚・{db:.1f} dB</text>')
s.append('</svg>')
sp = os.path.join(out, 'steps.svg')
open(sp, 'w').write(''.join(s))
subprocess.run(['sips', '-s', 'format', 'png', sp, '--out', os.path.join(out, 'steps.png')], capture_output=True, check=True)
for k in ks:
    os.remove(os.path.join(out, f'cut_{k}.svg'))
print(f"{out}/curve.tsv・curve.png・steps.png")
