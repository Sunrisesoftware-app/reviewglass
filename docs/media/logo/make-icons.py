"""Renders the ReviewGlass mark into every icon the app and its installer use.

    python docs/media/logo/make-icons.py        (from the repository root; needs Pillow and pnpm)

Sources, both in this folder:
  reviewglass-mark.svg        the mark: the page, the glass over it, the glass's tab
  reviewglass-mark-small.svg  the same glass alone, for 16-32 px (tray, title bars)

Writes src-tauri/icons/* (through `tauri icon`), then replaces what needs the small mark:
icon.ico (32 px first, since Tauri takes the ICO's first entry as the window and tray
icon; 16-32 px from the small mark, 48 px and up from the full one), 32x32.png, and
static/favicon.png. Last, the NSIS installer's two pictures in src-tauri/windows/.
"""
import io, shutil, struct, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parents[3]
here = Path(__file__).resolve().parent
icons = root / "src-tauri" / "icons"
GROUND, PAPER, AMBER = "#1c1c1b", "#fcfcfb", "#ffc800"


def tauri_icon(svg: Path, out: Path | None, sizes: str | None = None) -> None:
    cmd = ["pnpm", "tauri", "icon", str(svg)]
    if out:
        cmd += ["-o", str(out)]
    if sizes:
        cmd += ["--png", sizes]
    subprocess.run(cmd, cwd=root, check=True, shell=(sys.platform == "win32"), capture_output=True)


def ico(small: Path, full: Path, out: Path) -> None:
    order = [(32, small), (16, small), (24, small), (48, full), (64, full), (256, full)]
    blobs = []
    for size, src in order:
        im = Image.open(src / f"{size}x{size}.png").convert("RGBA")
        if size == 256:  # the one entry the ICO format lets be a PNG
            b = io.BytesIO()
            im.save(b, "PNG", optimize=True)
            blobs.append((size, b.getvalue()))
            continue
        px = im.tobytes("raw", "BGRA")
        xor = b"".join(px[y * size * 4:(y + 1) * size * 4] for y in range(size - 1, -1, -1))
        stride = ((size + 31) // 32) * 4
        mask = b""
        for y in range(size - 1, -1, -1):
            bits = bytearray(stride)
            for x in range(size):
                if im.getpixel((x, y))[3] == 0:
                    bits[x // 8] |= 0x80 >> (x % 8)
            mask += bytes(bits)
        header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, len(xor) + len(mask), 0, 0, 0, 0)
        blobs.append((size, header + xor + mask))
    offset = 6 + 16 * len(blobs)
    entries = b""
    for size, data in blobs:
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    out.write_bytes(struct.pack("<HHH", 0, 1, len(blobs)) + entries + b"".join(d for _, d in blobs))


def installer_pictures(full: Path) -> None:
    """NSIS wants 24-bit BMPs: a 150x57 header and a 164x314 sidebar."""
    win = root / "src-tauri" / "windows"
    bold = ImageFont.truetype("C:/Windows/Fonts/segoeuib.ttf", 21)
    plain = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 13)

    side = Image.new("RGB", (164, 314), GROUND)
    mark = Image.open(full / "128x128.png").convert("RGBA").resize((112, 112), Image.LANCZOS)
    side.paste(mark, (26, 40), mark)
    d = ImageDraw.Draw(side)
    d.text((18, 172), "Review", font=bold, fill=PAPER)
    d.text((18 + d.textlength("Review", font=bold), 172), "Glass", font=bold, fill=AMBER)
    d.text((18, 206), "A magnifier and live", font=plain, fill="#c9c8c2")
    d.text((18, 224), "diff for Claude Code", font=plain, fill="#c9c8c2")
    side.save(win / "installer-sidebar.bmp")

    head = Image.new("RGB", (150, 57), "#ffffff")
    mark = Image.open(full / "48x48.png").convert("RGBA")
    head.paste(mark, (150 - 48 - 6, 4), mark)
    head.save(win / "installer-header.bmp")


with tempfile.TemporaryDirectory() as tmp:
    full, small = Path(tmp) / "full", Path(tmp) / "small"
    sizes = "16,24,32,48,64,128,256"
    tauri_icon(here / "reviewglass-mark.svg", full, sizes)
    tauri_icon(here / "reviewglass-mark-small.svg", small, sizes)
    tauri_icon(here / "reviewglass-mark.svg", None)
    for extra in ("android", "ios"):  # tauri icon also writes mobile sets; this is a Windows app
        shutil.rmtree(icons / extra, ignore_errors=True)
    (icons / "64x64.png").unlink(missing_ok=True)
    ico(small, full, icons / "icon.ico")
    shutil.copy(small / "32x32.png", icons / "32x32.png")
    shutil.copy(full / "128x128.png", root / "static" / "favicon.png")
    installer_pictures(full)
print("icons written")
