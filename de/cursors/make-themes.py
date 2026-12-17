#!/usr/bin/env python3
"""Writes copies of an Xcursor theme with a bell or a red Wi-Fi badge on each cursor.

Usage: make-themes.py THEME_DIR [OUT_DIR], which writes NAME-warning and NAME-error to ~/.icons.
"""
import shutil
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

IMAGE = 0xFFFD0002
WHITE, ORANGE, RED = (255, 255, 255), (229, 145, 20), (214, 48, 49)
# Fractions of the cursor size. The canvas grows so that the badge hides less of the cursor.
BADGE, MARGIN = 0.5, 0.2


def draw_bell(draw):
    draw.ellipse((116, 46, 140, 70), fill=WHITE)
    draw.pieslice((78, 58, 178, 158), 180, 360, fill=WHITE)
    body = [(78, 108), (178, 108), (182, 150), (198, 172), (58, 172), (74, 150)]
    draw.polygon(body, fill=WHITE)
    draw.pieslice((106, 160, 150, 204), 0, 180, fill=WHITE)


# No slash through it: at 16 pixels that leaves neither the sign nor the slash readable.
def draw_wifi(draw):
    for r in (132, 80):
        draw.arc((128 - r, 190 - r, 128 + r, 190 + r), 225, 315, fill=WHITE, width=28)
    draw.ellipse((108, 160, 148, 200), fill=WHITE)


BADGES = {"warning": (ORANGE, draw_bell), "error": (RED, draw_wifi)}


def make_badge(alert):
    color, draw_icon = BADGES[alert]
    badge = Image.new("RGBA", (256, 256))
    draw = ImageDraw.Draw(badge)
    draw.ellipse((4, 4, 252, 252), fill=WHITE)
    draw.ellipse((18, 18, 238, 238), fill=color)
    draw_icon(draw)
    return badge


def premultiplied_bgra(image):
    pixels = np.asarray(image).astype(np.uint16)
    alpha = pixels[..., 3:]
    return np.concatenate([pixels[..., 2::-1] * alpha // 255, alpha], axis=2)


def add_badge(pixels, width, height, badge):
    """`pixels` are premultiplied BGRA, as Xcursor stores them."""
    side = max(width, height)
    size, grow = round(side * BADGE), round(side * MARGIN)
    canvas = np.zeros((height + grow, width + grow, 4), np.uint16)
    canvas[:height, :width] = np.frombuffer(pixels, np.uint8).reshape(height, width, 4)
    top = premultiplied_bgra(badge.resize((size, size), Image.LANCZOS))
    corner = canvas[-size:, -size:]
    corner[:] = top + corner * (255 - top[..., 3:]) // 255
    return canvas.astype(np.uint8).tobytes(), width + grow, height + grow


def badge_cursor(data, badge):
    """Returns the Xcursor file with only its images, each with the badge."""
    if data[:4] != b"Xcur":
        raise ValueError("not an Xcursor file")
    header, _, count = struct.unpack_from("<III", data, 4)
    entries = [struct.unpack_from("<III", data, header + 12 * i) for i in range(count)]
    images = [entry for entry in entries if entry[0] == IMAGE]
    start = header + 12 * len(images)
    contents, chunks = b"", []
    for kind, size, position in images:
        head = data[position:position + struct.unpack_from("<I", data, position)[0]]
        width, height = struct.unpack_from("<II", head, 16)
        pixels = data[position + len(head):][:width * height * 4]
        pixels, width, height = add_badge(pixels, width, height, badge)
        contents += struct.pack("<III", kind, size, start)
        chunks += [head[:16], struct.pack("<II", width, height), head[24:], pixels]
        start += len(head) + len(pixels)
    return b"".join([data[:12], struct.pack("<I", len(images)), data[16:header], contents, *chunks])


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    source = Path(sys.argv[1]).resolve()
    out = Path(sys.argv[2]) if len(sys.argv) == 3 else Path.home() / ".icons"
    for alert in BADGES:
        theme = out / f"{source.name}-{alert}"
        if theme.exists():
            shutil.rmtree(theme)
        shutil.copytree(source / "cursors", theme / "cursors", symlinks=True)
        (theme / "index.theme").write_text(f"[Icon Theme]\nName={theme.name}\n")
        badge = make_badge(alert)
        for cursor in (theme / "cursors").iterdir():
            if not cursor.is_symlink():
                cursor.write_bytes(badge_cursor(cursor.read_bytes(), badge))
        print(theme)


if __name__ == "__main__":
    main()
