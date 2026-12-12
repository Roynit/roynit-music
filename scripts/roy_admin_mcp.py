"""Roy Admin as an MCP server (stdio, standard library only), so an AI can manage Roy Music for you.

Add it to Claude Code / Claude Desktop:
    {"mcpServers": {"roy-admin": {"command": "py", "args": ["-3", "D:/Roy-Music-source/scripts/roy_admin_mcp.py"]}}}

Songs and users go through the private admin API and need the haidang session: sign in once in the Roy Admin app,
which keeps the session in ~/.roy-admin/token. Effects and backgrounds edit accounts/effects.json and
accounts/scenes.json through scripts/add_effect.py and scripts/add_scene.py; nothing reaches the shop until `publish_shop`.
Read docs/AI-LYRIC-GUIDE.md first.
"""
import json, mimetypes, os, subprocess, sys, urllib.error, urllib.request, uuid

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
API = os.environ.get("ROY_DANG_API", "https://roynit.dangz.org/api/dang")
TOKEN_FILE = os.path.join(os.path.expanduser("~"), ".roy-admin", "token")
EFFECTS, SCENES, PRICES = (os.path.join(ROOT, "accounts", n) for n in ("effects.json", "scenes.json", "shop_prices.json"))


def token():
    try:
        return open(TOKEN_FILE).read().strip()
    except OSError:
        raise RuntimeError("Not signed in: open the Roy Admin app and sign in once.")


