"""Writes the files of this directory, with Pillow 12.1: python3 -I make.py DIR.

It prints what Pillow itself reads of the JPEGs, which the tests expect.
"""

import io
import struct
import sys
from pathlib import Path

from PIL import Image

OUT = Path(sys.argv[1])

# Three by two, every pixel another colour, so that a turn is told from another.
RGB = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0), (0, 255, 255), (255, 0, 255)]


def image(mode, pixels, size=(3, 2)):
    made = Image.new(mode, size)
    made.putdata(pixels)
    return made


def save(name, made, **how):
    made.save(OUT / name, **how)


save("rgb.png", image("RGB", RGB))
save("grey.png", image("L", [0, 50, 100, 150, 200, 250]))
save("grey-alpha.png", image("LA", [(10 * i, 40 * i) for i in range(6)]))
save("rgba.png", image("RGBA", [c + (50 * i,) for i, c in enumerate(RGB)]))
palette = image("P", [0, 1, 2, 3, 4, 5])
palette.putpalette([part for colour in RGB for part in colour])
save("palette.png", palette, transparency=2)
save("sixteen.png", image("I;16", [0, 0x1234, 0x8000, 0xABCD, 0xFF00, 0xFFFF]))
save("grey-clear.png", image("L", [0, 50, 100, 150, 200, 250]), transparency=100)


def chunk(kind, data):
    import zlib

    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def interlaced():
    """Pillow writes no interlaced PNG: the seven passes of 3 by 2, by hand."""
    import zlib

    passes = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]
    raw = b""
    for x0, y0, dx, dy in passes:
        for y in range(y0, 2, dy):
            row = [RGB[y * 3 + x] for x in range(x0, 3, dx)]
            if row:
                raw += b"\0" + bytes(part for colour in row for part in colour)
    head = struct.pack(">IIBBBBB", 3, 2, 8, 2, 0, 0, 1)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
    assert list(Image.open(io.BytesIO(data)).getdata()) == RGB
    (OUT / "interlaced.png").write_bytes(data)


interlaced()

save("plain.gif", image("RGB", RGB))


def offset_gif():
    """The frame of 3 by 2 at (1, 1) of a screen of 5 by 4, its first pixel
    transparent; a second frame of one colour follows."""
    first = image("P", [0, 1, 2, 3, 4, 5])
    first.putpalette([part for colour in RGB for part in colour])
    second = Image.new("P", (3, 2), 1)
    second.putpalette([part for colour in RGB for part in colour])
    held = io.BytesIO()
    first.save(held, "GIF", save_all=True, append_images=[second], transparency=0, optimize=False)
    data = bytearray(held.getvalue())
    data[6:10] = struct.pack("<HH", 5, 4)
    at = data.index(b"\x2c\0\0\0\0\x03\0\x02\0")
    data[at + 1 : at + 5] = struct.pack("<HH", 1, 1)
    (OUT / "offset.gif").write_bytes(data)


offset_gif()


def interlaced_gif():
    made = Image.new("P", (2, 16))
    made.putpalette([part for row in range(16) for part in (row * 16, 0, 255 - row * 16)])
    made.putdata([row for row in range(16) for _ in range(2)])
    save("interlaced.gif", made, interlace=True, optimize=False)


interlaced_gif()

# Lossy files are of flat blocks, so that what is read is what was written.
BLOCKS = [(200, 30, 40), (30, 180, 60), (40, 50, 210), (220, 210, 30)]


def blocks(mode="RGB", colours=BLOCKS):
    made = Image.new(mode, (32, 8))
    for i, colour in enumerate(colours):
        made.paste(colour, (8 * i, 0, 8 * i + 8, 8))
    return made


def read(name):
    made = Image.open(OUT / name)
    rgb = made.convert("RGB")
    print(name, made.mode, [rgb.getpixel((8 * i + 4, 4)) for i in range(4)])


save("colour.jpg", blocks(), quality=95, subsampling=0)
save("subsampled.jpg", blocks(), quality=95, subsampling=2)
save("progressive.jpg", blocks(), quality=95, progressive=True)
save("grey.jpg", blocks("L", [20, 90, 160, 230]), quality=95)
inks = [(255, 0, 0, 0), (0, 255, 0, 0), (0, 0, 255, 40), (20, 40, 60, 128)]
save("cmyk.jpg", blocks("CMYK", inks), quality=100, subsampling=0)
save("cmyk-progressive.jpg", blocks("CMYK", inks), quality=100, progressive=True)
# The same data said to be YCCK by the transform of the Adobe segment.
data = bytearray((OUT / "cmyk.jpg").read_bytes())
at = data.index(b"\xff\xee\x00\x0eAdobe")
assert data[at + 15] == 0
data[at + 15] = 2
(OUT / "ycck.jpg").write_bytes(data)
for name in ["colour.jpg", "subsampled.jpg", "progressive.jpg", "grey.jpg", "cmyk.jpg", "cmyk-progressive.jpg", "ycck.jpg"]:
    read(name)

save("lossless.webp", image("RGB", RGB), lossless=True)
save("lossless-alpha.webp", image("RGBA", [c + (50 * i + 5,) for i, c in enumerate(RGB)]), lossless=True, exact=True)
save("lossy.webp", blocks(), quality=100)
save("lossy-alpha.webp", blocks("RGBA", [c + (a,) for c, a in zip(BLOCKS, [255, 128, 0, 60])]), quality=100, exact=True)
for name in ["lossy.webp", "lossy-alpha.webp"]:
    read(name)


def riff_chunk(kind, data):
    return kind + struct.pack("<I", len(data)) + data + b"\0" * (len(data) % 2)


def offset_webp(name, alpha_flag):
    """An animation of 6 by 4 whose first frame, 3 by 2, is at (2, 2)."""

    def u24(value):
        return struct.pack("<I", value)[:3]

    def frame(made, x, y):
        held = io.BytesIO()
        made.save(held, "WEBP", lossless=True)
        picture = held.getvalue()[12:]
        head = u24(x // 2) + u24(y // 2) + u24(made.width - 1) + u24(made.height - 1) + u24(100) + b"\x02"
        return riff_chunk(b"ANMF", head + picture)

    flags = 0x02 | (0x10 if alpha_flag else 0)
    body = b"WEBP" + riff_chunk(b"VP8X", bytes([flags, 0, 0, 0]) + u24(5) + u24(3))
    # A background that is not transparent, which is not drawn.
    body += riff_chunk(b"ANIM", b"\xff\xff\xff\xff\0\0")
    body += frame(image("RGB", RGB), 2, 2)
    body += frame(Image.new("RGB", (6, 4), (9, 9, 9)), 0, 0)
    (OUT / name).write_bytes(b"RIFF" + struct.pack("<I", len(body)) + body)


offset_webp("offset.webp", False)
offset_webp("offset-alpha.webp", True)

# With all that may come beside a picture, as programs write them.
about = dict(icc_profile=b"not read " * 3, exif=b"Exif\0\0MM\0*\0\0\0\x08\0\0\0\0\0\0", xmp=b"<x:xmpmeta/>")
alphas = blocks("RGBA", [c + (a,) for c, a in zip(BLOCKS, [255, 128, 0, 60])])
save("about-lossy.webp", alphas, quality=100, **about)
save("about-lossless.webp", alphas, lossless=True, **about)
for name, how in [("about-moving-lossy.webp", dict(quality=100)), ("about-moving-lossless.webp", dict(lossless=True))]:
    save(name, alphas, save_all=True, append_images=[blocks("RGBA", [c + (99,) for c in BLOCKS])], **how, **about)
