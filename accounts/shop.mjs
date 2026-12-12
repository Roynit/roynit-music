// Daily and weekly listening quests and the Orbs shop. The Worker counts the listening itself, so a client cannot just claim time.
import { SHOP as ITEMS } from "./shop_catalog.mjs";
import SCENES from "./scenes.json";
import EFFECTS from "./effects.json";
import PRICES from "./shop_prices.json";

// Moving lyric backgrounds (scenes.json, scripts/add_scene.py) and lyric effects built on the apps' motions
// (effects.json, scripts/add_effect.py) come from here, so a new one needs no app update.
export { SCENES };
// shop_prices.json ({"item_id": price}) overrides a price without touching the generated catalog; Roy Admin writes it.
const priced = (i) => (Number.isInteger(PRICES[i.id]) && PRICES[i.id] > 0 ? {...i, price: PRICES[i.id]} : i);
const SHOP = [
  ...ITEMS,
  ...SCENES.map((s) => ({id: s.id, kind: "lyric_bg", price: s.price, variants: ["default"], scene: s})),
  ...EFFECTS.map((e) => ({id: e.id, kind: "lyric_fx", price: e.price, variants: e.variants.map((v) => v[0]), effect: e})),
].map(priced);

// Vietnam time (UTC+7): a day starts at 00:00 there.
const DAY_OFFSET = 7 * 3600;
export const dayOf = (seconds) => Math.floor((seconds + DAY_OFFSET) / 86400);
const dayEnd = (day) => (day + 1) * 86400 - DAY_OFFSET;
// A week starts on Monday (day 0, 1 January 1970, was a Thursday).
const weekOf = (day) => Math.floor((day + 3) / 7);
const weekStart = (week) => week * 7 - 3;

// Five quests a day (one from each list), each claimable once. The most a person can earn in a day is 50 + 60 + 140 + 130 + 350.
const POOL = {
  easy: [
    {id: "min10", type: "minutes", target: 10, orbs: 50, title: "Listen for 10 minutes"},
    {id: "songs3", type: "songs", target: 3, orbs: 50, title: "Play 3 different songs"},
  ],
  easy2: [
    {id: "repeat6", type: "repeat", target: 6, orbs: 60, title: "Spend 6 minutes on one song"},
    {id: "fan2", type: "fan", target: 2, orbs: 60, title: "Play 2 songs by the same artist"},
    {id: "artists3", type: "artists", target: 3, orbs: 60, title: "Hear 3 different artists"},
  ],
  medium: [
    {id: "min30", type: "minutes", target: 30, orbs: 130, title: "Listen for 30 minutes"},
    {id: "songs8", type: "songs", target: 8, orbs: 130, title: "Play 8 different songs"},
    {id: "artists4", type: "artists", target: 4, orbs: 140, title: "Hear 4 different artists"},
  ],
  medium2: [
    {id: "repeat12", type: "repeat", target: 12, orbs: 120, title: "Spend 12 minutes on one song"},
    {id: "fan4", type: "fan", target: 4, orbs: 130, title: "Play 4 songs by the same artist"},
    {id: "min45", type: "minutes", target: 45, orbs: 130, title: "Listen for 45 minutes"},
  ],
  hard: [
    {id: "min90", type: "minutes", target: 90, orbs: 320, title: "Listen for 90 minutes"},
    {id: "songs15", type: "songs", target: 15, orbs: 320, title: "Play 15 different songs"},
    {id: "artists8", type: "artists", target: 8, orbs: 350, title: "Hear 8 different artists"},
  ],
};
// Four quests a week, one from each list. The most a person can earn from them in a week is 400 + 350 + 400 + 600.
const WEEKLY = [
  [
    {id: "w_min180", type: "minutes", target: 180, orbs: 300, title: "Listen for 180 minutes this week"},
    {id: "w_min300", type: "minutes", target: 300, orbs: 400, title: "Listen for 300 minutes this week"},
  ],
  [
    {id: "w_songs40", type: "songs", target: 40, orbs: 300, title: "Play 40 different songs this week"},
    {id: "w_artists20", type: "artists", target: 20, orbs: 350, title: "Hear 20 different artists this week"},
    {id: "w_fan10", type: "fan", target: 10, orbs: 300, title: "Play 10 songs by the same artist this week"},
  ],
  [
    {id: "w_days4", type: "days", target: 4, orbs: 300, title: "Listen for 10 minutes on 4 days this week"},
    {id: "w_days5", type: "days", target: 5, orbs: 400, title: "Listen for 10 minutes on 5 days this week"},
  ],
  [
    {id: "w_quests10", type: "claims", target: 10, orbs: 400, title: "Claim 10 daily quests this week"},
    {id: "w_quests15", type: "claims", target: 15, orbs: 600, title: "Claim 15 daily quests this week"},
  ],
];
const SONG_MIN = 20;          // seconds of a song before it counts as played
const BEAT = 45;              // longest gap between two heartbeats that still counts as listening
const DAILY_CAP = 3 * 3600;   // listening beyond three hours a day earns nothing more

