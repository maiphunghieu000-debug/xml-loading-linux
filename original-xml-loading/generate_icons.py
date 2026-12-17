import os
import struct
import zlib

ICONS_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "src-tauri", "icons")
os.makedirs(ICONS_DIR, exist_ok=True)

def render_icon_rgba(size):
    """Render an RGBA icon with rounded blue background and white spreadsheet/XML symbol."""
    pixels = bytearray(size * size * 4)
    radius = size * 0.22
    pad = int(size * 0.12)

    for y in range(size):
        for x in range(size):
            idx = (y * size + x) * 4

            # Rounded rectangle check
            in_rect = (pad <= x < size - pad) and (pad <= y < size - pad)
            if not in_rect:
                pixels[idx:idx+4] = b"\x00\x00\x00\x00"
                continue

            # Corner rounding
            cx = min(max(x, pad + radius), size - pad - radius - 1)
            cy = min(max(y, pad + radius), size - pad - radius - 1)
            dist = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
            if dist > radius:
                pixels[idx:idx+4] = b"\x00\x00\x00\x00"
                continue

            # Blue gradient (#2563EB to #1D4ED8)
            t = (x + y) / (2.0 * size)
            r = int(37 * (1 - t) + 29 * t)
            g = int(99 * (1 - t) + 78 * t)
            b = int(235 * (1 - t) + 216 * t)

            # Inner spreadsheet grid symbol (white)
            nx = (x - pad) / float(size - 2 * pad)
            ny = (y - pad) / float(size - 2 * pad)

            is_doc_border = (0.20 <= nx <= 0.80 and 0.16 <= ny <= 0.84) and (
                nx < 0.27 or nx > 0.73 or ny < 0.26 or ny > 0.77
            )
            is_grid_h1 = (0.25 <= nx <= 0.75) and (0.42 <= ny <= 0.48)
            is_grid_h2 = (0.25 <= nx <= 0.75) and (0.60 <= ny <= 0.66)
            is_grid_v = (0.46 <= nx <= 0.52) and (0.25 <= ny <= 0.78)

            if is_doc_border or is_grid_h1 or is_grid_h2 or is_grid_v:
                r, g, b = 255, 255, 255

            pixels[idx] = r
            pixels[idx + 1] = g
            pixels[idx + 2] = b
            pixels[idx + 3] = 255

    return bytes(pixels)

def make_png_bytes(width, height, rgba_bytes):
    def chunk(chunk_type, data):
        c = chunk_type + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)

    raw_rows = bytearray()
    stride = width * 4
    for y in range(height):
        raw_rows.append(0)  # Filter type 0 (None)
        raw_rows.extend(rgba_bytes[y * stride:(y + 1) * stride])

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)  # 8-bit RGBA
    idat = zlib.compress(bytes(raw_rows), 9)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", idat)
        + chunk(b"IEND", b"")
    )

def make_ico_bytes(png_32, png_256):
    # ICO header: Reserved(0), Type(1=ICO), Count(2)
    header = struct.pack("<HHH", 0, 1, 2)
    offset1 = 6 + 16 * 2
    offset2 = offset1 + len(png_32)
    entry1 = struct.pack("<BBBBHHII", 32, 32, 0, 0, 1, 32, len(png_32), offset1)
    entry2 = struct.pack("<BBBBHHII", 0, 0, 0, 0, 1, 32, len(png_256), offset2)  # 0 means 256
    return header + entry1 + entry2 + png_32 + png_256

def main():
    png32 = make_png_bytes(32, 32, render_icon_rgba(32))
    png128 = make_png_bytes(128, 128, render_icon_rgba(128))
    png256 = make_png_bytes(256, 256, render_icon_rgba(256))
    ico = make_ico_bytes(png32, png256)

    files = {
        "32x32.png": png32,
        "128x128.png": png128,
        "128x128@2x.png": png256,
        "icon.png": png256,
        "icon.ico": ico,
    }
    for name, content in files.items():
        path = os.path.join(ICONS_DIR, name)
        with open(path, "wb") as f:
            f.write(content)
        print(f"[OK] Generated src-tauri/icons/{name} ({len(content):,} bytes)")

if __name__ == "__main__":
    main()

