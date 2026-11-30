// Groups like Discord servers: members, text channels and voice channels.
//
// A voice channel is a listening room. The first person in is the host: they pick the songs (a song, a playlist, or what
// the app suggests when the queue runs out) and everyone in the room hears them in step. Others can ask for songs; the host
// accepts or turns them down. When the host leaves the music stops; if they are not back within five minutes the next
// person (by when they came in) becomes the host. A person is in one voice channel at a time, on one device: joining from
// another device takes the place over, and the first device notices on its next poll.
//
// Playback is shared as a clock: the current track and the server time (ms) at which it would have been at 0:00, or the
// position it was paused at. Every device works out where to be from that, so nobody has to send positions around.

const PERSON = "u.id,u.username,u.display_name,u.bio,u.equipped,u.avatar_set,u.avatar_version,u.banner_set,u.banner_version";
const MAX_GROUPS = 30;
const MAX_MEMBERS = 50;
const MAX_CHANNELS = 20;
const MAX_QUEUE = 200;
// A device that has not polled for this long has left (closed the app, lost the network).
const STALE = 45;
const idPattern = /^[0-9a-f]{32}$/;
const devicePattern = /^[A-Za-z0-9_-]{8,64}$/;

export async function groupRoute(request, env, user, path, url, h) {
  const {reply, json, rate, HttpError, now, str} = h;
  const grace = Number(env.VOICE_GRACE) > 0 ? Number(env.VOICE_GRACE) : 300;
  const nameOf = (value, what) => {
    const name = str(value).replace(/\s+/g, " ").trim().slice(0, 60);
    if (!name) throw new HttpError(400, `Give the ${what} a name.`);
    return name;
  };
  const newId = () => crypto.randomUUID().replaceAll("-", "");

  async function membership(groupId) {
    if (!idPattern.test(groupId)) throw new HttpError(404, "Not found.");
    const group = await env.DB.prepare("SELECT g.* FROM groups g JOIN group_members m ON m.group_id=g.id WHERE g.id=? AND m.user_id=?").bind(groupId, user.id).first();
    if (!group) throw new HttpError(404, "That group is gone, or you are not in it.");
    return group;
  }
  async function channelOf(channelId, kind) {
    if (!idPattern.test(channelId)) throw new HttpError(404, "Not found.");
    const channel = await env.DB.prepare("SELECT c.*,g.owner FROM channels c JOIN groups g ON g.id=c.group_id JOIN group_members m ON m.group_id=c.group_id WHERE c.id=? AND m.user_id=?")
      .bind(channelId, user.id).first();
    if (!channel) throw new HttpError(404, "That channel is gone, or you are not in its group.");
    if (kind && channel.kind !== kind) throw new HttpError(400, kind === "voice" ? "That is not a voice channel." : "That is not a text channel.");
    return channel;
  }
  const ownerOnly = (group) => { if (group.owner !== user.id) throw new HttpError(403, "Only the group's owner can do that."); };

  // Everything a group page needs: the groups, their members, channels, and who is in which voice channel.
  async function overview() {
    const stamp = now();
    const groups = (await env.DB.prepare("SELECT g.* FROM groups g JOIN group_members m ON m.group_id=g.id WHERE m.user_id=? ORDER BY m.joined_at").bind(user.id).all()).results;
    if (!groups.length) return {groups:[], voice:null};
    const ids = groups.map((g) => g.id);
    const marks = ids.map(() => "?").join(",");
    const members = (await env.DB.prepare(`SELECT m.group_id,m.joined_at,${PERSON} FROM group_members m JOIN users u ON u.id=m.user_id WHERE m.group_id IN (${marks}) ORDER BY m.joined_at`).bind(...ids).all()).results;
    const channels = (await env.DB.prepare(`SELECT c.*,(SELECT COALESCE(MAX(x.id),0) FROM channel_messages x WHERE x.channel_id=c.id) AS last FROM channels c WHERE c.group_id IN (${marks}) ORDER BY c.position,c.created_at`).bind(...ids).all()).results;
    const voice = (await env.DB.prepare(`SELECT p.channel_id,p.user_id,p.joined_at,r.host FROM voice_presence p JOIN channels c ON c.id=p.channel_id LEFT JOIN voice_rooms r ON r.channel_id=p.channel_id WHERE c.group_id IN (${marks}) AND p.seen_at>? ORDER BY p.joined_at`).bind(...ids, stamp - STALE).all()).results;
    const mine = await env.DB.prepare("SELECT channel_id,device FROM voice_presence WHERE user_id=? AND seen_at>?").bind(user.id, stamp - STALE).first();
    return {
      groups: groups.map((g) => ({
        id: g.id, name: g.name, owner: g.owner, mine: g.owner === user.id,
        members: members.filter((m) => m.group_id === g.id).map((m) => ({...h.person(m), joined_at: m.joined_at})),
        channels: channels.filter((c) => c.group_id === g.id).map((c) => ({
          id: c.id, kind: c.kind, name: c.name, last: c.last,
          voice: c.kind === "voice" ? voice.filter((v) => v.channel_id === c.id).map((v) => ({id: v.user_id, host: v.host === v.user_id})) : undefined,
        })),
      })),
      voice: mine ? {channel: mine.channel_id, device: mine.device} : null,
    };
  }

  if (path === "/groups" && request.method === "GET") return reply(await overview());

  if (path === "/groups" && request.method === "POST") {
    await rate(env, request, "group", 20, user.id);
    const name = nameOf((await json(request)).name, "group");
    const count = await env.DB.prepare("SELECT COUNT(*) AS n FROM group_members WHERE user_id=?").bind(user.id).first();
    if (count.n >= MAX_GROUPS) throw new HttpError(409, `You can be in up to ${MAX_GROUPS} groups.`);
    const id = newId();
    const stamp = now();
    await env.DB.batch([
      env.DB.prepare("INSERT INTO groups(id,name,owner,created_at) VALUES (?,?,?,?)").bind(id, name, user.id, stamp),
      env.DB.prepare("INSERT INTO group_members(group_id,user_id,joined_at) VALUES (?,?,?)").bind(id, user.id, stamp),
      env.DB.prepare("INSERT INTO channels(id,group_id,kind,name,position,created_at) VALUES (?,?,'text','general',0,?)").bind(newId(), id, stamp),
      env.DB.prepare("INSERT INTO channels(id,group_id,kind,name,position,created_at) VALUES (?,?,'voice','Music',1,?)").bind(newId(), id, stamp),
    ]);
    return reply({...(await overview()), created: id});
  }

  const group = path.match(/^\/groups\/([0-9a-f]{32})$/);
  if (group && request.method === "PATCH") {
    const row = await membership(group[1]);
    ownerOnly(row);
    await env.DB.prepare("UPDATE groups SET name=? WHERE id=?").bind(nameOf((await json(request)).name, "group"), row.id).run();
    return reply(await overview());
  }
  if (group && request.method === "DELETE") {
    const row = await membership(group[1]);
    ownerOnly(row);
    await removeChannelMedia(`SELECT media_key FROM channel_messages WHERE media_key IS NOT NULL AND channel_id IN (SELECT id FROM channels WHERE group_id=?)`, row.id);
    await env.DB.batch(cascade("SELECT id FROM channels WHERE group_id=?", row.id).concat([
      env.DB.prepare("DELETE FROM channels WHERE group_id=?").bind(row.id),
      env.DB.prepare("DELETE FROM group_members WHERE group_id=?").bind(row.id),
      env.DB.prepare("DELETE FROM groups WHERE id=?").bind(row.id),
    ]));
    return reply(await overview());
  }

  // Add a friend to the group (any member can add their own friends).
  const members = path.match(/^\/groups\/([0-9a-f]{32})\/members$/);
  if (members && request.method === "POST") {
    await rate(env, request, "group-add", 60, user.id);
    const row = await membership(members[1]);
    const other = str((await json(request)).id);
    const link = h.uuidPattern.test(other) ? await h.friendship(env, user.id, other) : null;
    if (link?.status !== "accepted") throw new HttpError(403, "You can add your friends to a group.");
    const count = await env.DB.prepare("SELECT COUNT(*) AS n FROM group_members WHERE group_id=?").bind(row.id).first();
    if (count.n >= MAX_MEMBERS) throw new HttpError(409, `A group can have up to ${MAX_MEMBERS} people.`);
    await env.DB.prepare("INSERT OR IGNORE INTO group_members(group_id,user_id,joined_at) VALUES (?,?,?)").bind(row.id, other, now()).run();
    return reply(await overview());
  }
  // Leave a group, or (owner only) remove someone from it. An owner who leaves hands the group to the longest member.
  const member = path.match(/^\/groups\/([0-9a-f]{32})\/members\/([0-9a-f-]{36})$/);
  if (member && request.method === "DELETE") {
    const row = await membership(member[1]);
    const target = member[2];
    if (target !== user.id) ownerOnly(row);
    await env.DB.batch([
      env.DB.prepare("DELETE FROM group_members WHERE group_id=? AND user_id=?").bind(row.id, target),
      env.DB.prepare("DELETE FROM voice_presence WHERE user_id=? AND channel_id IN (SELECT id FROM channels WHERE group_id=?)").bind(target, row.id),
    ]);
    if (target === row.owner) {
      const next = await env.DB.prepare("SELECT user_id FROM group_members WHERE group_id=? ORDER BY joined_at LIMIT 1").bind(row.id).first();
      if (next) await env.DB.prepare("UPDATE groups SET owner=? WHERE id=?").bind(next.user_id, row.id).run();
      else {
        await env.DB.batch(cascade("SELECT id FROM channels WHERE group_id=?", row.id).concat([
          env.DB.prepare("DELETE FROM channels WHERE group_id=?").bind(row.id),
          env.DB.prepare("DELETE FROM groups WHERE id=?").bind(row.id),
        ]));
      }
    }
    return reply(await overview());
  }

  const channels = path.match(/^\/groups\/([0-9a-f]{32})\/channels$/);
  if (channels && request.method === "POST") {
    await rate(env, request, "channel", 60, user.id);
    const row = await membership(channels[1]);
    ownerOnly(row);
    const input = await json(request);
    const kind = input.kind === "voice" ? "voice" : "text";
    const count = await env.DB.prepare("SELECT COUNT(*) AS n, COALESCE(MAX(position),0) AS last FROM channels WHERE group_id=?").bind(row.id).first();
    if (count.n >= MAX_CHANNELS) throw new HttpError(409, `A group can have up to ${MAX_CHANNELS} channels.`);
    const name = kind === "text" ? nameOf(input.name, "channel").toLowerCase().replace(/\s+/g, "-") : nameOf(input.name, "channel");
    await env.DB.prepare("INSERT INTO channels(id,group_id,kind,name,position,created_at) VALUES (?,?,?,?,?,?)").bind(newId(), row.id, kind, name, count.last + 1, now()).run();
    return reply(await overview());
  }
  const channel = path.match(/^\/channels\/([0-9a-f]{32})$/);
  if (channel && (request.method === "PATCH" || request.method === "DELETE")) {
    const row = await channelOf(channel[1]);
    if (row.owner !== user.id) throw new HttpError(403, "Only the group's owner can do that.");
    if (request.method === "PATCH") {
      const name = nameOf((await json(request)).name, "channel");
      await env.DB.prepare("UPDATE channels SET name=? WHERE id=?").bind(row.kind === "text" ? name.toLowerCase().replace(/\s+/g, "-") : name, row.id).run();
    } else {
      await removeChannelMedia("SELECT media_key FROM channel_messages WHERE media_key IS NOT NULL AND channel_id=?", row.id);
      await env.DB.batch(cascade("SELECT ?", row.id).concat([env.DB.prepare("DELETE FROM channels WHERE id=?").bind(row.id)]));
    }
    return reply(await overview());
  }

  // ---- Chat in a channel (text channels, and the chat beside a voice channel) ----
  const messages = path.match(/^\/channels\/([0-9a-f]{32})\/messages$/);
  if (messages) {
    const row = await channelOf(messages[1]);
    if (request.method === "GET") {
      const after = Number.parseInt(url.searchParams.get("after") || "0", 10) || 0;
      const {results} = await env.DB.prepare(
        `SELECT x.id AS message_id,x.sender,x.body,x.created_at,x.media_key,x.media_type,x.media_seconds,${PERSON} FROM channel_messages x JOIN users u ON u.id=x.sender WHERE x.channel_id=? AND x.id>? ORDER BY x.id DESC LIMIT 100`
      ).bind(row.id, after).all();
      return reply({messages: results.reverse().map((m) => ({id: m.message_id, mine: m.sender === user.id, sender: h.person(m), body: m.body, at: m.created_at, media: h.mediaOf(env, m)}))});
    }
    if (request.method === "POST") {
      await rate(env, request, "message", 150, user.id);
      const body = str((await json(request, 4096)).body).replace(/\r\n/g, "\n").trim();
      if (!body || body.length > 1000) throw new HttpError(400, "Write a message up to 1000 characters.");
      const saved = await env.DB.prepare("INSERT INTO channel_messages(channel_id,sender,body,created_at) VALUES (?,?,?,?) RETURNING id,created_at").bind(row.id, user.id, body, now()).first();
      return reply({id: saved.id, mine: true, body, at: saved.created_at, media: null});
    }
  }
  const media = path.match(/^\/channels\/([0-9a-f]{32})\/media$/);
  if (media && request.method === "POST") {
    await rate(env, request, "media", 60, user.id);
    const row = await channelOf(media[1]);
    if (!env.MEDIA) throw new HttpError(503, "Photos and voice messages are not available right now.");
    const kind = url.searchParams.get("kind");
    if (!(kind in h.MEDIA_LIMITS)) throw new HttpError(400, "Send a photo or a voice message.");
    const type = (request.headers.get("content-type") || "").split(";")[0].trim().toLowerCase();
    const data = await h.bytes(request, h.MEDIA_LIMITS[kind]);
    if (!data.length || (kind === "image" ? !h.imageMatches(type, data) : !h.voiceMatches(type, data))) {
      throw new HttpError(400, kind === "image" ? "Use a JPEG, PNG or WebP photo under 450 KB." : "That sound could not be read.");
    }
    const seconds = Math.min(180, Math.max(0, Math.round(Number(url.searchParams.get("seconds")) || 0)));
    if (kind === "voice" && !seconds) throw new HttpError(400, "A voice message needs its length.");
    const since = now() - h.MEDIA_DAYS * 86400;
    const used = await env.DB.prepare("SELECT (SELECT COALESCE(SUM(media_size),0) FROM messages WHERE sender=?1 AND media_key IS NOT NULL AND created_at>?2) + (SELECT COALESCE(SUM(media_size),0) FROM channel_messages WHERE sender=?1 AND media_key IS NOT NULL AND created_at>?2) AS n").bind(user.id, since).first();
    if (used.n + data.length > h.MEDIA_QUOTA) throw new HttpError(413, "You have used up your space for photos and voice messages. Older ones expire after " + h.MEDIA_DAYS + " days.");
    const key = newId();
    await env.MEDIA.put("chat/" + key, data, {httpMetadata: {contentType: type}});
    const saved = await env.DB.prepare("INSERT INTO channel_messages(channel_id,sender,body,created_at,media_key,media_type,media_seconds,media_size) VALUES (?,?,?,?,?,?,?,?) RETURNING id,created_at,media_key,media_type,media_seconds")
      .bind(row.id, user.id, h.MEDIA_WORDS[kind], now(), key, kind, seconds, data.length).first();
    return reply({id: saved.id, mine: true, body: h.MEDIA_WORDS[kind], at: saved.created_at, media: h.mediaOf(env, saved)});
  }

  // ---- Voice channels: listening rooms ----
  const voice = path.match(/^\/voice\/([0-9a-f]{32})(?:\/(join|leave|control|requests)(?:\/(\d{1,12}))?)?$/);
  if (voice) {
    const room = await channelOf(voice[1], "voice");
    const action = voice[2];
    const device = str(url.searchParams.get("device") || "");
    if (!devicePattern.test(device)) throw new HttpError(400, "Missing device.");
    if (action === "join" && request.method === "POST") {
      await rate(env, request, "voice-join", 120, user.id);
      const before = await env.DB.prepare("SELECT channel_id,joined_at FROM voice_presence WHERE user_id=?").bind(user.id).first();
      const stamp = now();
      // Moving devices within the same room keeps your place in line for hosting.
      const joined = before?.channel_id === room.id ? before.joined_at : Date.now(); // ms, so the order is exact
      await env.DB.prepare("INSERT INTO voice_presence(user_id,channel_id,device,joined_at,seen_at) VALUES (?,?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET channel_id=excluded.channel_id,device=excluded.device,joined_at=excluded.joined_at,seen_at=excluded.seen_at")
        .bind(user.id, room.id, device, joined, stamp).run();
      if (before && before.channel_id !== room.id) await settle(before.channel_id, true);
      await settle(room.id, true);
      return reply(await roomState(room.id, device));
    }
    if (action === "leave" && request.method === "POST") {
      // Only the device that holds the place can give it up, so a replaced device cannot pull the new one out.
      const left = await env.DB.prepare("DELETE FROM voice_presence WHERE user_id=? AND device=? RETURNING channel_id").bind(user.id, device).first();
      if (left) await settle(left.channel_id, true);
      return reply({ok: true});
    }
    if (action === "control" && request.method === "POST") {
      await rate(env, request, "voice-control", 600, user.id);
      const input = await json(request, 64_000);
      await control(room.id, device, input);
      return reply(await roomState(room.id, device));
    }
    if (action === "requests" && request.method === "POST" && !voice[3]) {
      await rate(env, request, "voice-request", 120, user.id);
      await requirePresent(room.id, device);
      const track = trackOf((await json(request, 8192)).track);
      if (!track) throw new HttpError(400, "That song cannot be played here.");
      const pending = await env.DB.prepare("SELECT COUNT(*) AS n FROM voice_requests WHERE channel_id=? AND user_id=?").bind(room.id, user.id).first();
      if (pending.n >= 5) throw new HttpError(409, "Wait for the host to answer your requests first.");
      await env.DB.prepare("INSERT INTO voice_requests(channel_id,user_id,track,created_at) VALUES (?,?,?,?)").bind(room.id, user.id, JSON.stringify(track), now()).run();
      await bump(room.id);
      return reply(await roomState(room.id, device));
    }
    if (action === "requests" && request.method === "POST" && voice[3]) {
      const host = await requireHost(room.id, device);
      const wanted = await env.DB.prepare("DELETE FROM voice_requests WHERE id=? AND channel_id=? RETURNING track").bind(Number(voice[3]), room.id).first();
      if (!wanted) throw new HttpError(404, "That request is gone.");
      if ((await json(request)).accept === true) {
        const state = parse(host.state);
        const track = JSON.parse(wanted.track);
        if (!state.track) Object.assign(state, {track, started_ms: Date.now(), paused_at_ms: null});
        else state.queue = (state.queue || []).concat([track]).slice(0, MAX_QUEUE);
        await save(room.id, state);
      } else await bump(room.id);
      return reply(await roomState(room.id, device));
    }
    if (!action && request.method === "GET") {
      // Long poll: answers when anything in the room changed since `version`, or after about 15 seconds. It also keeps
      // this device's place in the room alive.
      const since = Number.parseInt(url.searchParams.get("version") || "-1", 10);
      let state = null;
      for (let waited = 0; waited <= 15_000; waited += 1_500) {
        await env.DB.prepare("UPDATE voice_presence SET seen_at=? WHERE user_id=? AND device=? AND channel_id=?").bind(now(), user.id, device, room.id).run();
        await settle(room.id, false);
        state = await roomState(room.id, device);
        if (state.version !== since || !state.present) break;
        await new Promise((resolve) => setTimeout(resolve, 1_500));
      }
      return reply(state);
    }
  }
  return null;

  // ---- helpers ----
  function cascade(channelQuery, ...args) {
    const where = `channel_id IN (${channelQuery})`;
    return ["channel_messages", "voice_presence", "voice_rooms", "voice_requests"].map((table) => env.DB.prepare(`DELETE FROM ${table} WHERE ${where}`).bind(...args));
  }
  async function removeChannelMedia(query, ...args) {
    if (!env.MEDIA) return;
    const files = await env.DB.prepare(query).bind(...args).all();
    if (files.results.length) await env.MEDIA.delete(files.results.map((f) => "chat/" + f.media_key));
  }
  function parse(text) {
    try { return JSON.parse(text || "{}"); } catch { return {}; }
  }
  // A song both apps can play: a YouTube or YouTube Music video, with its details for showing it.
  function trackOf(input) {
    if (!input || typeof input !== "object") return null;
    const source = str(input.source);
    let video = null;
    try {
      const link = new URL(source);
      if (link.protocol === "https:" && /(^|\.)youtube\.com$/.test(link.hostname)) video = link.searchParams.get("v");
      else if (link.protocol === "https:" && link.hostname === "youtu.be") video = link.pathname.slice(1);
    } catch {}
    if (!video || !/^[A-Za-z0-9_-]{6,20}$/.test(video)) return null;
    const cover = str(input.cover);
    return {
      id: str(input.id).slice(0, 120) || "ytmusic:" + video,
      title: str(input.title).trim().slice(0, 300) || "Unknown song",
      artist: str(input.artist).trim().slice(0, 300),
      cover: /^https:\/\//i.test(cover) ? cover.slice(0, 2048) : null,
      duration: Number.isFinite(input.duration) && input.duration > 0 ? Math.min(input.duration, 86_400) : 0,
      source: "https://music.youtube.com/watch?v=" + video,
      platform: "ytmusic",
    };
  }
  async function bump(channelId) {
    await env.DB.prepare("INSERT INTO voice_rooms(channel_id,version) VALUES (?,1) ON CONFLICT(channel_id) DO UPDATE SET version=version+1").bind(channelId).run();
  }
  async function save(channelId, state, extra = "") {
    await env.DB.prepare(`INSERT INTO voice_rooms(channel_id,state,version) VALUES (?,?,1) ON CONFLICT(channel_id) DO UPDATE SET state=excluded.state,version=version+1${extra}`).bind(channelId, JSON.stringify(state)).run();
  }
  async function requirePresent(channelId, dev) {
    const here = await env.DB.prepare("SELECT 1 AS ok FROM voice_presence WHERE user_id=? AND device=? AND channel_id=?").bind(user.id, dev, channelId).first();
    if (!here) throw new HttpError(409, "Join the voice channel first.");
  }
  async function requireHost(channelId, dev) {
    await requirePresent(channelId, dev);
    const row = await env.DB.prepare("SELECT * FROM voice_rooms WHERE channel_id=?").bind(channelId).first();
    if (!row || row.host !== user.id) throw new HttpError(403, "Only the host picks the music.");
    return row;
  }

  // Who is in the room and who hosts it, worked out again on every visit: people who stopped polling are dropped, a host
  // who left pauses the music and has five minutes to come back, and then the next person in line takes over.
  async function settle(channelId, changed) {
    const stamp = now();
    const gone = await env.DB.prepare("DELETE FROM voice_presence WHERE channel_id=? AND seen_at<=? RETURNING user_id").bind(channelId, stamp - STALE).all();
    const present = (await env.DB.prepare("SELECT user_id FROM voice_presence WHERE channel_id=? ORDER BY joined_at,user_id").bind(channelId).all()).results.map((r) => r.user_id);
    const row = await env.DB.prepare("SELECT * FROM voice_rooms WHERE channel_id=?").bind(channelId).first();
    let host = row?.host || null;
    let leftAt = row?.host_left_at || null;
    let state = parse(row?.state);
    let dirty = changed || gone.results.length > 0;
    // A room that stood empty for longer than the grace time starts fresh for whoever comes in next.
    if (present.length && state.empty_since && stamp - state.empty_since >= grace) {
      state = {};
      host = null;
      leftAt = null;
      await env.DB.prepare("DELETE FROM voice_requests WHERE channel_id=?").bind(channelId).run();
      dirty = true;
    } else if (present.length && state.empty_since) {
      delete state.empty_since;
      dirty = true;
    } else if (!present.length && !state.empty_since && row) {
      state.empty_since = stamp;
      dirty = true;
    }
    if (!present.length && (!host || (leftAt && stamp - leftAt >= grace))) {
      // Everyone has gone: the next person to come in starts a fresh room.
      if (row && (row.host || row.state !== "{}")) {
        await env.DB.batch([
          env.DB.prepare("UPDATE voice_rooms SET host=NULL,host_left_at=NULL,state='{}',version=version+1 WHERE channel_id=?").bind(channelId),
          env.DB.prepare("DELETE FROM voice_requests WHERE channel_id=?").bind(channelId),
        ]);
      }
      return;
    }
    if (host && !present.includes(host)) {
      if (!leftAt) {
        leftAt = stamp;
        if (state.track && !state.paused_at_ms) state.paused_at_ms = Date.now();
        state.held = true;
        dirty = true;
      } else if (stamp - leftAt >= grace && present.length) {
        host = present[0];
        leftAt = null;
        delete state.held;
        dirty = true;
      }
    } else if (host && leftAt) {
      // The host came back in time: the music carries on where it stopped.
      leftAt = null;
      if (state.held && state.paused_at_ms) {
        state.started_ms += Date.now() - state.paused_at_ms;
        state.paused_at_ms = null;
      }
      delete state.held;
      dirty = true;
    } else if (!host && present.length) {
      host = present[0];
      dirty = true;
    }
    if (!dirty) return;
    await env.DB.prepare("INSERT INTO voice_rooms(channel_id,host,host_left_at,state,version) VALUES (?,?,?,?,1) ON CONFLICT(channel_id) DO UPDATE SET host=excluded.host,host_left_at=excluded.host_left_at,state=excluded.state,version=version+1")
      .bind(channelId, host, leftAt, JSON.stringify(state)).run();
  }

  async function control(channelId, dev, input) {
    const row = await requireHost(channelId, dev);
    const state = parse(row.state);
    state.queue ||= [];
    const nowMs = Date.now();
    const tracks = Array.isArray(input.tracks) ? input.tracks.map(trackOf).filter(Boolean).slice(0, MAX_QUEUE) : [];
    const start = (track) => Object.assign(state, {track, started_ms: nowMs, paused_at_ms: null});
    switch (input.action) {
      case "play": // A song or a whole playlist: the first plays now, the rest become the queue.
        if (!tracks.length) throw new HttpError(400, "Pick a song to play.");
        start(tracks[0]);
        state.queue = tracks.slice(1);
        break;
      case "enqueue":
        if (!tracks.length) throw new HttpError(400, "Pick a song to add.");
        if (!state.track) { start(tracks[0]); state.queue = state.queue.concat(tracks.slice(1)).slice(0, MAX_QUEUE); }
        else state.queue = state.queue.concat(tracks).slice(0, MAX_QUEUE);
        break;
      case "next": {
        // The host's app sends songs in the same style along with "next", used when the queue has run out.
        const expected = str(input.current);
        if (expected && state.track && state.track.id !== expected) break; // someone already moved on
        const next = state.queue.shift() || tracks[0];
        if (next) { start(next); if (!state.queue.length && tracks.length > 1) state.queue = tracks.slice(1); }
        else Object.assign(state, {track: null, started_ms: 0, paused_at_ms: null});
        break;
      }
      case "pause":
        if (state.track && !state.paused_at_ms) state.paused_at_ms = nowMs;
        break;
      case "resume":
        if (state.track && state.paused_at_ms) { state.started_ms += nowMs - state.paused_at_ms; state.paused_at_ms = null; }
        break;
      case "seek": {
        const position = Math.max(0, Number(input.position_ms) || 0);
        if (state.track) { state.started_ms = (state.paused_at_ms || nowMs) - position; }
        break;
      }
      case "remove": {
        const index = Number(input.index);
        if (Number.isInteger(index) && index >= 0 && index < state.queue.length) state.queue.splice(index, 1);
        break;
      }
      default:
        throw new HttpError(400, "Unknown action.");
    }
    delete state.held;
    await save(channelId, state);
  }

  async function roomState(channelId, dev) {
    const row = await env.DB.prepare("SELECT * FROM voice_rooms WHERE channel_id=?").bind(channelId).first();
    const people = (await env.DB.prepare(`SELECT p.joined_at,${PERSON} FROM voice_presence p JOIN users u ON u.id=p.user_id WHERE p.channel_id=? ORDER BY p.joined_at,p.user_id`).bind(channelId).all()).results;
    const mine = await env.DB.prepare("SELECT channel_id,device FROM voice_presence WHERE user_id=?").bind(user.id).first();
    const host = row?.host || null;
    const requests = (await env.DB.prepare(`SELECT q.id AS request_id,q.user_id,q.track,q.created_at,${PERSON} FROM voice_requests q JOIN users u ON u.id=q.user_id WHERE q.channel_id=? ORDER BY q.id`).bind(channelId).all()).results
      .filter((q) => host === user.id || q.user_id === user.id)
      .map((q) => ({id: q.request_id, from: h.person(q), track: JSON.parse(q.track), at: q.created_at}));
    const state = parse(row?.state);
    return {
      version: row?.version || 0,
      now_ms: Date.now(),
      host,
      host_left_at: row?.host_left_at || null,
      grace,
      present: mine?.channel_id === channelId && mine.device === dev,
      // Your place is now on another device (or in another room): this device should leave the room.
      replaced: !!mine && (mine.device !== dev || mine.channel_id !== channelId) ? {channel: mine.channel_id} : null,
      members: people.map((p) => ({...h.person(p), joined_at: p.joined_at, host: p.id === host})),
      track: state.track || null,
      queue: state.queue || [],
      started_ms: state.started_ms || 0,
      paused_at_ms: state.paused_at_ms || null,
      requests,
    };
  }
}
