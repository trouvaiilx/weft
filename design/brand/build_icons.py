"""Draws every icon file the app and its installers need, from the SVG files beside this script.

    python design/brand/build_icons.py

Needs Pillow, and Chrome or Edge to draw the SVG files. The results are committed, so building
Weft needs neither. Run it after changing an SVG, and look at the results.
"""

import io
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
ICONS = HERE.parents[1] / "apps" / "desktop" / "src-tauri" / "icons"
WINDOWS_SIZES = (16, 20, 24, 32, 40, 48, 64, 256)
LINUX_SIZES = (16, 24, 32, 48, 64, 128, 256, 512)
# icns entry for each size, as PNG.
ICNS_TYPES = {16: "icp4", 32: "icp5", 64: "icp6", 128: "ic07", 256: "ic08", 512: "ic09", 1024: "ic10"}


def browser() -> str:
    names = ("chrome", "google-chrome", "chromium", "msedge")
    folders = [os.environ.get(v, "") for v in ("PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA")]
    places = [
        *(shutil.which(name) for name in names),
        *(f"{f}/Google/Chrome/Application/chrome.exe" for f in folders),
        *(f"{f}/Microsoft/Edge/Application/msedge.exe" for f in folders),
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ]
    for place in places:
        if place and Path(place).is_file():
            return place
    sys.exit("Chrome or Edge is needed to draw the icons.")


def draw(pictures: list[tuple[str, int, int]]) -> list[Image.Image]:
    """Draws each (SVG name, width, height), all in one picture that is then cut up."""
    boxes, x = [], 0
    for _, width, height in pictures:
        boxes.append((x, 0, x + width, height))
        x += width
    tallest = max(height for _, _, height in pictures)
    images = "".join(
        f'<img src="{(HERE / f"{name}.svg").as_uri()}" width="{w}" height="{h}" '
        f'style="position:absolute;top:0;left:{box[0]}px">'
        for (name, w, h), box in zip(pictures, boxes)
    )
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        page, shot = Path(folder, "page.html"), Path(folder, "page.png")
        page.write_text(f'<!doctype html><body style="margin:0">{images}</body>', encoding="utf-8")
        subprocess.run(
            [browser(), "--headless=new", "--disable-gpu", "--hide-scrollbars", "--allow-file-access-from-files",
             "--force-device-scale-factor=1", "--default-background-color=00000000",
             f"--user-data-dir={folder}/profile", f"--window-size={max(x, 500)},{max(tallest, 200)}",
             f"--screenshot={shot}", page.as_uri()],
            check=True, capture_output=True, timeout=60,
        )
        with Image.open(shot) as whole:
            whole = whole.convert("RGBA")
    return [whole.crop(box) for box in boxes]


def png(image: Image.Image) -> bytes:
    data = io.BytesIO()
    image.save(data, "PNG", optimize=True)
    return data.getvalue()


