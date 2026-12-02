# branding

Veer's logo: a blue core inside an open grey ring and an open green ring. It's the earlier engine's logo in Veer's colours: the core takes the accent blue, the outer ring the design's green.

| File | Used for |
| --- | --- |
| `logo.svg` | The source drawing; the front page shows it. |
| `logo-256.png` | The window's corner and the taskbar (`LOGO_PNG` in `crates/app/src/branding.rs`). |
| `logo.ico` | The program file's icon (built in by `crates/app/build.rs` on Windows) and the installer's (`installer/setup.iss`). Holds 16 to 256 pixels. |

**After changing the logo,** make the other two again from the SVG:

```sh
rsvg-convert -w 1024 -h 1024 -b none logo.svg -o logo-1024.png
```

```python
from PIL import Image
im = Image.open("logo-1024.png").convert("RGBA")
im.resize((256, 256), Image.LANCZOS).save("logo-256.png", optimize=True)
im.save("logo.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
```
