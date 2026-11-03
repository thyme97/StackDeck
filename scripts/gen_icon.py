#!/usr/bin/env python3
"""StackDeck 应用图标生成器（F6）：层叠卡片意象，纯标准库（zlib/struct），SDF 抗锯齿。
输出 1024x1024 PNG 供 `tauri icon` 重生成全尺寸。
"""
import struct, zlib, math

S = 1024

def clamp(x, lo, hi):
    return max(lo, min(hi, x))

def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))

def sd_round_rect(px, py, cx, cy, hw, hh, r):
    """到圆角矩形的带符号距离（负=内部）"""
    qx = abs(px - cx) - (hw - r)
    qy = abs(py - cy) - (hh - r)
    ox = max(qx, 0.0)
    oy = max(qy, 0.0)
    return math.hypot(ox, oy) + min(max(qx, qy), 0.0) - r

def cov(d):
    """1.5px 羽化覆盖度"""
    return clamp(0.5 - d / 1.5, 0.0, 1.0)

# 背景：深板岩纵向渐变 #20293A -> #10141C；圆角 224
BG_TOP = (0x20, 0x29, 0x3A)
BG_BOT = (0x10, 0x14, 0x1C)
# 强调渐变：青 -> 蓝（左上 -> 右下）
ACC_A = (0x2D, 0xD4, 0xBF)
ACC_B = (0x3B, 0x82, 0xF6)

R = S - 1.0

def pixel(x, y):
    d_bg = sd_round_rect(x + 0.5, y + 0.5, S / 2, S / 2, S / 2, S / 2, 224)
    a_bg = cov(d_bg)
    if a_bg <= 0:
        return (0, 0, 0, 0)
    t = (y / R)
    col = mix(BG_TOP, BG_BOT, t)
    # 顶部细微高光
    if y < 140:
        col = mix(col, (255, 255, 255), 0.05 * (1 - y / 140))
    # 三张层叠卡片：底部最暗（远），顶部最亮（近）
    cards = [
        (640, 0.42),
        (508, 0.68),
        (376, 1.0),
    ]
    for cy, bright in cards:
        d = sd_round_rect(x + 0.5, y + 0.5, S / 2, cy, 286, 62, 34)
        a = cov(d)
        if a > 0:
            gt = clamp((x + (y - cy) * 0.6) / S + 0.18, 0.0, 1.0)
            card = mix(ACC_A, ACC_B, gt)
            # 卡片顶部高光条
            if y < cy - 30:
                card = mix(card, (255, 255, 255), 0.22 * bright)
            col = mix(col, card, a * bright)
    return (int(col[0]), int(col[1]), int(col[2]), int(255 * a_bg))

rows = []
for y in range(S):
    row = bytearray([0])
    for x in range(S):
        row += bytes(pixel(x, y))
    rows.append(bytes(row))
raw = b''.join(rows)

def chunk(tag, data):
    c = struct.pack('>I', len(data)) + tag + data
    return c + struct.pack('>I', zlib.crc32(tag + data) & 0xFFFFFFFF)

png = b'\x89PNG\r\n\x1a\n'
png += chunk(b'IHDR', struct.pack('>IIBBBBB', S, S, 8, 6, 0, 0, 0))
png += chunk(b'IDAT', zlib.compress(raw, 9))
png += chunk(b'IEND', b'')

out = 'icon-source.png'
with open(out, 'wb') as f:
    f.write(png)
print('WROTE', out, len(png), 'bytes')
