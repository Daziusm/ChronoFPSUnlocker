import hashlib
import html
import io
import pathlib

from PIL import Image
from playwright.sync_api import sync_playwright

REPO = "https://github.com/Daziusm/NimbusFPSUnlocker"
INTRO = "fps unlocker: nimbus without the 60 fps limit"
CHART = "FPS at each limit: 60 at 60, 120 at 120, 144 at 144, 165 at 165, 239 at 240, and without a limit it is up to your PC"

here = pathlib.Path(__file__).parent
shots = {}
with sync_playwright() as p:
    browser = p.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width": 846, "height": 900}, device_scale_factor=2)
    for theme in ("light", "dark"):
        page.goto((here / "layout.html").as_uri() + f"?{theme}")
        page.wait_for_selector("body[data-ready]")
        for part in ("head", "strip"):
            data = page.locator(f"#{part}").screenshot()
            shots[theme, part] = Image.open(io.BytesIO(data)).convert("RGB")
    links = page.evaluate("""[...document.querySelectorAll('[data-href]')].map(e => {
        const r = e.getBoundingClientRect();
        return [r.x, r.y, r.right, r.bottom].map(v => Math.round(v * 2)).concat(e.dataset.href, e.dataset.alt)
    })""")
    browser.close()

for old in [*here.glob("light-*.png"), *here.glob("dark-*.png")]:
    old.unlink()


PAGE = (13, 17, 23)  # GitHub's dark background, also --page in layout.html


def see_through(color):
    """The most transparent color that still looks like `color` on PAGE."""
    alpha = max((c - p) / (255 - p) if c > p else (p - c) / p for c, p in zip(color, PAGE))
    if alpha == 0:
        return (0, 0, 0, 0)
    return (*(min(255, max(0, round(p + (c - p) / alpha))) for c, p in zip(color, PAGE)), round(alpha * 255))


def save(image, theme, name):
    # GitHub caches images by URL, so a changed picture needs a new name
    digest = hashlib.sha1(repr(image.size).encode() + image.tobytes()).hexdigest()[:8]
    file = f"{theme}-{name}-{digest}.png"
    if theme == "dark":
        # transparent, so it also fits GitHub's dimmed theme
        colors = {color: see_through(color) for _, color in image.getcolors(1 << 24)}
        clear = Image.new("RGBA", image.size)
        pixels = image.tobytes()
        clear.putdata([colors[rgb] for rgb in zip(pixels[::3], pixels[1::3], pixels[2::3])])
        clear.save(here / file, optimize=True)
    else:
        image.quantize(256, dither=Image.Dither.NONE).save(here / file, optimize=True)
    return file


def picture(name, box, size, align, alt):
    part = "strip" if name == "strip" else "head"
    files = []
    for theme in ("light", "dark"):
        image = shots[theme, part]
        files.append(save(image.crop(box) if box else image, theme, name))
    light, dark = files
    return (
        f'<picture><source media="(prefers-color-scheme: dark)" srcset="readme/{dark}">'
        f'<img src="readme/{light}" width="{size}"{align} alt="{html.escape(alt)}"></picture>'
    )


width, height = shots["light", "head"].size
tags = []


def cut(x0, y0, x1, y1, href, alt):
    size = f"{(x1 - x0) * 100 / width:.4f}%"
    tag = picture(f"{len(tags):02}", (x0, y0, x1, y1), size, ' align="top"', alt)
    tags.append(f'<a href="{href}">{tag}</a>')


def snap(value):
    return round(value / 8) * 8


links.sort()
top, bottom = snap(links[0][1]), snap(links[0][3])
edges = [0] + [snap(link[0]) for link in links[1:]] + [width]
cut(0, 0, width, top, REPO, INTRO)
for link, x0, x1 in zip(links, edges, edges[1:]):
    cut(x0, top, x1, bottom, link[4], link[5])
cut(0, bottom, width, height, REPO, "")

readme = here.parent / "README.md"
blocks = readme.read_text(encoding="utf-8").split("\n\n")
blocks[0] = f"<p>{''.join(tags)}</p>"
spot = next(i for i, block in enumerate(blocks) if "strip" in block)
blocks[spot] = picture("strip", None, "100%", "", CHART)
readme.write_text("\n\n".join(blocks), encoding="utf-8", newline="\n")