const pick = (list, n) => list[(Math.imul(n, 2654435761) >>> 0) % list.length];
export const questsFor = (day) => [
  {tier: "easy", ...pick(POOL.easy, day + 1)}, {tier: "easy", ...pick(POOL.easy2, day + 4)},
  {tier: "medium", ...pick(POOL.medium, day + 2)}, {tier: "medium", ...pick(POOL.medium2, day + 5)},
  {tier: "hard", ...pick(POOL.hard, day + 3)},
];
// Apps from before weekly quests list them with the daily ones, labelled by this tier.
const weeklyFor = (week) => WEEKLY.map((list, i) => ({tier: "weekly", ...pick(list, week + i)}));

const parse = (text, fallback) => { try { const v = JSON.parse(text); return v ?? fallback; } catch { return fallback; } };

/** How far a quest is, over the days it covers: today's row for a daily quest, the week's rows for a weekly one. */
function progressOf(quest, rows) {
  const all = (column) => new Set(rows.flatMap((r) => parse(r[column], [])));
  switch (quest.type) {
    case "minutes": return Math.floor(rows.reduce((sum, r) => sum + r.seconds, 0) / 60);
    case "songs": return all("songs").size;
    case "artists": return all("artists").size;
    case "days": return rows.filter((r) => r.seconds >= 600).length;
    case "claims": return rows.reduce((sum, r) => sum + parse(r.claimed, []).length, 0);
    case "repeat": return Math.floor(Math.max(0, ...rows.flatMap((r) => Object.values(parse(r.per_song, {})))) / 60);
    case "fan": {
      const by = {};
      for (const key of all("songs")) {
        const artist = (key.split("\u0000")[1] || "").split(",")[0].trim();
        if (artist) by["a:" + artist] = (by["a:" + artist] || 0) + 1;
      }
      return Math.max(0, ...Object.values(by));
    }
  }
}

/** The person's listening this week, one row for each day with any. */
const weekRows = async (env, userId, week) =>
  (await env.DB.prepare("SELECT day,seconds,songs,artists,per_song,claimed FROM quest_day WHERE user_id=? AND day BETWEEN ? AND ?").bind(userId, weekStart(week), weekStart(week) + 6).all()).results;

