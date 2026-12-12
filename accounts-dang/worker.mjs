// Dang's shelf. Reading is public; every change needs the session of the one admin account (ADMIN_USER_ID).
import { SHOP } from "../accounts/shop_catalog.mjs";
import SCENES from "../accounts/scenes.json";
import EFFECTS from "../accounts/effects.json";
import PRICES from "../accounts/shop_prices.json";
const ITEMS = [
  ...SHOP.map((i) => ({ id: i.id, kind: i.kind, name: i.id, price: PRICES[i.id] || i.price, variants: i.variants })),
  ...SCENES.map((x) => ({ id: x.id, kind: "lyric_bg", name: x.name, price: x.price, variants: ["default"] })),
  ...EFFECTS.map((x) => ({ id: x.id, kind: "lyric_fx", name: x.name || x.id, price: x.price, variants: x.variants.map((v) => v[0]) })),
];
const now = () => Math.floor(Date.now() / 1000);
const hex = (b) => Array.from(new Uint8Array(b), (x) => x.toString(16).padStart(2, "0")).join("");
const digest = async (t) => hex(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(t)));
const reply = (body, status = 200) => Response.json(body, { status, headers: { "cache-control": "no-store", "x-content-type-options": "nosniff" } });
class HttpError extends Error { constructor(status, message) { super(message); this.status = status; } }
const AUDIO = { mp3: "audio/mpeg", m4a: "audio/mp4", aac: "audio/aac", flac: "audio/flac", ogg: "audio/ogg", opus: "audio/ogg", wav: "audio/wav" };
const COVER = { "image/jpeg": 1, "image/png": 1, "image/webp": 1 };
const text = (v, max) => (typeof v === "string" ? v : "").trim().slice(0, max);

async function admin(request, env) {
  const token = request.headers.get("authorization")?.match(/^Bearer ([0-9a-f]{64})$/)?.[1];
  if (!token) throw new HttpError(401, "Sign in to continue.");
  const row = await env.DB.prepare("SELECT sessions.user_id AS id FROM sessions WHERE token_hash=? AND expires_at>?").bind(await digest(token), now()).first();
  if (!row || row.id !== env.ADMIN_USER_ID) throw new HttpError(403, "Admin only.");
}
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
  if (path === "/tracks" && get) {
    const rows = await env.DB.prepare("SELECT * FROM dang_tracks ORDER BY added_at DESC, id").all();
    return reply({ tracks: rows.results.map((r) => view(env, r)) });
  }
  const media = path.match(/^\/(audio|cover)\/([0-9a-f]{16})$/);
  if (media && get) {
    const row = await env.DB.prepare("SELECT audio_type, has_cover FROM dang_tracks WHERE id=?").bind(media[2]).first();
    if (!row || (media[1] === "cover" && !row.has_cover)) throw new HttpError(404, "Not found.");
    return file(env, request, `dang/${media[2]}.${media[1]}`, media[1] === "audio" ? row.audio_type : "image/jpeg");
  }
  if (!path.startsWith("/admin")) throw new HttpError(404, "Not found.");
  await admin(request, env);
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
