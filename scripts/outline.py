# 作業用の絵に多角形の線を重ねた BMP を書く（多角形が輪郭を囲んでいるかを見る）。標準ライブラリだけ
# 骨のファイル（kasane の --rig。1 行に「名前 親 x y …」）も渡せて、関節を四角、線の骨と親子のつながりを線で重ねる
# 使い方: python3 -I outline.py work.bmp 出力.bmp 多角形か骨のファイル…（ファイルごとに色を変える）
import struct, sys

def read(p):
    b = open(p, 'rb').read()
    off = struct.unpack_from('<I', b, 10)[0]
    w, h = struct.unpack_from('<ii', b, 18)
    bpp = struct.unpack_from('<H', b, 28)[0] // 8
    st = (w * bpp + 3) // 4 * 4
    H = abs(h)
    px = [[None] * w for _ in range(H)]
    for y in range(H):
        r = y if h < 0 else H - 1 - y
        o = off + r * st
        for x in range(w):
            q = o + x * bpp
            px[y][x] = [b[q + 2], b[q + 1], b[q]]
    return w, H, px

def write(p, w, h, px):
    st = (w * 3 + 3) // 4 * 4
    data = bytearray()
    for y in range(h - 1, -1, -1):
        row = bytearray()
        for x in range(w):
            r, g, bl = px[y][x]
            row += bytes([bl, g, r])
        data += row + bytes(st - len(row))
    hdr = b'BM' + struct.pack('<IHHI', 54 + len(data), 0, 0, 54) + struct.pack('<IiiHHIIiiII', 40, w, h, 1, 24, 0, len(data), 2835, 2835, 0, 0)
    open(p, 'wb').write(hdr + data)

def polys(p):
    out = []
    for l in open(p):
        l = l.strip()
        if not l or l.startswith('#'):
            continue
        v = [float(t) for t in l.replace(',', ' ').split()]
        out.append(list(zip(v[0::2], v[1::2])))
    return out

def num(t):
    try:
        float(t)
        return True
    except ValueError:
        return False

# 骨のファイルなら（骨の点の並び, 親の点とつなぐ線の並び）、多角形のファイルなら None
def bones(p):
    rows = [l.split('#')[0].split() for l in open(p)]
    rows = [r for r in rows if r]
    if not rows or num(rows[0][0].split(',')[0]):
        return None
    pts, links = {}, []
    for r in rows:
        v = [float(t) for t in r[2:] if '=' not in t]
        pts[r[0]] = list(zip(v[0::2], v[1::2]))
        if r[1] in pts:
            links.append((pts[r[1]][-1], pts[r[0]][0]))
    return list(pts.values()), links

COLORS = [[255, 0, 255], [0, 255, 255], [255, 255, 0], [0, 255, 0], [255, 80, 0]]
w, h, px = read(sys.argv[1])

def dot(x, y, c, r):
    for yi in range(int(y) - r, int(y) + r + 1):
        for xi in range(int(x) - r, int(x) + r + 1):
            if 0 <= xi < w and 0 <= yi < h:
                px[yi][xi] = c

def line(p, q, c, gap=1):
    (x0, y0), (x1, y1) = p, q
    n = int(max(abs(x1 - x0), abs(y1 - y0))) + 1
    for k in range(0, n + 1, gap):
        x = x0 + (x1 - x0) * k / n
        y = y0 + (y1 - y0) * k / n
        for dx in (0, 1):
            for dy in (0, 1):
                xi, yi = int(x) + dx, int(y) + dy
                if 0 <= xi < w and 0 <= yi < h:
                    px[yi][xi] = c

for fi, f in enumerate(sys.argv[3:]):
    c = COLORS[fi % len(COLORS)]
    rig = bones(f)
    if rig is None:
        for poly in polys(f):
            for i in range(len(poly)):
                line(poly[i - 1], poly[i], c)
        continue
    r = max(3, max(w, h) // 250)
    for p, q in rig[1]:
        line(p, q, c, 6)
    for b in rig[0]:
        for p, q in zip(b, b[1:]):
            line(p, q, c)
        for x, y in b:
            dot(x, y, [0, 0, 0], r + 1)
            dot(x, y, c, r)
write(sys.argv[2], w, h, px)
print(sys.argv[2])