/** Credits a heartbeat that says something is playing. Called from the presence route. */
export async function credit(env, userId, listening, at) {
  if (!listening || listening.playing !== true) return;
  const day = dayOf(at);
  const key = (listening.title + "\u0000" + listening.artist).toLowerCase().slice(0, 120);
  let row = await env.DB.prepare("SELECT * FROM quest_day WHERE user_id=? AND day=?").bind(userId, day).first();
  if (!row) {
    await env.DB.prepare("INSERT OR IGNORE INTO quest_day(user_id,day) VALUES (?,?)").bind(userId, day).run();
    row = await env.DB.prepare("SELECT * FROM quest_day WHERE user_id=? AND day=?").bind(userId, day).first();
  }
  const elapsed = at - row.last_at;
  let gained = 0;
  // Only time that follows a heartbeat just before it, and only when the song really moved on by about that much.
  if (row.last_at > 0 && elapsed > 0 && elapsed <= BEAT) {
    const moved = listening.position - row.last_position;
    if (row.last_key !== key || moved >= elapsed * 0.5) gained = Math.min(elapsed, BEAT);
  }
  gained = Math.max(0, Math.min(gained, DAILY_CAP - row.seconds));
  const perSong = parse(row.per_song, {});
  const songs = parse(row.songs, []);
  const artists = parse(row.artists, []);
  if (gained > 0) {
    perSong[key] = (perSong[key] || 0) + gained;
    if (perSong[key] >= SONG_MIN && !songs.includes(key) && songs.length < 60) {
      songs.push(key);
      const artist = listening.artist.toLowerCase().split(",")[0].trim();
      if (artist && !artists.includes(artist) && artists.length < 60) artists.push(artist);
    }
  }
  const keys = Object.keys(perSong);
  if (keys.length > 80) for (const k of keys.slice(0, keys.length - 80)) delete perSong[k];
  await env.DB.prepare("UPDATE quest_day SET seconds=seconds+?,songs=?,artists=?,per_song=?,last_at=?,last_key=?,last_position=? WHERE user_id=? AND day=?")
    .bind(gained, JSON.stringify(songs), JSON.stringify(artists), JSON.stringify(perSong), at, key, listening.position, userId, day).run();
}

export async function questState(env, userId, at) {
  const day = dayOf(at), week = weekOf(day);
  const [rows, paid, me] = await Promise.all([
    weekRows(env, userId, week),
    env.DB.prepare("SELECT quest FROM quest_week WHERE user_id=? AND week=?").bind(userId, week).all(),
    env.DB.prepare("SELECT orbs FROM users WHERE id=?").bind(userId).first(),
  ]);
  const today = rows.filter((r) => r.day === day);
  const show = (q, over, claimed) => {
    const progress = Math.min(progressOf(q, over), q.target);
    return {id: q.id, tier: q.tier, title: q.title, target: q.target, progress, orbs: q.orbs, done: progress >= q.target, claimed: claimed.includes(q.id)};
  };
  const claimedToday = parse(today[0]?.claimed, []), claimedWeek = paid.results.map((r) => r.quest);
  return {
    day, resets_in: dayEnd(day) - at, week_resets_in: dayEnd(weekStart(week) + 6) - at, orbs: me?.orbs || 0,
    quests: [...questsFor(day).map((q) => show(q, today, claimedToday)), ...weeklyFor(week).map((q) => show(q, rows, claimedWeek))],
  };
}

/** Pays out one finished quest. The balance and the claimed flag change together or not at all. */
export async function claim(env, userId, questId, at, HttpError) {
  const day = dayOf(at), week = weekOf(day);
  const weekly = weeklyFor(week).find((q) => q.id === questId);
  if (weekly) {
    if (progressOf(weekly, await weekRows(env, userId, week)) < weekly.target) throw new HttpError(409, "Finish the quest first.");
    // The row can be added only once, and the Orbs follow only when it was.
    const [added] = await env.DB.batch([
      env.DB.prepare("INSERT OR IGNORE INTO quest_week(user_id,week,quest) VALUES (?,?,?)").bind(userId, week, weekly.id),
      env.DB.prepare("UPDATE users SET orbs=orbs+? WHERE id=? AND changes()>0").bind(weekly.orbs, userId),
      env.DB.prepare("INSERT INTO orb_log(user_id,delta,reason,at) SELECT ?1,?2,?3,?4 WHERE changes()>0").bind(userId, weekly.orbs, "quest:" + weekly.id, at),
    ]);
    if (added.meta.changes !== 1) throw new HttpError(409, "You already claimed this one this week.");
    return questState(env, userId, at);
  }
  const quest = questsFor(day).find((q) => q.id === questId);
  if (!quest) throw new HttpError(404, "That quest is not on today's list.");
  const row = await env.DB.prepare("SELECT * FROM quest_day WHERE user_id=? AND day=?").bind(userId, day).first();
  if (!row || progressOf(quest, [row]) < quest.target) throw new HttpError(409, "Finish the quest first.");
  const old = row.claimed;
  const claimed = parse(old, []);
  if (claimed.includes(quest.id)) throw new HttpError(409, "You already claimed this one today.");
  const next = JSON.stringify([...claimed, quest.id]);
  const [, set] = await env.DB.batch([
    env.DB.prepare("UPDATE users SET orbs=orbs+?1 WHERE id=?2 AND EXISTS(SELECT 1 FROM quest_day WHERE user_id=?2 AND day=?3 AND claimed=?4)").bind(quest.orbs, userId, day, old),
    env.DB.prepare("UPDATE quest_day SET claimed=?1 WHERE user_id=?2 AND day=?3 AND claimed=?4").bind(next, userId, day, old),
    env.DB.prepare("INSERT INTO orb_log(user_id,delta,reason,at) SELECT ?1,?2,?3,?4 WHERE changes()>0").bind(userId, quest.orbs, "quest:" + quest.id, at),
  ]);
  if (set.meta.changes !== 1) throw new HttpError(409, "You already claimed this one today.");
  return questState(env, userId, at);
}

