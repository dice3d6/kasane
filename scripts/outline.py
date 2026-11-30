# 作業用の絵に多角形の線を重ねた BMP を書く（多角形が輪郭を囲んでいるかを見る）。標準ライブラリだけ
# 使い方: python3 -I outline.py work.bmp 出力.bmp 多角形のファイル…（ファイルごとに色を変える）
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

COLORS = [[255, 0, 255], [0, 255, 255], [255, 255, 0], [0, 255, 0], [255, 80, 0]]
w, h, px = read(sys.argv[1])
for fi, f in enumerate(sys.argv[3:]):
    c = COLORS[fi % len(COLORS)]
    for poly in polys(f):
        for i in range(len(poly)):
            (x0, y0), (x1, y1) = poly[i - 1], poly[i]
            n = int(max(abs(x1 - x0), abs(y1 - y0))) + 1
            for k in range(n + 1):
                x = x0 + (x1 - x0) * k / n
                y = y0 + (y1 - y0) * k / n
                for dx in (0, 1):
                    for dy in (0, 1):
                        xi, yi = int(x) + dx, int(y) + dy
                        if 0 <= xi < w and 0 <= yi < h:
                            px[yi][xi] = c
write(sys.argv[2], w, h, px)
print(sys.argv[2])