def bitmap(image: Image.Image) -> bytes:
    """One icon layer as a bitmap with alpha, bottom row first, and the old 1-bit mask left empty."""
    side = image.width
    head = struct.pack("<IiiHHIIiiII", 40, side, side * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    pixels = image.transpose(Image.Transpose.FLIP_TOP_BOTTOM).tobytes("raw", "BGRA")
    return head + pixels + bytes((side + 31) // 32 * 4 * side)


def ico(images: list[Image.Image]) -> bytes:
    """Pillow scales one picture for every size; these are drawn for each. Windows expects
    bitmaps below 256 px, and Tauri shows the first layer in the window."""
    images = sorted(images, key=lambda image: image.width != 32)
    parts = [png(image) if image.width == 256 else bitmap(image) for image in images]
    head, body, at = struct.pack("<HHH", 0, 1, len(parts)), b"", 6 + 16 * len(parts)
    for image, part in zip(images, parts):
        side = image.width % 256
        head += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(part), at + len(body))
        body += part
    return head + body


def icns(images: list[Image.Image]) -> bytes:
    body = b""
    for image in images:
        part = png(image)
        body += ICNS_TYPES[image.width].encode() + struct.pack(">I", len(part) + 8) + part
    return b"icns" + struct.pack(">I", len(body) + 8) + body


def mac_icon(folder: Path) -> None:
    """The icon macOS 26 and later draws itself: white in light mode, graphite in dark. Apple's
    `actool` turns it into Assets.car when Weft is built on a Mac; older systems use icon.icns.
    It is flat: no glass, shine or shadow."""
    first, second = re.findall(r' d="([^"]+)"', (HERE / "symbol.svg").read_text(encoding="utf-8"))
    side, width = 1024, 706
    scale = width / 224  # The mark is 224 wide and its middle is at (128, 128.5).
    at = f"translate({side / 2 - 128 * scale:.2f} {side / 2 - 128.5 * scale:.2f}) scale({scale:.4f})"
    marks = {
        None: ("mark.svg", "#171717", "#0f766e"),
        "dark": ("mark-dark.svg", "#f7f7f7", "#2dd4bf"),
        "tinted": ("mark-mono.svg", "#ffffff", "#b3b3b3"),
    }
    (folder / "Assets").mkdir(parents=True, exist_ok=True)
    for name, one, two in marks.values():
        drawing = (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}" width="{side}" height="{side}">'
            f'<g transform="{at}"><path fill="{one}" d="{first}"/><path fill="{two}" d="{second}"/></g></svg>\n'
        )
        (folder / "Assets" / name).write_text(drawing, encoding="utf-8", newline="\n")
    solid = lambda grey: {"solid": f"srgb:{grey / 255:.5f},{grey / 255:.5f},{grey / 255:.5f},1.00000"}
    look = lambda appearance, value: {**({"appearance": appearance} if appearance else {}), "value": value}
    icon = {
        "fill-specializations": [look(None, solid(0xFA)), look("dark", solid(0x17))],
        "groups": [{
            "layers": [{
                "glass": False,
                "image-name-specializations": [look(key, name) for key, (name, _, _) in marks.items()],
                "name": "Mark",
            }],
            "name": "Mark",
            "shadow": {"kind": "none", "opacity": 0.5},
            "specular": False,
            "translucency": {"enabled": False, "value": 0.5},
        }],
        "supported-platforms": {"squares": ["macOS"]},
    }
    (folder / "icon.json").write_text(json.dumps(icon, indent=2) + "\n", encoding="utf-8", newline="\n")


def cut(name: str, size: int) -> str:
    """The drawing to use at a size: small ones have thicker strokes and wider gaps."""
    return f"{name}-16" if size <= 16 else f"{name}-small" if size < 48 else name


def main() -> None:
    mac = tuple(ICNS_TYPES)
    jobs = {
        "app-windows": [(cut("app", s), s, s) for s in WINDOWS_SIZES],
        "document-windows": [(cut("document", s), s, s) for s in WINDOWS_SIZES],
        "app-linux": [(cut("app", s), s, s) for s in LINUX_SIZES],
        "document-linux": [(cut("document", s), s, s) for s in LINUX_SIZES],
        "app-mac": [("app-macos", s, s) for s in mac],
        "document-mac": [(cut("document", s), s, s) for s in mac],
        "installer": [("installer-side", 164, 314), ("installer-header", 150, 57)],
    }
    drawn = iter(draw([picture for job in jobs.values() for picture in job]))
    sets = {name: [next(drawn) for _ in job] for name, job in jobs.items()}

    (ICONS / "document").mkdir(parents=True, exist_ok=True)
    (ICONS / "installer").mkdir(exist_ok=True)
    (ICONS / "icon.ico").write_bytes(ico(sets["app-windows"]))
    (ICONS / "document.ico").write_bytes(ico(sets["document-windows"]))
    mac_icon(ICONS / "Weft.icon")
    (ICONS / "icon.icns").write_bytes(icns(sets["app-mac"]))
    (ICONS / "document.icns").write_bytes(icns(sets["document-mac"]))
    for size, app, document in zip(LINUX_SIZES, sets["app-linux"], sets["document-linux"]):
        (ICONS / f"{size}x{size}.png").write_bytes(png(app))
        (ICONS / "document" / f"{size}x{size}.png").write_bytes(png(document))
    for name, image in zip(("side", "header"), sets["installer"]):
        image.convert("RGB").save(ICONS / "installer" / f"{name}.bmp")


if __name__ == "__main__":
    main()
