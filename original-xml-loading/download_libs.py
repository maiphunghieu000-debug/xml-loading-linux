import os
import re
import urllib.request
from concurrent.futures import ThreadPoolExecutor

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
LIBS_DIR = os.path.join(BASE_DIR, "dist", "libs")

FILES_TO_DOWNLOAD = [
    ("https://code.jquery.com/jquery-3.6.0.min.js", "jquery-3.6.0.min.js"),
    ("https://cdn.jsdelivr.net/npm/xlsx@0.18.5/dist/xlsx.full.min.js", "xlsx.full.min.js"),
    ("https://cdn.jsdelivr.net/npm/sortablejs@1.15.0/Sortable.min.js", "Sortable.min.js"),
    ("https://cdn.jsdelivr.net/npm/lucide@0.344.0/dist/umd/lucide.min.js", "lucide.min.js"),
    ("https://cdn.tailwindcss.com", "tailwind.js"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/plugins/css/pluginsCss.css", "luckysheet/plugins/css/pluginsCss.css"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/plugins/plugins.css", "luckysheet/plugins/plugins.css"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/css/luckysheet.css", "luckysheet/css/luckysheet.css"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/assets/iconfont/iconfont.css", "luckysheet/assets/iconfont/iconfont.css"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/assets/iconfont/iconfont.woff2", "luckysheet/assets/iconfont/iconfont.woff2"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/assets/iconfont/iconfont.woff", "luckysheet/assets/iconfont/iconfont.woff"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/assets/iconfont/iconfont.ttf", "luckysheet/assets/iconfont/iconfont.ttf"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/assets/iconfont/iconfont.eot", "luckysheet/assets/iconfont/iconfont.eot"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/assets/iconfont/iconfont.svg", "luckysheet/assets/iconfont/iconfont.svg"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/plugins/js/plugin.js", "luckysheet/plugins/js/plugin.js"),
    ("https://cdn.jsdelivr.net/npm/luckysheet/dist/luckysheet.umd.js", "luckysheet/luckysheet.umd.js"),
]

def download_file(item):
    url, rel_path = item
    dest_path = os.path.join(LIBS_DIR, *rel_path.split("/"))
    os.makedirs(os.path.dirname(dest_path), exist_ok=True)
    req = urllib.request.Request(
        url,
        headers={"User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)"}
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            data = resp.read()
        with open(dest_path, "wb") as f:
            f.write(data)
        print(f"[OK] {rel_path} ({len(data):,} bytes)")
        return True
    except Exception as e:
        print(f"[WARN] {rel_path}: {e}")
        return False

def main():
    print("Starting offline library downloads...")
    with ThreadPoolExecutor(max_workers=6) as pool:
        results = list(pool.map(download_file, FILES_TO_DOWNLOAD))
    print(f"Downloaded {sum(results)}/{len(FILES_TO_DOWNLOAD)} files.")

if __name__ == "__main__":
    main()

