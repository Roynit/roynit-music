// Dang's shelf. Reading is public; every change needs the session of the one admin account (ADMIN_USER_ID).
import { SHOP } from "../accounts/shop_catalog.mjs";
import SCENES from "../accounts/scenes.json";
import EFFECTS from "../accounts/effects.json";
import PRICES from "../accounts/shop_prices.json";
import FRAMES from "../assets/frames/index.json";
const ITEMS = [
  ...SHOP.map((i) => ({ id: i.id, kind: i.kind, name: i.id, price: PRICES[i.id] || i.price, variants: i.variants })),
  ...SCENES.map((x) => ({ id: x.id, kind: "lyric_bg", name: x.name, price: x.price, variants: ["default"] })),
  ...EFFECTS.map((x) => ({ id: x.id, kind: "lyric_fx", name: x.name || x.id, price: x.price, variants: x.variants.map((v) => v[0]) })),
];
const now = () => Math.floor(Date.now() / 1000);
// Lucky money: the chance in 100 that an envelope holds anything, and what it may hold (equally likely each).
const LIXI_CHANCE = 45;
const LIXI_PRIZES = [5, 5, 5, 5, 10, 10, 10, 20, 20, 50];
const LIXI_DAILY = 5;
const hex = (b) => Array.from(new Uint8Array(b), (x) => x.toString(16).padStart(2, "0")).join("");
const digest = async (t) => hex(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(t)));
const reply = (body, status = 200) => Response.json(body, { status, headers: { "cache-control": "no-store", "x-content-type-options": "nosniff" } });
class HttpError extends Error { constructor(status, message) { super(message); this.status = status; } }
const AUDIO = { mp3: "audio/mpeg", m4a: "audio/mp4", aac: "audio/aac", flac: "audio/flac", ogg: "audio/ogg", opus: "audio/ogg", wav: "audio/wav" };
const COVER = { "image/jpeg": 1, "image/png": 1, "image/webp": 1 };
const text = (v, max) => (typeof v === "string" ? v : "").trim().slice(0, max);

