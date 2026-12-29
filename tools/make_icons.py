"""Generate original, game-themed application icons (no game art is used).

Run:  python tools/make_icons.py
Creates icons/icon.ico, icon.png, 32x32.png, 128x128.png, 128x128@2x.png in
apps/dl1-ui, apps/dl2-ui and apps/beast-ui, and copies them into the matching
Tauri app crates (crates/dl-app-dl1/icons, ...).
"""
from __future__ import annotations

import math
import os
import shutil

from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

THEMES = {
    "dl1": {
        "ui": "dl1-ui",
        "crate": "dl-app-dl1",
        "top": (255, 170, 40),
        "bottom": (150, 38, 10),
        "bg": (18, 15, 13),
        "accent": (255, 190, 80),
        "label": "DL1",
        "sub": "SAVE EDITOR",
    },
    "dl2": {
        "ui": "dl2-ui",
        "crate": "dl-app-dl2",
        "top": (250, 204, 21),
        "bottom": (8, 145, 178),
        "bg": (15, 20, 24),
        "accent": (250, 204, 21),
        "label": "DL2",
        "sub": "SAVE EDITOR",
    },
    "beast": {
        "ui": "beast-ui",
        "crate": "dl-app-beast",
        "top": (132, 204, 22),
        "bottom": (180, 83, 9),
        "bg": (10, 15, 12),
        "accent": (217, 119, 6),
        "label": "BEAST",
        "sub": "SAVE EDITOR",
    },
}


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def font(size, bold=True):
    candidates = [
        r"C:\Windows\Fonts\segoeuib.ttf" if bold else r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arialbd.ttf" if bold else r"C:\Windows\Fonts\arial.ttf",
    ]
    for c in candidates:
        if os.path.exists(c):
            return ImageFont.truetype(c, size)
    return ImageFont.load_default()


def make_icon(theme):
    size = 512
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # rounded background
    d.rounded_rectangle([8, 8, size - 8, size - 8], radius=96, fill=theme["bg"] + (255,))
    # sun / horizon gradient disc
    for y in range(150, 362):
        t = (y - 150) / 212.0
        c = lerp(theme["top"], theme["bottom"], t)
        d.line([(90, y), (size - 90, y)], fill=c + (255,))
    # mask disc corners with background colour outside a circle
    mask = Image.new("L", (size, size), 0)
    md = ImageDraw.Draw(mask)
    md.ellipse([96, 150, size - 96, 362], fill=255)
    bg_layer = Image.new("RGBA", (size, size), theme["bg"] + (255,))
    img.paste(bg_layer, (0, 0), Image.eval(mask, lambda v: 255 - v))
    d = ImageDraw.Draw(img)
    d.ellipse([96, 150, size - 96, 362], outline=theme["accent"] + (255,), width=6)
    # skyline silhouette
    base_y = 362
    buildings = [(110, 70, 44), (190, 110, 36), (262, 54, 50), (318, 128, 40), (372, 84, 42)]
    for x, h, w in buildings:
        d.rectangle([x, base_y - h, x + w, base_y + 6], fill=(10, 10, 10, 255))
        for wy in range(base_y - h + 14, base_y - 8, 22):
            for wx in range(x + 8, x + w - 8, 14):
                d.rectangle([wx, wy, wx + 6, wy + 10], fill=theme["accent"] + (180,))
    # ground line
    d.rectangle([90, 362, size - 90, 372], fill=(10, 10, 10, 255))
    # label
    label = theme["label"]
    fsize = 116 if len(label) <= 3 else 78
    f = font(fsize)
    bbox = d.textbbox((0, 0), label, font=f)
    tw, th = bbox[2] - bbox[0], bbox[3] - bbox[1]
    d.text(((size - tw) / 2 - bbox[0], 398 - th / 2 - bbox[1]), label, font=f, fill=(245, 245, 245, 255))
    # sub label
    f2 = font(26, bold=False)
    sub = theme["sub"]
    bbox2 = d.textbbox((0, 0), sub, font=f2)
    sw = bbox2[2] - bbox2[0]
    d.text(((size - sw) / 2 - bbox2[0], 468 - bbox2[1]), sub, font=f2, fill=theme["accent"] + (255,))
    return img


def main():
    for key, theme in THEMES.items():
        icon = make_icon(theme)
        ui_dir = os.path.join(ROOT, "apps", theme["ui"], "icons")
        crate_dir = os.path.join(ROOT, "crates", theme["crate"], "icons")
        for d in (ui_dir, crate_dir):
            os.makedirs(d, exist_ok=True)
        icon.resize((512, 512), Image.LANCZOS).save(os.path.join(ui_dir, "icon.png"))
        icon.resize((256, 256), Image.LANCZOS).save(os.path.join(ui_dir, "128x128@2x.png"))
        icon.resize((128, 128), Image.LANCZOS).save(os.path.join(ui_dir, "128x128.png"))
        icon.resize((32, 32), Image.LANCZOS).save(os.path.join(ui_dir, "32x32.png"))
        icon.save(os.path.join(ui_dir, "icon.ico"), sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
        for name in ("icon.ico", "icon.png", "128x128@2x.png", "128x128.png", "32x32.png"):
            shutil.copyfile(os.path.join(ui_dir, name), os.path.join(crate_dir, name))
        print("icons:", key, "->", ui_dir)


if __name__ == "__main__":
    main()