// ---- shop ----

export const equippedOf = (text) => { const v = parse(text, {}); return v && typeof v === "object" && !Array.isArray(v) ? v : {}; };
const KINDS = new Set(["decoration", "nameplate", "frame", "effect"]);

export async function shopState(env, userId) {
  const [me, owned] = await Promise.all([
    env.DB.prepare("SELECT orbs,equipped FROM users WHERE id=?").bind(userId).first(),
    env.DB.prepare("SELECT item,variant FROM inventory WHERE user_id=? ORDER BY acquired_at").bind(userId).all(),
  ]);
  return {orbs: me?.orbs || 0, equipped: equippedOf(me?.equipped), owned: owned.results, items: SHOP.map((i) => ({id: i.id, kind: i.kind, price: i.price, variants: i.variants, ...(i.scene ? {scene: i.scene} : {}), ...(i.effect ? {effect: i.effect} : {})}))};
}

export async function buy(env, userId, itemId, variant, at, HttpError) {
  const item = SHOP.find((i) => i.id === itemId);
  if (!item || !item.variants.includes(variant)) throw new HttpError(404, "That item is not in the shop.");
  const [spent, , ] = await env.DB.batch([
    env.DB.prepare("UPDATE users SET orbs=orbs-?1 WHERE id=?2 AND orbs>=?1 AND NOT EXISTS(SELECT 1 FROM inventory WHERE user_id=?2 AND item=?3 AND variant=?4)").bind(item.price, userId, item.id, variant),
    env.DB.prepare("INSERT INTO inventory(user_id,item,variant,acquired_at) SELECT ?1,?2,?3,?4 WHERE changes()>0").bind(userId, item.id, variant, at),
    env.DB.prepare("INSERT INTO orb_log(user_id,delta,reason,at) SELECT ?1,?2,?3,?4 WHERE changes()>0").bind(userId, -item.price, "buy:" + item.id + ":" + variant, at),
  ]);
  if (spent.meta.changes !== 1) {
    const have = await env.DB.prepare("SELECT 1 AS x FROM inventory WHERE user_id=? AND item=? AND variant=?").bind(userId, item.id, variant).first();
    throw new HttpError(409, have ? "You already own this." : "Not enough Orbs yet.");
  }
  return shopState(env, userId);
}

export async function equip(env, userId, kind, itemId, variant, HttpError) {
  if (!KINDS.has(kind)) throw new HttpError(400, "Unknown kind.");
  const me = await env.DB.prepare("SELECT equipped FROM users WHERE id=?").bind(userId).first();
  const worn = equippedOf(me?.equipped);
  if (itemId === null || itemId === undefined) delete worn[kind];
  else {
    const item = SHOP.find((i) => i.id === itemId && i.kind === kind);
    if (!item || !item.variants.includes(variant)) throw new HttpError(404, "That item is not in the shop.");
    const own = await env.DB.prepare("SELECT 1 AS x FROM inventory WHERE user_id=? AND item=? AND variant=?").bind(userId, itemId, variant).first();
    if (!own) throw new HttpError(403, "You do not own this yet.");
    worn[kind] = itemId + ":" + variant;
  }
  await env.DB.prepare("UPDATE users SET equipped=? WHERE id=?").bind(JSON.stringify(worn), userId).run();
  return shopState(env, userId);
}
