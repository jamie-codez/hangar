#!/usr/bin/env python3
"""Writes the Hangar brand: the SVG masters, every PNG and .ico the apps use.

    python3 brand/generate.py

Needs macOS (Google Chrome renders the SVGs, sips scales the PNGs). The art
lives in brand/hangar/hangar-app-icon.svg and brand/hangar/hangar-favicon.svg;
everything else is derived from them here.
"""
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
BRAND = ROOT / "brand"
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
INK = "#0F1419"
CHALK = "#F6F2EA"
GOLD = "#E0B420"

APP_SVG = (BRAND / "hangar" / "hangar-app-icon.svg").read_text()
FAV_SVG = (BRAND / "hangar" / "hangar-favicon.svg").read_text()


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def render(svg_text, width, height, out, transparent=True):
    """Render an SVG with Chrome at width x height into out (PNG)."""
    with tempfile.TemporaryDirectory() as tmp:
        src = pathlib.Path(tmp) / "art.svg"
        src.write_text(svg_text)
        args = [CHROME, "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars"]
        if transparent:
            args.append("--default-background-color=00000000")
        args += [f"--window-size={width},{height}", f"--screenshot={out}", f"file://{src}"]
        subprocess.run(args, timeout=120, check=True, capture_output=True)


def scale(src, px, out):
    shutil.copy(src, out)
    subprocess.run(["sips", "-z", str(px), str(px), str(out)], check=True, capture_output=True)


def ico(pngs, out):
    """A Windows .ico made of PNG entries (Vista and later read them)."""
    blobs = [(px, p.read_bytes()) for px, p in pngs]
    header = struct.pack("<HHH", 0, 1, len(blobs))
    offset = 6 + 16 * len(blobs)
    entries = b""
    for px, data in blobs:
        dim = 0 if px >= 256 else px
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    out.write_bytes(header + entries + b"".join(d for _, d in blobs))


def main():
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="hangar-brand-"))
    try:
        # --- macOS / Linux app icon: the rounded tile with its 100px margin ---
        write(BRAND / "icon" / "hangar-app-icon.svg", APP_SVG)
        master = tmp / "app-1024.png"
        render(APP_SVG, 1024, 1024, master)
        sizes = {}
        for px in (16, 32, 64, 128, 256, 512, 1024):
            out = BRAND / "icon" / "png" / f"hangar-app-icon-{px}.png"
            out.parent.mkdir(parents=True, exist_ok=True)
            scale(master, px, out)
            sizes[px] = out

        # --- Windows: the tile fills the square, the mark drawn larger ---
        body = re.search(r"<!-- macOS-style.*?-->\s*(.*)</svg>", APP_SVG, re.S).group(1)
        defs = re.search(r"<defs>.*?</defs>", APP_SVG, re.S).group(0)
        factor = 1024 / 824
        offset = -100 * factor
        win = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">\n'
               f'  <title>Hangar app icon, Windows</title>\n  {defs}\n'
               f'  <g transform="translate({offset:.2f} {offset:.2f}) scale({factor:.4f})">\n{body}  </g>\n</svg>\n')
        write(BRAND / "icon" / "hangar-app-icon-windows.svg", win)
        win_master = tmp / "win-1024.png"
        render(win, 1024, 1024, win_master)
        win_pngs = []
        for px in (16, 20, 24, 32, 40, 48, 64, 256):
            out = BRAND / "icon" / "windows" / f"hangar-{px}.png"
            out.parent.mkdir(parents=True, exist_ok=True)
            scale(win_master, px, out)
            win_pngs.append((px, out))
        ico(win_pngs, BRAND / "icon" / "windows" / "hangar.ico")

        # --- the menu bar: a template image (black, transparent elsewhere) ---
        menubar = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 44 36" width="44" height="36">'
                   '<path d="M11 31 V18 A11 11 0 0 1 33 18 V31 Z" fill="none" stroke="#000" stroke-width="3.4"/>'
                   '<rect x="15" y="20" width="14" height="2.6" rx="1.3" fill="#000"/>'
                   '<rect x="16.5" y="24.2" width="11" height="2.6" rx="1.3" fill="#000"/>'
                   '<rect x="18" y="28.2" width="8" height="2.2" rx="1.1" fill="#000"/></svg>')
        render(menubar, 44, 36, BRAND / "icon" / "png" / "hangar-menubar-template@2x.png")

        # --- logo family: favicon, and a horizontal lockup for the README ---
        write(BRAND / "logo" / "hangar-favicon.svg", FAV_SVG)
        for name, ink in (("light", INK), ("dark", CHALK)):
            mark = re.search(r"<path .*?/>\s*<path .*?/>\s*(<rect .*?/>\s*){3}", FAV_SVG, re.S)
            inner = mark.group(0) if mark else ""
            lockup = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 120" width="420" height="120">'
                      f'<title>Hangar</title>'
                      f'<g transform="translate(14 14) scale(2.6)">{inner}</g>'
                      f'<text x="112" y="82" font-family="-apple-system, Helvetica, Arial, sans-serif" '
                      f'font-size="64" font-weight="700" letter-spacing="-1" fill="{ink}">Hangar</text></svg>')
            write(BRAND / "logo" / f"hangar-horizontal-{name}.svg", lockup)

        # --- remove the Hangar artwork this replaces (git keeps it) ---
        for stale in list((BRAND / "icon").glob("kiri-*")) + list((BRAND / "icon" / "png").glob("kiri-*")) \
                + list((BRAND / "icon" / "windows").glob("hangar*")) + list((BRAND / "logo").glob("kiri-*")):
            stale.unlink()
        shutil.rmtree(BRAND / "docstack", ignore_errors=True)
        print("wrote", len(sizes), "app sizes,", len(win_pngs), "windows sizes, menubar, logo family")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
