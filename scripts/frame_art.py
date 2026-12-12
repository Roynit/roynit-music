"""Turns a picture of a profile frame (from Gemini or anywhere) into a shop-ready art frame.

    py -3 scripts/frame_art.py ID "Name" SOURCE [--crop x0,y0,x1,y1] [--erase x0,y0,x1,y1 ...] [--price 400]

It makes the background transparent (a picture that is already transparent is kept as it is; a picture on white is
turned into soft transparency), erases the AI watermark and any labels, trims the empty border, finds the hole in the
middle (where the profile shows through), shrinks the picture and saves assets/frames/ID.webp. The hole is stored as
fractions of the picture in assets/frames/index.json, which the apps read.
"""
import argparse
import json
import pathlib
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "frames"
MAX_H = 1100  # px; sharp on a 2x screen, still a small file


def off_white(rgb):
    """'Colour to alpha' against white: how opaque a pixel must be so that it blended over white gives this colour."""
    a = 1.0 - rgb.min(axis=2) / 255.0
    safe = np.maximum(a, 1e-3)[..., None]
    colour = np.clip((rgb - 255.0 * (1.0 - a[..., None])) / safe, 0, 255)
    return a, colour


def from_white(img):
    """A picture on a white background: transparent where white, soft near the edges, solid inside the artwork."""
    rgb = np.asarray(img.convert("RGB")).astype(np.float32)
    light = rgb.min(axis=2) >= 236
    lab, n = ndimage.label(light)
    h, w = light.shape
    # Light areas that touch the border, or that hold the middle (the window), are background.
    keep = set(np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1], [lab[h // 2, w // 2]]]))) - {0}
    bg = np.isin(lab, list(keep))
    dist = ndimage.distance_transform_edt(~bg)
    a, colour = off_white(rgb)
    weight = np.clip(dist / 7.0, 0, 1)[..., None]  # far from the background: leave the artwork alone
    out_rgb = colour * (1 - weight) + rgb * weight
    out_a = a * (1 - weight[..., 0]) + weight[..., 0]
    return np.dstack([out_rgb, out_a * 255.0]).clip(0, 255).astype(np.uint8)


def drop_watermark(a):
    """Removes a small separate blob in the bottom-right corner (the Gemini sparkle)."""
    h, w = a.shape[:2]
    lab, n = ndimage.label(a[..., 3] > 12, structure=np.ones((3, 3)))
    removed = 0
    for i, sl in enumerate(ndimage.find_objects(lab), start=1):
        ys, xs = sl
        area = int((lab[sl] == i).sum())
        if ys.start >= h - 190 and xs.start >= w - 190 and area < 4000:
            a[lab == i, 3] = 0
            removed += area
    return removed


def main():
    p = argparse.ArgumentParser()
    p.add_argument("id")
    p.add_argument("name")
    p.add_argument("source")
    p.add_argument("--crop")
    p.add_argument("--erase", action="append", default=[])
    p.add_argument("--price", type=int)
    p.add_argument("--pad", type=int, default=0, help="empty border to keep round the art, in pixels")
    args = p.parse_args()

    img = Image.open(args.source)
    if args.crop:
        img = img.crop(tuple(int(v) for v in args.crop.split(",")))
    has_alpha = img.mode in ("RGBA", "LA") and np.asarray(img.convert("RGBA"))[..., 3].min() < 250
    arr = np.asarray(img.convert("RGBA")).copy() if has_alpha else from_white(img)
    for box in args.erase:
        x0, y0, x1, y1 = (int(v) for v in box.split(","))
        arr[y0:y1, x0:x1, 3] = 0
    gone = drop_watermark(arr)

    ys, xs = np.where(arr[..., 3] > 12)
    pad = args.pad
    l, t = max(0, xs.min() - pad), max(0, ys.min() - pad)
    r, b = min(arr.shape[1], xs.max() + pad), min(arr.shape[0], ys.max() + pad)
    arr = arr[t:b, l:r]
    h, w = arr.shape[:2]

    # The hole: the see-through area that holds the middle of the picture.
    clear = arr[..., 3] < 12
    # Shrink first so a hairline gap in the outline cannot join the window to the outside, then grow back.
    lab, _ = ndimage.label(ndimage.binary_erosion(clear, iterations=5))
    centre = lab[h // 2, w // 2]
    if centre == 0:
        sys.exit("The middle of the picture is not see-through, so there is no window for the profile.")
    window = ndimage.binary_dilation(lab == centre, iterations=5) & clear
    sl = ndimage.find_objects(window.astype(int))[0]
    hole = [round(sl[1].start / w, 4), round(sl[0].start / h, 4), round(sl[1].stop / w, 4), round(sl[0].stop / h, 4)]

    out = Image.fromarray(arr, "RGBA")
    if h > MAX_H:
        out = out.resize((round(w * MAX_H / h), MAX_H), Image.LANCZOS)
    OUT.mkdir(parents=True, exist_ok=True)
    out.save(OUT / f"{args.id}.webp", "WEBP", quality=90, method=6)

    index_path = OUT / "index.json"
    index = json.loads(index_path.read_text("utf8")) if index_path.exists() else {}
    old = index.get(args.id, {})
    index[args.id] = {"name": args.name, "hole": hole, "aspect": round(out.width / out.height, 4), "price": args.price or old.get("price", 400)}
    index_path.write_text(json.dumps(index, indent=1, ensure_ascii=False) + "\n", "utf8")
    size = (OUT / f"{args.id}.webp").stat().st_size
    print(f"{args.id}: {out.size[0]}x{out.size[1]}, {size // 1024} KB, hole {hole}, watermark pixels removed {gone}")


if __name__ == "__main__":
    main()