async function signedIn(request, env) {
  const token = request.headers.get("authorization")?.match(/^Bearer ([0-9a-f]{64})$/)?.[1];
  if (!token) throw new HttpError(401, "Sign in to continue.");
  const row = await env.DB.prepare("SELECT sessions.user_id AS id FROM sessions WHERE token_hash=? AND expires_at>?").bind(await digest(token), now()).first();
  if (!row) throw new HttpError(401, "Sign in to continue.");
  return row.id;
}
async function admin(request, env) {
  if ((await signedIn(request, env)) !== env.ADMIN_USER_ID) throw new HttpError(403, "Admin only.");
}
// Name styles: what a person picked for how their name looks. Anyone signed in sets their own; everyone can read.
const NAME_FONTS = new Set(["default", "eightbit", "arcade", "pixel", "medieval", "gothic", "cherry", "rounded", "script", "marker", "bungee", "creepster", "orbitron", "bangers", "lobster", "caveat", "cinzel", "serif", "mono", "signature", "impact", "ink", "condensed", "light"]);
const NAME_EFFECTS = new Set(["solid", "gradient", "neon", "animated", "pop", "gummy", "prism"]);
const NAME_COLOR = /^#[0-9a-fA-F]{6}$/;
const NAME_SWATCHES = new Set(["#7c4dff", "#25d366", "#1d9bf0", "#c026d3", "#e11d48", "#ff5722", "#e0b100"]);
// Starting prices in Orbs (0 = free for everyone); the admin app can change any of them.
const NAME_PRICES = {
  font: { default: 0, serif: 0, mono: 0, light: 0, condensed: 0, rounded: 80, caveat: 80, impact: 80, ink: 80, pixel: 100, cherry: 100, script: 100, marker: 100, bungee: 100, lobster: 100, cinzel: 100, signature: 100, eightbit: 120, arcade: 120, orbitron: 120, bangers: 120, medieval: 150, gothic: 150, creepster: 150 },
  effect: { solid: 0, gradient: 150, pop: 200, neon: 250, animated: 250, gummy: 300, prism: 350 },
  color: { custom: 100 },
  // Art frames round the profile card: ids and starting prices come from assets/frames/index.json (scripts/frame_art.py).
  frame: Object.fromEntries(Object.entries(FRAMES).map(([id, f]) => [id, f.price])),
};
const NAME_KINDS = { font: NAME_FONTS, effect: NAME_EFFECTS, color: new Set(["custom"]), frame: new Set(Object.keys(FRAMES)) };
async function namePrices(env) {
  const out = {};
  for (const [kind, ids] of Object.entries(NAME_PRICES)) for (const [id, price] of Object.entries(ids)) out[`${kind}:${id}`] = price;
  const rows = await env.DB.prepare("SELECT kind, id, price FROM name_prices").all();
  for (const r of rows.results) if (`${r.kind}:${r.id}` in out) out[`${r.kind}:${r.id}`] = r.price;
  return out;
}
const ownedNames = async (env, userId) => new Set((await env.DB.prepare("SELECT kind, id FROM name_owned WHERE user_id=?").bind(userId).all()).results.map((r) => `${r.kind}:${r.id}`));
const view = (env, r) => ({
  id: r.id, title: r.title, artist: r.artist, album: r.album, duration: r.duration,
  audio: `${env.PUBLIC_BASE}/audio/${r.id}`, cover: r.has_cover ? `${env.PUBLIC_BASE}/cover/${r.id}` : null,
  lyrics: r.lyrics, scene: r.scene, effect: r.effect, added_at: r.added_at,
});
async function file(env, request, key, type) {
  const object = await env.MEDIA.get(key, { range: request.headers });
  if (!object) throw new HttpError(404, "Not found.");
  const headers = { "content-type": type, "accept-ranges": "bytes", "cache-control": "public, max-age=3600", "x-content-type-options": "nosniff", etag: object.httpEtag };
  const r = object.range;
  if (request.headers.has("range") && r) {
    const start = r.offset ?? Math.max(0, object.size - (r.suffix ?? 0));
    const end = r.length !== undefined ? start + r.length - 1 : object.size - 1;
    headers["content-range"] = `bytes ${start}-${end}/${object.size}`;
    headers["content-length"] = String(end - start + 1);
    return new Response(object.body, { status: 206, headers });
  }
  headers["content-length"] = String(object.size);
  return new Response(object.body, { headers });
}
async function route(request, env) {
  const url = new URL(request.url);
  const path = url.pathname.replace(/^\/api\/dang/, "") || "/";
  const get = request.method === "GET";
  // An event look (Christmas, or Tet for the Lunar New Year) the admin switches on for everyone. Apps ask when they open and every few minutes.
  if (path === "/event" && get) {
    const row = await env.DB.prepare("SELECT value FROM app_flags WHERE key='event'").first();
    return reply({ event: row?.value || "" });
  }
  if (path === "/tracks" && get) {
    const rows = await env.DB.prepare("SELECT * FROM dang_tracks ORDER BY added_at DESC, id").all();
    return reply({ tracks: rows.results.map((r) => view(env, r)) });
  }
  // The artists a person plays most, kept so friends can see them on the profile. Anyone reads by id (as names do); only you write yours.
  if (path === "/artists" && get) {
    const id = url.searchParams.get("id") || "";
    if (!/^[0-9a-f-]{8,40}$/.test(id)) return reply({ artists: [] });
    const row = await env.DB.prepare("SELECT data FROM top_artists WHERE user_id=?").bind(id).first();
    let artists = [];
    try { artists = JSON.parse(row?.data || "[]"); } catch {}
    return reply({ artists });
  }
  if (path === "/artists/me" && request.method === "PUT") {
    const userId = await signedIn(request, env);
    const body = await request.json().catch(() => ({}));
    const list = (Array.isArray(body.artists) ? body.artists : []).slice(0, 6)
      .map((a) => ({ name: text(a?.name, 80), count: Math.max(0, Math.min(100000, Math.floor(Number(a?.count) || 0))) }))
      .filter((a) => a.name);
    await env.DB.prepare("INSERT INTO top_artists (user_id, data, updated_at) VALUES (?1, ?2, ?3) ON CONFLICT(user_id) DO UPDATE SET data=?2, updated_at=?3").bind(userId, JSON.stringify(list), now()).run();
    return reply({ ok: true, artists: list });
  }
  if (path === "/names" && get) {
    const ids = (url.searchParams.get("ids") || "").split(",").filter((i) => /^[0-9a-f-]{8,40}$/.test(i)).slice(0, 60);
    const styles = {};
    if (ids.length) {
      const marks = ids.map(() => "?").join(",");
      const [rows, worn] = await Promise.all([
        env.DB.prepare(`SELECT user_id, font, effect, color FROM name_styles WHERE user_id IN (${marks})`).bind(...ids).all(),
        env.DB.prepare(`SELECT user_id, frame FROM frame_worn WHERE user_id IN (${marks})`).bind(...ids).all(),
      ]);
      for (const r of rows.results) styles[r.user_id] = { font: r.font, effect: r.effect, color: r.color, frame: "" };
      for (const r of worn.results) if (FRAMES[r.frame]) styles[r.user_id] = { ...(styles[r.user_id] || { font: "default", effect: "solid", color: "" }), frame: r.frame };
    }
    return reply({ styles });
  }
  if (path === "/names/me" && request.method === "PUT") {
    const userId = await signedIn(request, env);
    const body = await request.json().catch(() => ({}));
    const font = NAME_FONTS.has(body.font) ? body.font : "default";
    const effect = NAME_EFFECTS.has(body.effect) ? body.effect : "solid";
    const color = NAME_COLOR.test(body.color || "") ? body.color.toLowerCase() : "";
    const frame = FRAMES[body.frame] ? body.frame : "";
    if (userId !== env.ADMIN_USER_ID) {
      const [prices, owned] = await Promise.all([namePrices(env), ownedNames(env, userId)]);
      const wanted = [`font:${font}`, `effect:${effect}`, ...(color && !NAME_SWATCHES.has(color) ? ["color:custom"] : []), ...(frame ? [`frame:${frame}`] : [])];
      const locked = wanted.find((k) => prices[k] > 0 && !owned.has(k));
      if (locked) throw new HttpError(403, `Buy ${locked.replace(":", " ")} in the shop first.`);
    }
    if (font === "default" && effect === "solid" && !color) await env.DB.prepare("DELETE FROM name_styles WHERE user_id=?").bind(userId).run();
    else await env.DB.prepare("INSERT INTO name_styles (user_id, font, effect, color, updated_at) VALUES (?,?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET font=excluded.font, effect=excluded.effect, color=excluded.color, updated_at=excluded.updated_at").bind(userId, font, effect, color, now()).run();
    if (frame) await env.DB.prepare("INSERT INTO frame_worn (user_id, frame) VALUES (?,?) ON CONFLICT(user_id) DO UPDATE SET frame=excluded.frame").bind(userId, frame).run();
    else await env.DB.prepare("DELETE FROM frame_worn WHERE user_id=?").bind(userId).run();
    return reply({ id: userId, font, effect, color, frame });
  }
  // Tết lucky money: a red envelope the PC app drops now and then while music plays. Kept small on purpose so
  // listening (the quests) stays the real way to earn Orbs: at most LIXI_DAILY a day, 10 minutes apart, often empty.
  if (path === "/lixi" && request.method === "POST") {
    const userId = await signedIn(request, env);
    const flag = await env.DB.prepare("SELECT value FROM app_flags WHERE key='event'").first();
    if (flag?.value !== "tet") return reply({ reason: "over" }, 409);
    const at = now(), day = Math.floor((at + 7 * 3600) / 86400); // a Vietnam day
    const roll = crypto.getRandomValues(new Uint32Array(2));
    const won = roll[0] % 100 < LIXI_CHANCE ? LIXI_PRIZES[roll[1] % LIXI_PRIZES.length] : 0;
    // One statement checks both limits and records the envelope, so two clicks at once cannot both get through.
    const opened = await env.DB.prepare("INSERT INTO lixi_opened(user_id,day,at,orbs) SELECT ?1,?2,?3,?4 WHERE (SELECT COUNT(*) FROM lixi_opened WHERE user_id=?1 AND day=?2) < ?5 AND NOT EXISTS (SELECT 1 FROM lixi_opened WHERE user_id=?1 AND at > ?3 - 600)")
      .bind(userId, day, at, won, LIXI_DAILY).run();
    const count = (await env.DB.prepare("SELECT COUNT(*) AS n FROM lixi_opened WHERE user_id=? AND day=?").bind(userId, day).first()).n;
    if (!opened.meta.changes) return reply({ reason: count >= LIXI_DAILY ? "today" : "soon" }, 429);
    if (won) await env.DB.batch([
      env.DB.prepare("UPDATE users SET orbs=orbs+? WHERE id=?").bind(won, userId),
      env.DB.prepare("INSERT INTO orb_log(user_id,delta,reason,at) VALUES (?,?,?,?)").bind(userId, won, "lixi", at),
    ]);
    const me = await env.DB.prepare("SELECT orbs FROM users WHERE id=?").bind(userId).first();
    return reply({ orbs: won, balance: me?.orbs ?? 0, left: LIXI_DAILY - count });
  }
  if (path === "/names/shop" && get) {
    const prices = await namePrices(env);
    const userId = await signedIn(request, env).catch(() => null);
    const me = userId && (await env.DB.prepare("SELECT orbs FROM users WHERE id=?").bind(userId).first());
    const owned = userId ? [...(await ownedNames(env, userId))] : [];
    return reply({ items: Object.entries(prices).map(([k, price]) => ({ kind: k.split(":")[0], id: k.split(":")[1], price })), owned, orbs: me?.orbs ?? null, admin: userId === env.ADMIN_USER_ID });
  }
  if (path === "/names/buy" && request.method === "POST") {
    const userId = await signedIn(request, env);
    const b = await request.json().catch(() => ({}));
    const kind = text(b.kind, 12), id = text(b.id, 24);
    if (!NAME_KINDS[kind]?.has(id)) throw new HttpError(404, "No such item.");
    const price = (await namePrices(env))[`${kind}:${id}`];
    const at = now();
    if (price > 0) {
      await env.DB.batch([
        env.DB.prepare("UPDATE users SET orbs=orbs-?1 WHERE id=?2 AND orbs>=?1 AND NOT EXISTS(SELECT 1 FROM name_owned WHERE user_id=?2 AND kind=?3 AND id=?4)").bind(price, userId, kind, id),
        env.DB.prepare("INSERT INTO name_owned(user_id,kind,id,acquired_at) SELECT ?1,?2,?3,?4 WHERE changes()>0").bind(userId, kind, id, at),
        env.DB.prepare("INSERT INTO orb_log(user_id,delta,reason,at) SELECT ?1,?2,?3,?4 WHERE changes()>0").bind(userId, -price, `name:${kind}:${id}`, at),
      ]);
    }
    const have = price === 0 || (await env.DB.prepare("SELECT 1 AS x FROM name_owned WHERE user_id=? AND kind=? AND id=?").bind(userId, kind, id).first());
    if (!have) throw new HttpError(402, "Not enough Orbs.");
    const me = await env.DB.prepare("SELECT orbs FROM users WHERE id=?").bind(userId).first();
    return reply({ kind, id, orbs: me?.orbs ?? 0 });
  }
  const media = path.match(/^\/(audio|cover)\/([0-9a-f]{16})$/);
  if (media && get) {
    const row = await env.DB.prepare("SELECT audio_type, has_cover FROM dang_tracks WHERE id=?").bind(media[2]).first();
    if (!row || (media[1] === "cover" && !row.has_cover)) throw new HttpError(404, "Not found.");
    return file(env, request, `dang/${media[2]}.${media[1]}`, media[1] === "audio" ? row.audio_type : "image/jpeg");
  }
  if (!path.startsWith("/admin")) throw new HttpError(404, "Not found.");
  await admin(request, env);
  if (path === "/admin/event" && request.method === "PUT") {
    const b = await request.json().catch(() => ({}));
    const event = ["christmas", "tet"].includes(b.event) ? b.event : "";
    await env.DB.prepare("INSERT INTO app_flags(key,value) VALUES ('event',?1) ON CONFLICT(key) DO UPDATE SET value=?1").bind(event).run();
    return reply({ event });
  }
  if (path === "/admin/tracks" && request.method === "POST") {
    const form = await request.formData();
    const audio = form.get("audio"), cover = form.get("cover");
    const type = audio && AUDIO[(audio.name?.split(".").pop() || "").toLowerCase()];
    if (!type || audio.size > 60_000_000 || audio.size < 1) throw new HttpError(400, "Pick an mp3/m4a/flac/ogg/wav file up to 60 MB.");
    if (cover && (!COVER[cover.type] || cover.size > 3_000_000)) throw new HttpError(400, "Cover must be a jpg/png/webp up to 3 MB.");
    const title = text(form.get("title"), 200);
    if (!title) throw new HttpError(400, "Title is required.");
    const id = hex(crypto.getRandomValues(new Uint8Array(8)));
    await env.MEDIA.put(`dang/${id}.audio`, audio.stream(), { httpMetadata: { contentType: type } });
    if (cover) await env.MEDIA.put(`dang/${id}.cover`, cover.stream(), { httpMetadata: { contentType: cover.type } });
    await env.DB.prepare("INSERT INTO dang_tracks(id,title,artist,album,duration,audio_type,has_cover,lyrics,scene,effect,added_at) VALUES (?,?,?,?,?,?,?,?,?,?,?)")
      .bind(id, title, text(form.get("artist"), 200), text(form.get("album"), 200), Math.max(0, Number(form.get("duration")) || 0), type, cover ? 1 : 0,
        text(form.get("lyrics"), 200_000), text(form.get("scene"), 60) || null, text(form.get("effect"), 60) || null, now()).run();
    return reply({ id }, 201);
  }
  const one = path.match(/^\/admin\/tracks\/([0-9a-f]{16})$/);
  if (one && request.method === "DELETE") {
    await env.MEDIA.delete([`dang/${one[1]}.audio`, `dang/${one[1]}.cover`]);
    await env.DB.prepare("DELETE FROM dang_tracks WHERE id=?").bind(one[1]).run();
    return reply({ ok: true });
  }
  if (one && request.method === "PATCH") {
    const b = await request.json();
    const row = await env.DB.prepare("SELECT * FROM dang_tracks WHERE id=?").bind(one[1]).first();
    if (!row) throw new HttpError(404, "Not found.");
    const pick = (k, max) => (k in b ? text(b[k], max) : row[k]);
    await env.DB.prepare("UPDATE dang_tracks SET title=?,artist=?,album=?,lyrics=?,scene=?,effect=? WHERE id=?")
      .bind(pick("title", 200) || row.title, pick("artist", 200), pick("album", 200), pick("lyrics", 200_000),
        "scene" in b ? text(b.scene, 60) || null : row.scene, "effect" in b ? text(b.effect, 60) || null : row.effect, one[1]).run();
    return reply({ ok: true });
  }
  if (path === "/admin/orbs" && request.method === "POST") {
    const b = await request.json();
    const amount = Math.trunc(Number(b.amount));
    if (!Number.isFinite(amount) || amount === 0 || Math.abs(amount) > 1_000_000) throw new HttpError(400, "Amount must be a non-zero whole number.");
    const user = await env.DB.prepare("SELECT id, orbs FROM users WHERE username=? COLLATE NOCASE").bind(text(b.username, 40)).first();
    if (!user) throw new HttpError(404, "No such user.");
    if (user.orbs + amount < 0) throw new HttpError(400, "That would make the balance negative.");
    await env.DB.batch([
      env.DB.prepare("UPDATE users SET orbs=orbs+? WHERE id=?").bind(amount, user.id),
      env.DB.prepare("INSERT INTO orb_log(user_id,delta,reason,at) VALUES (?,?,?,?)").bind(user.id, amount, "admin:grant", now()),
    ]);
    return reply({ orbs: user.orbs + amount });
  }
  if (path === "/admin/name-prices" && get) {
    const now_ = await namePrices(env);
    return reply({ items: Object.keys(now_).map((k) => ({ kind: k.split(":")[0], id: k.split(":")[1], price: now_[k], default: NAME_PRICES[k.split(":")[0]][k.split(":")[1]] })) });
  }
  if (path === "/admin/name-prices" && request.method === "PUT") {
    const b = await request.json().catch(() => ({}));
    const kind = text(b.kind, 12), id = text(b.id, 24);
    if (!NAME_KINDS[kind]?.has(id)) throw new HttpError(404, "No such item.");
    if (b.price === null) await env.DB.prepare("DELETE FROM name_prices WHERE kind=? AND id=?").bind(kind, id).run();
    else {
      const price = Math.trunc(Number(b.price));
      if (!Number.isFinite(price) || price < 0 || price > 100000) throw new HttpError(400, "Price must be 0 to 100000 Orbs.");
      await env.DB.prepare("INSERT INTO name_prices(kind,id,price) VALUES (?,?,?) ON CONFLICT(kind,id) DO UPDATE SET price=excluded.price").bind(kind, id, price).run();
    }
    return reply({ kind, id });
  }
  if (path === "/admin/catalog" && get) return reply({ items: ITEMS });
  if (path === "/admin/users" && get) {
    const q = `%${text(url.searchParams.get("q"), 40).replace(/[%_\\]/g, "")}%`;
    const rows = await env.DB.prepare("SELECT id, username, display_name, orbs FROM users WHERE username LIKE ?1 OR display_name LIKE ?1 ORDER BY username LIMIT 20").bind(q).all();
    const out = [];
    for (const u of rows.results) {
      const inv = await env.DB.prepare("SELECT item, variant FROM inventory WHERE user_id=? ORDER BY acquired_at").bind(u.id).all();
      out.push({ username: u.username, display_name: u.display_name, orbs: u.orbs, items: inv.results.map((r) => `${r.item}:${r.variant}`) });
    }
    return reply({ users: out });
  }
  if ((path === "/admin/grant" || path === "/admin/revoke") && request.method === "POST") {
    const b = await request.json();
    const item = ITEMS.find((i) => i.id === b.item);
    if (!item || !item.variants.includes(b.variant)) throw new HttpError(400, "That item or variant does not exist.");
    const user = await env.DB.prepare("SELECT id FROM users WHERE username=? COLLATE NOCASE").bind(text(b.username, 40)).first();
    if (!user) throw new HttpError(404, "No such user.");
    if (path === "/admin/grant") await env.DB.prepare("INSERT OR IGNORE INTO inventory(user_id,item,variant,acquired_at) VALUES (?,?,?,?)").bind(user.id, item.id, b.variant, now()).run();
    else await env.DB.prepare("DELETE FROM inventory WHERE user_id=? AND item=? AND variant=?").bind(user.id, item.id, b.variant).run();
    return reply({ ok: true });
  }
  throw new HttpError(404, "Not found.");
}
export default {
  async fetch(request, env) {
    try { return await route(request, env); }
    catch (e) { if (e instanceof HttpError) return reply({ error: e.message }, e.status); console.error(e); return reply({ error: "Server error." }, 500); }
  },
};
