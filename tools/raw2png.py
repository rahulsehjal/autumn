"""Turns the pictures that the examples `states` and `film` write into PNG files, on
a ground of one tone:     python tools/raw2png.py <light|dark> <file.raw>...

Such a file has the width, the height and the place on the screen, and then blue,
green, red and opacity of every point, with the colours already multiplied."""
import struct, sys, zlib
from pathlib import Path


def part(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


ground = {"light": 0xF4, "dark": 0x12}[sys.argv[1]]
for f in map(Path, sys.argv[2:]):
    raw = f.read_bytes()
    w, h = struct.unpack("<2i", raw[:8])
    p, out = raw[16:], bytearray()
    for y in range(h):
        out.append(0)
        for i in range(y * w * 4, (y + 1) * w * 4, 4):
            b, g, r, a = p[i:i + 4]
            rest = ground * (255 - a) // 255
            out += bytes(min(255, c + rest) for c in (r, g, b))
    f.with_suffix(".png").write_bytes(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">2I5B", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(bytes(out))) + part(b"IEND", b""))
