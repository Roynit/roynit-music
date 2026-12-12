"""Adds (or replaces) a moving lyric background: uploads the clip and its still to Cloudflare R2 and lists it in
accounts/scenes.json, which the server sends to the apps. Deploy the account Worker afterwards; no app update needed.

    python scripts/add_scene.py evening clip.mp4 --name "Evening walk" --note "..." --price 1200 \
        --spot 0.05 0.5 0.46 left 0.8 --focus 0.25 [--poster still.jpg]

--spot is where the lyrics sit on the clip: x, y (fractions of the picture; x is the left edge with "left", else the
middle), the width they may take, left|center, and the size of the words (1 = usual). --focus is the part of the
height kept when a wide screen crops the clip (0 top, 1 bottom). The clip should have no sound; 16:9 suits PC and
phones best. Files go to scenes/<id>-<hash>.mp4|jpg, so a replaced clip never mixes with the old one in a cache.
"""
import argparse, hashlib, json, os, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = os.path.join(ROOT, "accounts", "scenes.json")
BUCKET = "roynit-chat-media"


def run(*args, **kw):
    print("+", " ".join(args))
    return subprocess.run(args, check=True, **kw)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("name_id", help="short id, letters/numbers/_ (the item becomes lbg_vid_<id>)")
    p.add_argument("clip")
    p.add_argument("--name", required=True)
    p.add_argument("--note", required=True)
    p.add_argument("--price", type=int, default=1200)
    p.add_argument("--tier", default="epic")
    p.add_argument("--spot", nargs=5, required=True, metavar=("X", "Y", "WIDTH", "SIDE", "SIZE"))
    p.add_argument("--focus", type=float, default=0.5)
    p.add_argument("--poster")
    p.add_argument("--dry", action="store_true", help="only update scenes.json, upload nothing")
    a = p.parse_args()

    sid = "lbg_vid_" + a.name_id
    assert all(c.isalnum() or c == "_" for c in a.name_id) and len(sid) <= 38, "id: letters, numbers, _"
    # A picture works too: it becomes a quiet 6-second looping clip, and the picture is its still.
    a_clip_in = a.clip
    if os.path.splitext(a.clip)[1].lower() in (".jpg", ".jpeg", ".png", ".webp"):
        work = tempfile.mkdtemp()
        still, a.clip = os.path.join(work, "still.jpg"), os.path.join(work, "clip.mp4")
        run("ffmpeg", "-v", "error", "-y", "-i", a_clip_in, "-frames:v", "1", "-vf", "scale=1280:-2", "-q:v", "3", still)
        run("ffmpeg", "-v", "error", "-y", "-loop", "1", "-i", still, "-t", "6", "-r", "24", "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p", "-c:v", "libx264", "-an", "-movflags", "+faststart", a.clip)
        a.poster = a.poster or still
    data = open(a.clip, "rb").read()
    sha = hashlib.sha256(data).hexdigest()
    probe = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_type,width,height", "-of", "json", a.clip], capture_output=True, check=True, text=True)
    streams = json.loads(probe.stdout)["streams"]
    video = next(s for s in streams if s["codec_type"] == "video")
    if any(s["codec_type"] == "audio" for s in streams):
        sys.exit("The clip has sound; strip it first (ffmpeg -i in.mp4 -an -c copy out.mp4).")

    poster = a.poster
    if not poster:
        poster = os.path.join(tempfile.mkdtemp(), "poster.jpg")
        run("ffmpeg", "-v", "error", "-y", "-ss", "1", "-i", a.clip, "-frames:v", "1", "-q:v", "4", poster)

    key = f"scenes/{sid}-{sha[:12]}"
    if not a.dry:
        accounts = os.path.join(ROOT, "accounts")
        npx = "npx.cmd" if os.name == "nt" else "npx"
        for path, ext, kind in [(a.clip, "mp4", "video/mp4"), (poster, "jpg", "image/jpeg")]:
            run(npx, "wrangler", "r2", "object", "put", f"{BUCKET}/{key}.{ext}", "--file", os.path.abspath(path), "--content-type", kind, "--remote", cwd=accounts)

    x, y, width, side, size = a.spot
    assert side in ("left", "center")
    scene = {
        "id": sid, "name": a.name, "note": a.note, "tier": a.tier, "price": a.price,
        "width": video["width"], "height": video["height"], "bytes": len(data), "sha256": sha,
        "spot": {"x": float(x), "y": float(y), "width": float(width), "left": side == "left", "size": float(size)},
        "focus_y": a.focus,
    }
    scenes = json.load(open(LIST, encoding="utf-8")) if os.path.exists(LIST) else []
    scenes = [s for s in scenes if s["id"] != sid] + [scene]
    with open(LIST, "w", encoding="utf-8") as f:
        json.dump(scenes, f, indent=1, ensure_ascii=False)
        f.write("\n")
    print(f"{sid} listed in accounts/scenes.json; deploy the Worker to put it in the shop.")


if __name__ == "__main__":
    main()