def call(method, path, body=None, form=None):
    headers = {"Authorization": "Bearer " + token(), "User-Agent": "roy-admin-mcp"}
    data = None
    if form is not None:
        boundary = uuid.uuid4().hex
        parts = []
        for key, value in form.items():
            if isinstance(value, tuple):  # (filename, bytes)
                kind = mimetypes.guess_type(value[0])[0] or "application/octet-stream"
                parts.append(f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"; filename="{value[0]}"\r\nContent-Type: {kind}\r\n\r\n'.encode() + value[1] + b"\r\n")
            else:
                parts.append(f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{value}\r\n'.encode())
        data = b"".join(parts) + f"--{boundary}--\r\n".encode()
        headers["Content-Type"] = "multipart/form-data; boundary=" + boundary
    elif body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    try:
        with urllib.request.urlopen(urllib.request.Request(API + path, data=data, method=method, headers=headers), timeout=300) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:
        raise RuntimeError(json.loads(e.read() or b"{}").get("error", f"HTTP {e.code}"))


def script(name, *args):
    out = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", name), *map(str, args)], capture_output=True, text=True, cwd=ROOT)
    if out.returncode:
        raise RuntimeError((out.stderr or out.stdout).strip()[-1500:])
    return out.stdout.strip().splitlines()[-1] if out.stdout.strip() else "ok"


def load(path):
    return json.load(open(path, encoding="utf-8")) if os.path.exists(path) else []


# ---- tools -----------------------------------------------------------------------------------------------------
def add_song(a):
    audio = a["audio_path"]
    form = {k: str(a[k]) for k in ("title", "artist", "album", "duration", "lyrics", "scene", "effect") if a.get(k) not in (None, "")}
    form["audio"] = (os.path.basename(audio), open(audio, "rb").read())
    if a.get("cover_path"):
        form["cover"] = (os.path.basename(a["cover_path"]), open(a["cover_path"], "rb").read())
    return call("POST", "/admin/tracks", form=form)


def add_effect(a):
    args = [a["id"], "--name", a["name"], "--note", a.get("note", a["name"]), "--motion", a["motion"], "--price", a.get("price", 700), "--tier", a.get("tier", "rare")]
    for vid, label, hex_ in a["variants"]:
        args += ["--variant", vid, label, hex_]
    return script("add_effect.py", *args)


def add_scene(a):
    s = a.get("spot", {})
    args = [a["id"], a["media_path"], "--name", a["name"], "--note", a.get("note", a["name"]), "--price", a.get("price", 1200), "--tier", a.get("tier", "epic"),
            "--spot", s.get("x", 0.5), s.get("y", 0.46), s.get("width", 0.76), s.get("side", "center"), s.get("size", 1), "--focus", a.get("focus", 0.5)]
    return script("add_scene.py", *args)


def list_shop(a):
    items = json.load(open(os.path.join(ROOT, "assets", "shop", "catalog.json"), encoding="utf-8"))["items"]
    prices = json.load(open(PRICES)) if os.path.exists(PRICES) else {}
    return [{"id": i["id"], "kind": i["kind"], "name": i["name"], "tier": i["tier"], "base_price": i["price"], "price": prices.get(i["id"], i["price"]), "variants": [v["id"] for v in i["variants"]]} for i in items]


def set_price(a):
    known = {i["id"] for i in list_shop({})} | {i["id"] for i in call("GET", "/admin/catalog")["items"]}
    if a["id"] not in known:
        raise RuntimeError("Unknown item id.")
    prices = json.load(open(PRICES)) if os.path.exists(PRICES) else {}
    if a.get("price") in (None, 0):
        prices.pop(a["id"], None)
    elif not isinstance(a["price"], int) or a["price"] < 0:
        raise RuntimeError("price must be a whole number of Orbs (0 resets it).")
    else:
        prices[a["id"]] = a["price"]
    json.dump(prices, open(PRICES, "w"), indent=2)
    return f"{a['id']} price saved; run publish_shop to apply."


def publish_shop(a):
    dirty = subprocess.run(["git", "status", "--porcelain", "accounts/worker.mjs"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    if dirty and not a.get("allow_uncommitted_worker"):
        raise RuntimeError("accounts/worker.mjs has uncommitted changes that would go live too. Commit or drop them, or pass allow_uncommitted_worker=true if that is intended.")
    out = subprocess.run(["npx.cmd" if os.name == "nt" else "npx", "wrangler", "deploy"], capture_output=True, text=True, cwd=os.path.join(ROOT, "accounts"))
    if out.returncode:
        raise RuntimeError(out.stderr.strip()[-1500:])
    return "deployed"


def remove_from(path, key):
    def run(a):
        items = load(path)
        left = [i for i in items if i["id"] != a["id"]]
        if len(left) == len(items):
            raise RuntimeError("No item with that id.")
        json.dump(left, open(path, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
        return f"{a['id']} removed from {key}; run publish_shop to apply."
    return run


S, N = {"type": "string"}, {"type": "number"}
def obj(props, req=()):
    return {"type": "object", "properties": props, "required": list(req)}

TOOLS = {
    "list_songs": ("Songs on the Dang's shelf (id, title, artist, scene, effect, lyrics).", obj({}), lambda a: call("GET", "/tracks")),
    "add_song": ("Add a song to the shelf from files on this computer. lyrics: LRC text. scene/effect: ids from list_scenes/list_effects.",
                 obj({"audio_path": S, "title": S, "artist": S, "album": S, "duration": N, "lyrics": S, "scene": S, "effect": S, "cover_path": S}, ["audio_path", "title"]), add_song),
    "update_song": ("Change a shelf song (any of title, artist, album, lyrics, scene, effect; empty scene/effect clears it).",
                    obj({"id": S, "title": S, "artist": S, "album": S, "lyrics": S, "scene": S, "effect": S}, ["id"]),
                    lambda a: call("PATCH", "/admin/tracks/" + a["id"], {k: v for k, v in a.items() if k != "id"})),
    "delete_song": ("Remove a song from the shelf.", obj({"id": S}, ["id"]), lambda a: call("DELETE", "/admin/tracks/" + a["id"])),
    "list_shop_items": ("Every item already sold with pictures (decorations, plates, frames, profile effects): name, tier, original and current price, variants.", obj({}), list_shop),
    "set_item_price": ("Change an item's price in Orbs (any shop item id, built-in lyric looks included; 0 resets). Run publish_shop afterwards. Names, art and motions cannot be changed here: they live in the apps.",
                       obj({"id": S, "price": N}, ["id", "price"]), set_price),
    "list_name_prices": ("Name styles people buy for their name: every font, effect and the custom colour with its current and starting price (0 = free for everyone).", obj({}), lambda a: call("GET", "/admin/name-prices")),
    "set_name_price": ("Set the price of a name style in Orbs (0 makes it free). kind is font|effect|color; id as in list_name_prices; omit price to go back to the starting price. Live at once, no publish.",
                       obj({"kind": {"type": "string", "enum": ["font", "effect", "color"]}, "id": S, "price": N}, ["kind", "id"]),
                       lambda a: call("PUT", "/admin/name-prices", {"kind": a["kind"], "id": a["id"], "price": a.get("price")})),
    "list_effects": ("Lyric effects in the shop (accounts/effects.json). Built-in ones (classic, glitch, rise, glow) are not listed.", obj({}), lambda a: load(EFFECTS)),
    "add_effect": ("Add or replace a lyric effect: a name and colours on a motion the apps draw. motion is glitch|rise|glow. variants: [[id,label,'RRGGBB'],...]. id: lowercase letters/numbers/_. Run publish_shop afterwards.",
                   obj({"id": S, "name": S, "note": S, "motion": {"type": "string", "enum": ["glitch", "rise", "glow"]}, "price": N, "tier": {"type": "string", "enum": ["common", "rare", "epic", "legendary"]},
                        "variants": {"type": "array", "items": {"type": "array", "items": S}}}, ["id", "name", "motion", "variants"]), add_effect),
    "remove_effect": ("Remove a lyric effect from the shop list (id as in list_effects).", obj({"id": S}, ["id"]), remove_from(EFFECTS, "effects.json")),
    "list_scenes": ("Lyric backgrounds in the shop (accounts/scenes.json), with where the lyrics sit.", obj({}), lambda a: load(SCENES)),
    "add_scene": ("Add a lyric background from a video (mp4, no sound, 16:9) or picture (jpg/png/webp) on this computer. spot = where the lyrics sit: x,y are fractions of the picture "
                  "(x is the left edge when side=left, else the middle), width is the share they may take, size 1 is the usual word size. focus (0 top .. 1 bottom) is the part kept when a wide screen crops it. Run publish_shop afterwards.",
                  obj({"id": S, "media_path": S, "name": S, "note": S, "price": N, "tier": S, "focus": N,
                       "spot": obj({"x": N, "y": N, "width": N, "side": {"type": "string", "enum": ["left", "center"]}, "size": N})}, ["id", "media_path", "name"]), add_scene),
    "remove_scene": ("Remove a background from the shop list (the uploaded files stay).", obj({"id": S}, ["id"]), remove_from(SCENES, "scenes.json")),
    "publish_shop": ("Deploy the account Worker so new effects and backgrounds reach the shop and the apps. Refuses while accounts/worker.mjs has uncommitted changes.",
                     obj({"allow_uncommitted_worker": {"type": "boolean"}}), publish_shop),
    "shop_catalog": ("Every shop item with its variants (ids for grant_item).", obj({}), lambda a: call("GET", "/admin/catalog")),
    "find_users": ("Find users by username or display name: orbs and the items they own.", obj({"query": S}, ["query"]), lambda a: call("GET", "/admin/users?q=" + urllib.request.quote(a["query"]))),
    "grant_item": ("Give a user a shop item (item and variant from shop_catalog).", obj({"username": S, "item": S, "variant": S}, ["username", "item", "variant"]), lambda a: call("POST", "/admin/grant", a)),
    "revoke_item": ("Take a shop item back from a user.", obj({"username": S, "item": S, "variant": S}, ["username", "item", "variant"]), lambda a: call("POST", "/admin/revoke", a)),
    "give_orbs": ("Add Orbs to a user (negative takes them; the balance never goes below 0).", obj({"username": S, "amount": N}, ["username", "amount"]), lambda a: call("POST", "/admin/orbs", a)),
}


def handle(message):
    method, mid = message.get("method"), message.get("id")
    if mid is None:
        return None  # a notification
    if method == "initialize":
        result = {"protocolVersion": message["params"].get("protocolVersion", "2024-11-05"), "capabilities": {"tools": {}}, "serverInfo": {"name": "roy-admin", "version": "1.0"}}
    elif method == "tools/list":
        result = {"tools": [{"name": n, "description": d, "inputSchema": s} for n, (d, s, _) in TOOLS.items()]}
    elif method == "tools/call":
        name, args = message["params"]["name"], message["params"].get("arguments") or {}
        try:
            out = TOOLS[name][2](args)
            result = {"content": [{"type": "text", "text": out if isinstance(out, str) else json.dumps(out, ensure_ascii=False, indent=1)}]}
        except Exception as e:  # reported to the AI as a tool error, not a crash
            result = {"content": [{"type": "text", "text": f"Error: {e}"}], "isError": True}
    else:
        return {"jsonrpc": "2.0", "id": mid, "error": {"code": -32601, "message": "Unknown method"}}
    return {"jsonrpc": "2.0", "id": mid, "result": result}


if __name__ == "__main__":
    for line in sys.stdin:
        if line.strip():
            reply = handle(json.loads(line))
            if reply:
                sys.stdout.write(json.dumps(reply) + "\n")
                sys.stdout.flush()
