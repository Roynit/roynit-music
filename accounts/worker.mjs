import { scrypt, timingSafeEqual } from "node:crypto";
import { Buffer } from "node:buffer";
import { connect } from "cloudflare:sockets";
import { credit, questState, claim, shopState, buy, equip, equippedOf, SCENES } from "./shop.mjs";
import { groupRoute } from "./groups.mjs";

const encoder = new TextEncoder();
const DAY = 86_400;
const PREFIX = "/api/account";
const now = () => Math.floor(Date.now() / 1000);
const hex = (bytes) => Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, "0")).join("");
const random = () => hex(crypto.getRandomValues(new Uint8Array(32)));
const digest = async (text) => hex(await crypto.subtle.digest("SHA-256", encoder.encode(text)));
const publicUser = ({id, email, username, display_name, google_subject, password, orbs, taste_open, email_verified, bio, birthday, equipped, avatar_set, avatar_version, banner_set, banner_version, created_at}, base) => ({
  id, email, username, display_name, provider: google_subject ? "google" : "password",
  has_password: !!password, has_google: !!google_subject, orbs: orbs || 0, share_taste: taste_open === 1, email_verified: !!email_verified,
  bio: bio || "", birthday: birthday || "", equipped: equippedOf(equipped), created_at,
  // The version in the URL changes with every upload, so browsers and the app can cache it forever.
  avatar_url: avatar_set ? base + "/avatar/" + id + "?v=" + avatar_version : null,
  banner_url: banner_set ? base + "/banner/" + id + "?v=" + banner_version : null,
});
const reply = (body, status = 200) => Response.json(body, {
  status, headers: { "cache-control": "no-store", "x-content-type-options": "nosniff" },
});
class HttpError extends Error {
  constructor(status, message) { super(message); this.status = status; }
}
async function json(request, limit = 8192) {
  if (!request.headers.get("content-type")?.startsWith("application/json") || !request.body) {
    throw new HttpError(400, "Expected JSON");
  }
  const reader = request.body.getReader();
  const decoder = new TextDecoder("utf-8", {fatal:true});
  let size = 0;
  let text = "";
  try {
    while (true) {
      const {done, value} = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > limit) { await reader.cancel(); throw new HttpError(413, "Request is too large"); }
      text += decoder.decode(value, {stream:true});
    }
    const value = JSON.parse(text + decoder.decode());
    if (!value || typeof value !== "object" || Array.isArray(value)) throw Error();
    return value;
  } catch (error) {
    if (error instanceof HttpError) throw error;
    throw new HttpError(400, "Invalid JSON");
  }
}
async function bytes(request, limit) {
  if (!request.body) throw new HttpError(400, "Expected an image");
  const reader = request.body.getReader();
  const chunks = [];
  let size = 0;
  while (true) {
    const {done, value} = await reader.read();
    if (done) break;
    size += value.byteLength;
    if (size > limit) { await reader.cancel(); throw new HttpError(413, "That image is too large."); }
    chunks.push(value);
  }
  const out = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) { out.set(chunk, at); at += chunk.byteLength; }
  return out;
}
// Trust the bytes, not the header: a file must start like the image type it claims to be.
function imageMatches(type, data) {
  const start = (...values) => values.every((value, i) => data[i] === value);
  if (type === "image/jpeg") return start(0xff, 0xd8, 0xff);
  if (type === "image/png") return start(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a);
  return type === "image/webp" && start(0x52, 0x49, 0x46, 0x46) && data[8] === 0x57 && data[9] === 0x45 && data[10] === 0x42 && data[11] === 0x50;
}
async function avatar(id, env, table = "avatars") {
  if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(id)) throw new HttpError(404, "Not found.");
  const row = await env.DB.prepare("SELECT content_type,data FROM " + table + " WHERE user_id=?").bind(id).first();
  if (!row) throw new HttpError(404, "Not found.");
  return new Response(new Uint8Array(row.data), { headers: {
    "content-type": row.content_type, "cache-control": "public, max-age=31536000, immutable",
    "x-content-type-options": "nosniff", "content-security-policy": "default-src 'none'",
    "cross-origin-resource-policy": "cross-origin",
  }});
}
function passwordHash(password, salt) {
  return new Promise((resolve, reject) => {
    scrypt(password, salt, 32, { N: 32768, r: 8, p: 3, maxmem: 64 * 1024 * 1024 }, (error, key) => {
      if (error) reject(error);
      else resolve(hex(key));
    });
  });
}
function equal(a, b) {
  const left = Buffer.from(a, "hex");
  const right = Buffer.from(b, "hex");
  return left.length === right.length && timingSafeEqual(left, right);
}
const str = (value) => typeof value === "string" ? value : "";
const emailPattern = /^[^\s@]+@[^\s@]+\.[^\s@]+$/u;
const tokenPattern = /^[0-9a-f]{64}$/;
const usernameOf = (value) => { const name = str(value).trim().replace(/^@/, "").toLowerCase(); return /^[a-z0-9_]{3,24}$/.test(name) ? name : ""; };
async function rate(env, request, scope, max, identifier = "") {
  const stamp = now();
  const ip = request.headers.get("cf-connecting-ip") || "local";
  const bucket = await digest(scope + ":" + (identifier || ip));
  const row = await env.DB.prepare(
    "INSERT INTO auth_limits VALUES (?,1,?) ON CONFLICT(bucket) DO UPDATE SET count=CASE WHEN expires_at<=? THEN 1 ELSE count+1 END,expires_at=CASE WHEN expires_at<=? THEN excluded.expires_at ELSE expires_at END RETURNING count"
  ).bind(bucket, stamp + 600, stamp, stamp).first();
  if (row.count > max) throw new HttpError(429, "Too many attempts. Try again later.");
}
async function session(env, user) {
  const token = random();
  await env.DB.prepare("INSERT INTO sessions VALUES (?,?,?)")
    .bind(await digest(token), user.id, now() + 30 * DAY).run();
  return reply({ token, account: publicUser(user, env.PUBLIC_BASE) });
}
async function authenticate(request, env) {
  const token = request.headers.get("authorization")?.match(/^Bearer ([0-9a-f]{64})$/)?.[1];
  if (!token) throw new HttpError(401,"Sign in to continue.");
  const hash = await digest(token);
  const user = await env.DB.prepare("SELECT users.* FROM sessions JOIN users ON users.id=sessions.user_id WHERE token_hash=? AND expires_at>?")
    .bind(hash, now()).first();
  if (!user) throw new HttpError(401,"Session expired. Sign in again.");
  return {user, hash};
}
async function credentials(request, env, register) {
  await rate(env, request, register ? "register" : "login", register ? Number(env.REGISTER_LIMIT) || 8 : 25);
  const body = await json(request);
  const password = str(body.password);
  if (password.length > 128 || !password) throw new HttpError(400,"Invalid password.");
  if (register) {
    const email = str(body.email).trim().toLowerCase();
    const username = str(body.username).trim().toLowerCase();
    if (email.length > 254 || !emailPattern.test(email) || !/^[a-z0-9_]{3,24}$/.test(username) || password.length < 6) {
      throw new HttpError(400,"Use a valid email, a 3–24 character username and at least 6 password characters.");
    }
    const salt = random();
    const hash = await passwordHash(password, salt);
    const user = await env.DB.prepare(
      "INSERT OR IGNORE INTO users(id,email,username,display_name,password,created_at,email_verified) VALUES (?,?,?,?,?,?,?) RETURNING *"
    ).bind(crypto.randomUUID(), email, username, username, "scrypt:"+salt+":"+hash, now(), mailReady(env) ? 0 : 1).first();
    if (!user) throw new HttpError(409,"That email or username is already in use.");
    if (!user.email_verified) {
      try { await issueEmailCode(env, user); } catch (error) { console.error("Verification email failed", error?.code || error?.name); }
    }
    return session(env, user);
  }
  const login = str(body.login).trim().toLowerCase();
  if (!login || login.length > 254) throw new HttpError(400, "Enter your email or username.");
  await rate(env, request, "identity", 12, login);
  const user = await env.DB.prepare("SELECT * FROM users WHERE password IS NOT NULL AND (email=? OR username=?)")
    .bind(login,login).first();
  const [scheme, salt, expected] = user?.password.split(":") || ["scrypt", "0".repeat(64), "0".repeat(64)];
  const actual = await passwordHash(password, salt);
  if (!user || scheme !== "scrypt" || !equal(actual, expected)) throw new HttpError(401,"Email, username or password is incorrect.");
  return session(env,user);
}
export default {
  async fetch(request, env, ctx) {
    try {
      return await route(request, env, ctx);
    } catch (error) {
      if (error instanceof HttpError) return reply({error:error.message}, error.status);
      console.error("Roynit account request failed", error.name);
      return reply({error:"Account service unavailable."}, 500);
    }
  },
};
async function googleBegin(request, env) {
  if (!env.GOOGLE_CLIENT_ID || !env.GOOGLE_CLIENT_SECRET) throw new HttpError(503,"Google sign-in is not configured.");
  await rate(env,request,"google",12);
  const state = random();
  const pickup = random();
  const verifier = random();
  const challenge = btoa(String.fromCharCode(...new Uint8Array(await crypto.subtle.digest("SHA-256",encoder.encode(verifier)))))
    .replaceAll("+","-").replaceAll("/","_").replace(/=+$/,"");
  const url = new URL("https://accounts.google.com/o/oauth2/v2/auth");
  url.search = new URLSearchParams({
    client_id:env.GOOGLE_CLIENT_ID, redirect_uri:env.PUBLIC_BASE+"/google/callback",
    response_type:"code", scope:"openid email profile", state,
    code_challenge:challenge, code_challenge_method:"S256", prompt:"select_account",
  });
  await env.DB.prepare("INSERT INTO google_attempts(state_hash,pickup_hash,verifier,expires_at) VALUES (?,?,?,?)")
    .bind(await digest(state),await digest(pickup),verifier,now()+600).run();
  return reply({url:url.href,pickup});
}
function oauthPage(success, linked = false) {
  const heading = linked ? (success ? "Account linked" : "Linking was not completed")
    : success ? "You’re signed in" : "Sign-in was not completed";
  return new Response('<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Roynit ID</title><style>body{background:#101014;color:#f9f8ff;font:16px system-ui;display:grid;place-items:center;min-height:90vh}main{padding:3rem;border:1px solid #313039;border-radius:24px;background:#1b1922}small{color:#beabed}</style><main><small>ROYNIT ID</small><h1>'+heading+'</h1><p>You can close this tab and return to the app.</p></main></html>',{
    status:success ? 200 : 400,
    headers:{"content-type":"text/html; charset=utf-8","cache-control":"no-store",
      "referrer-policy":"no-referrer","content-security-policy":"default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'"},
  });
}
async function googleCallback(url, env) {
  const state = url.searchParams.get("state") || "";
  if (!tokenPattern.test(state)) return oauthPage(false);
  const hash = await digest(state);
  const attempt = await env.DB.prepare("UPDATE google_attempts SET status='exchanging' WHERE state_hash=? AND status='pending' AND expires_at>? RETURNING verifier")
    .bind(hash,now()).first();
  if (!attempt) return oauthPage(false);
  try {
    const code = url.searchParams.get("code");
    if (!code) return oauthPage(false);
    const response = await fetch("https://oauth2.googleapis.com/token", {
      method:"POST", body:new URLSearchParams({
        client_id:env.GOOGLE_CLIENT_ID,client_secret:env.GOOGLE_CLIENT_SECRET,
        code,code_verifier:attempt.verifier,grant_type:"authorization_code",redirect_uri:env.PUBLIC_BASE+"/google/callback",
      }),
    });
    if (!response.ok) return oauthPage(false);
    const {access_token} = await response.json();
    if (!access_token) return oauthPage(false);
    const identity = await fetch("https://openidconnect.googleapis.com/v1/userinfo",{
      headers:{authorization:"Bearer "+access_token},
    });
    if (!identity.ok) return oauthPage(false);
    const info = await identity.json();
    if (info.email_verified !== true || !str(info.sub) || !emailPattern.test(str(info.email))) return oauthPage(false);
    const stem = info.email.split("@")[0].toLowerCase().replace(/[^a-z0-9_]/g,"").slice(0,13) || "listener";
    const username = stem+"_"+random().slice(0,8);
    const id = crypto.randomUUID();
    const user = await env.DB.prepare(
      "INSERT INTO users(id,email,username,display_name,google_subject,created_at) VALUES (?,?,?,?,?,?) ON CONFLICT(google_subject) DO UPDATE SET email=excluded.email RETURNING id"
    ).bind(id,info.email,username,str(info.name).trim().slice(0,48)||username,info.sub,now()).first();
    await env.DB.prepare("UPDATE google_attempts SET status='ready',user_id=?,verifier='' WHERE state_hash=?")
      .bind(user.id,hash).run();
    return oauthPage(true);
  } finally {
    await env.DB.prepare("UPDATE google_attempts SET status='failed',verifier='' WHERE state_hash=? AND status='exchanging'")
      .bind(hash).run();
  }
}
async function googlePickup(request, env) {
  const {pickup} = await json(request);
  if (!tokenPattern.test(str(pickup))) throw new HttpError(400,"Invalid sign-in request.");
  const hash = await digest(pickup);
  const record = await env.DB.prepare("DELETE FROM google_attempts WHERE pickup_hash=? AND expires_at>? AND status='ready' RETURNING user_id")
    .bind(hash,now()).first();
  if (record) {
    const user = await env.DB.prepare("SELECT * FROM users WHERE id=?").bind(record.user_id).first();
    return session(env,user);
  }
  const attempt = await env.DB.prepare("SELECT status FROM google_attempts WHERE pickup_hash=? AND expires_at>?")
    .bind(hash,now()).first();
  if (!attempt || attempt.status === "failed") throw new HttpError(410,"Google sign-in expired or was cancelled.");
  return reply({pending:true},202);
}
function musicSnapshot(input) {
  if (!input || typeof input !== "object" || Array.isArray(input)
    || !input.tracks || typeof input.tracks !== "object" || Array.isArray(input.tracks)
    || !input.playlists || typeof input.playlists !== "object" || Array.isArray(input.playlists)
    || !Array.isArray(input.favorites) || !Array.isArray(input.history)) {
    throw new HttpError(400,"Invalid music library.");
  }
  if (Object.keys(input.tracks).length>3000 || Object.keys(input.playlists).length>250 || input.history.length>3000) {
    throw new HttpError(413,"Music library exceeds the sync limit.");
  }
  const tracks = Object.create(null);
  for (const [id, t] of Object.entries(input.tracks)) {
    if (!t || id !== t.id || !["youtube","ytmusic","soundcloud","spotify","deezer","apple","yandex","tidal","vk","tiktok"].includes(t.platform)
       || (typeof t.source !== "string" || !/^https:\/\//i.test(t.source))) continue;
    tracks[id] = {id,title:str(t.title).slice(0,512),artist:str(t.artist).slice(0,512),album:str(t.album).slice(0,512),
      duration:Number.isFinite(t.duration) && t.duration>=0 ? t.duration : 0,source:t.source.slice(0,2048),
      platform:t.platform,cover:/^https:\/\//i.test(str(t.cover)) ? t.cover.slice(0,2048) : null};
  }
  const playlists = Object.create(null);
  for (const [id,p] of Object.entries(input.playlists)) {
    if (p && p.id===id && Array.isArray(p.tracks)) {
      playlists[id]={id,name:str(p.name).slice(0,200),tracks:p.tracks.filter((id)=>typeof id==="string" && tracks[id]),
        cover:Number.isSafeInteger(p.cover) ? p.cover : 0};
    }
  }
  // The skin picked in Settings → Custom, shared by every device on the account; the newest pick wins.
  const p = input.prefs;
  const prefs = p && typeof p === "object" && typeof p.skin === "string" && /^[a-z-]{1,24}$/.test(p.skin) && Number.isSafeInteger(p.at)
    ? {skin:p.skin, effects:p.effects !== false, at:p.at, ...(typeof p.lang === "string" && /^[a-z]{0,2}$/.test(p.lang) ? {lang:p.lang} : {})} : undefined;
  return {prefs,tracks,playlists,favorites:input.favorites.filter((id)=>typeof id==="string" && tracks[id]),
    dislikes:(Array.isArray(input.dislikes) ? input.dislikes : []).filter((id)=>typeof id==="string" && tracks[id]).slice(0,2000),
    history:input.history.filter((event)=>event && typeof event.track_id==="string" && tracks[event.track_id] && Number.isSafeInteger(event.started_at))
      .map(({track_id,started_at})=>({track_id,started_at}))};
}
// ---- Linked provider accounts: the Worker keeps the refresh token, the app only ever receives short-lived access tokens ----
const PROVIDERS = {
  google: {
    auth:"https://accounts.google.com/o/oauth2/v2/auth", token:"https://oauth2.googleapis.com/token",
    identity:"https://openidconnect.googleapis.com/v1/userinfo", id:"GOOGLE_CLIENT_ID", secret:"GOOGLE_CLIENT_SECRET",
    scope:"openid email profile https://www.googleapis.com/auth/youtube.readonly",
    extra:{access_type:"offline", prompt:"consent", include_granted_scopes:"true"},
    label:(info)=>str(info.email),
  },
  spotify: {
    auth:"https://accounts.spotify.com/authorize", token:"https://accounts.spotify.com/api/token",
    identity:"https://api.spotify.com/v1/me", id:"SPOTIFY_CLIENT_ID", secret:"SPOTIFY_CLIENT_SECRET",
    scope:"playlist-read-private playlist-read-collaborative user-library-read",
    extra:{show_dialog:"true"},
    label:(info)=>str(info.display_name) || str(info.id),
  },
};
// OAUTH_TEST_BASE is only ever set by the local smoke test, which points the providers at a mock server.
const providerUrl = (env, name, key) => env.OAUTH_TEST_BASE ? env.OAUTH_TEST_BASE+"/"+name+"/"+key : PROVIDERS[name][key];
const configured = (env, name) => !!(env.LINK_KEY && env[PROVIDERS[name].id] && env[PROVIDERS[name].secret]);
const available = (env) => ({google:configured(env,"google"),spotify:configured(env,"spotify")});
async function linkKey(env) {
  const raw = env.LINK_KEY ? Buffer.from(env.LINK_KEY,"base64") : null;
  if (!raw || raw.length!==32) throw new HttpError(503,"Account linking is not configured.");
  return crypto.subtle.importKey("raw",raw,"AES-GCM",false,["encrypt","decrypt"]);
}
async function seal(env, text, aad) {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const sealed = await crypto.subtle.encrypt({name:"AES-GCM",iv,additionalData:encoder.encode(aad)},await linkKey(env),encoder.encode(text));
  return Buffer.concat([iv,Buffer.from(sealed)]).toString("base64");
}
async function unseal(env, value, aad) {
  const raw = Buffer.from(value,"base64");
  const plain = await crypto.subtle.decrypt({name:"AES-GCM",iv:raw.subarray(0,12),additionalData:encoder.encode(aad)},await linkKey(env),raw.subarray(12));
  return new TextDecoder().decode(plain);
}
async function linkList(env, user) {
  const {results} = await env.DB.prepare("SELECT provider,label,linked_at FROM links WHERE user_id=?").bind(user.id).all();
  return {links:results,available:available(env)};
}
async function linkStart(request, env, user, provider) {
  if (!configured(env,provider)) throw new HttpError(503,"This account cannot be linked yet. It has not been set up on the server.");
  await rate(env,request,"link",10,user.id);
  const config = PROVIDERS[provider];
  const state = random();
  const verifier = random();
  const challenge = btoa(String.fromCharCode(...new Uint8Array(await crypto.subtle.digest("SHA-256",encoder.encode(verifier)))))
    .replaceAll("+","-").replaceAll("/","_").replace(/=+$/,"");
  const url = new URL(providerUrl(env,provider,"auth"));
  url.search = new URLSearchParams({
    client_id:env[config.id], redirect_uri:env.PUBLIC_BASE+"/link/callback", response_type:"code", scope:config.scope,
    state, code_challenge:challenge, code_challenge_method:"S256", ...config.extra,
  });
  await env.DB.prepare("INSERT INTO link_attempts(state_hash,user_id,provider,verifier,expires_at) VALUES (?,?,?,?,?)")
    .bind(await digest(state),user.id,provider,verifier,now()+600).run();
  return reply({url:url.href});
}
async function providerToken(env, provider, fields) {
  const config = PROVIDERS[provider];
  try {
    return await fetch(providerUrl(env,provider,"token"),{method:"POST",body:new URLSearchParams({
      client_id:env[config.id], client_secret:env[config.secret], ...fields,
    })});
  } catch {
    throw new HttpError(502,"The provider is not responding. Try again soon.");
  }
}
async function linkCallback(url, env) {
  const state = url.searchParams.get("state") || "";
  if (!tokenPattern.test(state)) return oauthPage(false,true);
  const hash = await digest(state);
  const attempt = await env.DB.prepare("UPDATE link_attempts SET status='exchanging' WHERE state_hash=? AND status='pending' AND expires_at>? RETURNING user_id,provider,verifier")
    .bind(hash,now()).first();
  if (!attempt) return oauthPage(false,true);
  try {
    const code = url.searchParams.get("code");
    if (!code) return oauthPage(false,true);
    const response = await providerToken(env,attempt.provider,{
      grant_type:"authorization_code", code, code_verifier:attempt.verifier, redirect_uri:env.PUBLIC_BASE+"/link/callback",
    });
    if (!response.ok) return oauthPage(false,true);
    const {access_token, refresh_token} = await response.json();
    // Without a refresh token the app would lose access after an hour, so treat it as a failed link.
    if (!access_token || !refresh_token) return oauthPage(false,true);
    let label = "";
    let subject = "";
    try {
      const identity = await fetch(providerUrl(env,attempt.provider,"identity"),{headers:{authorization:"Bearer "+access_token}});
      if (identity.ok) {
        const info = await identity.json();
        label = PROVIDERS[attempt.provider].label(info).slice(0,120);
        subject = str(info.sub);
      }
    } catch {}
    // Linking Google also lets that Google account sign in to this Roynit ID, unless it already belongs to another one.
    if (attempt.provider === "google" && subject) {
      await env.DB.prepare("UPDATE users SET google_subject=?1 WHERE id=?2 AND google_subject IS NULL AND NOT EXISTS (SELECT 1 FROM users WHERE google_subject=?1)")
        .bind(subject,attempt.user_id).run();
    }
    await env.DB.prepare("INSERT INTO links(user_id,provider,label,refresh,linked_at) VALUES (?,?,?,?,?) ON CONFLICT(user_id,provider) DO UPDATE SET label=excluded.label,refresh=excluded.refresh,linked_at=excluded.linked_at")
      .bind(attempt.user_id,attempt.provider,label,await seal(env,refresh_token,attempt.user_id+":"+attempt.provider),now()).run();
    return oauthPage(true,true);
  } finally {
    await env.DB.prepare("DELETE FROM link_attempts WHERE state_hash=?").bind(hash).run();
  }
}
async function linkToken(request, env, user, provider) {
  await rate(env,request,"linktoken",60,user.id);
  const row = await env.DB.prepare("SELECT refresh FROM links WHERE user_id=? AND provider=?").bind(user.id,provider).first();
  if (!row) throw new HttpError(404,"This account is not linked.");
  const aad = user.id+":"+provider;
  const response = await providerToken(env,provider,{grant_type:"refresh_token",refresh_token:await unseal(env,row.refresh,aad)});
  if (!response.ok) {
    // The user revoked access (or the grant expired): drop the link so the app offers to connect again.
    if (response.status===400 || response.status===401) {
      await env.DB.prepare("DELETE FROM links WHERE user_id=? AND provider=?").bind(user.id,provider).run();
      throw new HttpError(409,"Access was revoked. Link the account again.");
    }
    throw new HttpError(502,"The provider is not responding. Try again soon.");
  }
  const {access_token, expires_in, refresh_token} = await response.json();
  if (!access_token) throw new HttpError(502,"The provider is not responding. Try again soon.");
  if (refresh_token) {
    await env.DB.prepare("UPDATE links SET refresh=? WHERE user_id=? AND provider=?").bind(await seal(env,refresh_token,aad),user.id,provider).run();
  }
  return reply({access_token,expires_in:Number.isFinite(expires_in) ? expires_in : 3600});
}
// ---- Forgot password: a 6-digit code emailed to the account, valid for 15 minutes ----
const RESET_SECONDS = 900;
const RESET_TRIES = 5;
// Mail can leave through Gmail SMTP (a Gmail address plus an app password), the Cloudflare Email binding, or,
// in local tests only, a table. Without any of them nothing is sent and signing up skips email verification.
const mailReady = (env) => !!(env.MAIL_TEST_OUTBOX || env.EMAIL || (env.GMAIL_USER && env.GMAIL_APP_PASSWORD));
async function smtpSend(env, to, subject, text) {
  const user = str(env.GMAIL_USER);
  const socket = connect({ hostname: env.SMTP_HOST || "smtp.gmail.com", port: Number(env.SMTP_PORT) || 465 },
    { secureTransport: env.SMTP_PLAIN ? "off" : "on" });
  const reader = socket.readable.getReader();
  const writer = socket.writable.getWriter();
  const decoder = new TextDecoder();
  let pending = "";
  // One complete server reply (it may span several lines; the last one has a space after the code).
  const read = async () => {
    for (;;) {
      const lines = pending.split("\r\n");
      const last = lines.slice(0, -1).findIndex((line) => /^\d{3}( |$)/.test(line));
      if (last >= 0) {
        pending = lines.slice(last + 1).join("\r\n");
        return Number(lines[last].slice(0, 3));
      }
      const { value, done } = await reader.read();
      if (done) throw new Error("smtp closed");
      pending += decoder.decode(value, { stream: true });
    }
  };
  const say = (line) => writer.write(encoder.encode(line + "\r\n"));
  const expect = async (code) => { if (await read() !== code) throw new Error("smtp refused"); };
  const run = async () => {
    await expect(220);
    await say("EHLO roynit.dangz.org"); await expect(250);
    await say("AUTH PLAIN " + btoa("\0" + user + "\0" + str(env.GMAIL_APP_PASSWORD))); await expect(235);
    await say("MAIL FROM:<" + user + ">"); await expect(250);
    await say("RCPT TO:<" + to + ">"); await expect(250);
    await say("DATA"); await expect(354);
    const body = btoa(String.fromCharCode(...encoder.encode(text))).replace(/.{76}/g, "$&\r\n");
    await say(["From: Roy Music <" + user + ">", "To: <" + to + ">", "Subject: " + subject, "Date: " + new Date().toUTCString(),
      "MIME-Version: 1.0", "Content-Type: text/plain; charset=utf-8", "Content-Transfer-Encoding: base64", "", body, "."].join("\r\n"));
    await expect(250);
    await say("QUIT");
  };
  let timer;
  try {
    await Promise.race([run(), new Promise((_, reject) => { timer = setTimeout(() => reject(new Error("smtp timeout")), 15000); })]);
  } finally {
    clearTimeout(timer);
    try { socket.close(); } catch {}
  }
}
async function sendMail(env, to, subject, text) {
  if (!emailPattern.test(to)) throw new HttpError(400, "That email address is not valid.");
  if (env.MAIL_TEST_OUTBOX) {
    await env.DB.prepare("INSERT INTO mail_outbox(to_address,subject,body,created_at) VALUES (?,?,?,?)").bind(to, subject, text, now()).run();
  } else if (env.GMAIL_USER && env.GMAIL_APP_PASSWORD) {
    await smtpSend(env, to, subject, text);
  } else if (env.EMAIL) {
    await env.EMAIL.send({ to, from: { email: env.MAIL_FROM || "no-reply@dangz.org", name: "Roy Music" }, subject, text });
  } else {
    throw new HttpError(503, "Email is not set up on this server.");
  }
}
const sixDigits = () => String(crypto.getRandomValues(new Uint32Array(1))[0] % 1_000_000).padStart(6, "0");
// A code for confirming the address on an account; only its hash is kept.
async function issueEmailCode(env, user) {
  const code = sixDigits();
  await env.DB.prepare("INSERT INTO email_codes(user_id,email,code_hash,expires_at,attempts) VALUES (?,?,?,?,0) ON CONFLICT(user_id) DO UPDATE SET email=excluded.email,code_hash=excluded.code_hash,expires_at=excluded.expires_at,attempts=0")
    .bind(user.id, user.email, await digest(user.id + ":email:" + code), now() + RESET_SECONDS).run();
  await sendMail(env, user.email, "Verify your Roy Music email",
    "Your Roy Music verification code is " + code + ".\n\nIt works for 15 minutes. If you did not create a Roy Music account, ignore this email.");
}
async function accountFor(env, login) {
  // An account that signs in with a password comes first when an email is shared with a Google account.
  return env.DB.prepare("SELECT * FROM users WHERE email=?1 OR username=?1 ORDER BY password IS NULL LIMIT 1").bind(login).first();
}
async function passwordForgot(request, env) {
  await rate(env, request, "forgot", Number(env.FORGOT_LIMIT) || 10);
  const login = str((await json(request)).login).trim().toLowerCase();
  if (!login || login.length > 254) throw new HttpError(400, "Enter your email or username.");
  await rate(env, request, "forgot-identity", 3, login);
  const user = await accountFor(env, login);
  if (user?.email_verified) {
    const code = sixDigits();
    await env.DB.prepare("INSERT INTO password_resets(user_id,code_hash,expires_at,attempts) VALUES (?,?,?,0) ON CONFLICT(user_id) DO UPDATE SET code_hash=excluded.code_hash,expires_at=excluded.expires_at,attempts=0")
      .bind(user.id, await digest(user.id + ":" + code), now() + RESET_SECONDS).run();
    try {
      await sendMail(env, user.email, "Your Roy Music reset code",
        "Your Roy Music password reset code is " + code + ".\n\nIt works for 15 minutes. If you did not ask for it, ignore this email: your password has not changed.");
    } catch (error) {
      console.error("Reset email failed", error?.code || error?.name);
    }
  }
  // The same answer whether or not the account exists, so this cannot be used to find accounts.
  return reply({ ok: true });
}
async function passwordReset(request, env) {
  await rate(env, request, "reset", Number(env.FORGOT_LIMIT) || 20);
  const body = await json(request);
  const login = str(body.login).trim().toLowerCase();
  const code = str(body.code).trim();
  const password = str(body.password);
  if (!login || login.length > 254) throw new HttpError(400, "Enter your email or username.");
  if (password.length < 6 || password.length > 128) throw new HttpError(400, "Use a password of 6 to 128 characters.");
  await rate(env, request, "reset-identity", 10, login);
  const wrong = new HttpError(400, "That code is not right or has expired.");
  const user = /^\d{6}$/.test(code) ? await accountFor(env, login) : null;
  if (!user) throw wrong;
  const row = await env.DB.prepare("SELECT * FROM password_resets WHERE user_id=?").bind(user.id).first();
  if (!row || row.expires_at <= now()) throw wrong;
  if (row.code_hash !== await digest(user.id + ":" + code)) {
    const tries = await env.DB.prepare("UPDATE password_resets SET attempts=attempts+1 WHERE user_id=? RETURNING attempts").bind(user.id).first();
    if (tries.attempts >= RESET_TRIES) await env.DB.prepare("DELETE FROM password_resets WHERE user_id=?").bind(user.id).run();
    throw wrong;
  }
  const salt = random();
  let updated;
  try {
    updated = await env.DB.prepare("UPDATE users SET password=? WHERE id=? RETURNING *")
      .bind("scrypt:" + salt + ":" + await passwordHash(password, salt), user.id).first();
  } catch (error) {
    if (String(error?.message).includes("UNIQUE")) throw new HttpError(409, "Another account already signs in with this email and a password.");
    throw error;
  }
  await env.DB.batch([
    env.DB.prepare("DELETE FROM password_resets WHERE user_id=?").bind(user.id),
    env.DB.prepare("DELETE FROM sessions WHERE user_id=?").bind(user.id),
  ]);
  return session(env, updated);
}
// ---- Friends, presence and direct messages ----
// Photos and voice messages are kept for 30 days: the bucket's lifecycle rule removes the files, and a message older than
// that is shown as expired.
const MEDIA_DAYS = 30;
const MEDIA_QUOTA = 200 * 1024 * 1024;
const MEDIA_LIMITS = {image: 450_000, voice: 700_000};
const MEDIA_WORDS = {image: "📷 Photo", voice: "🎤 Voice message"};
const mediaOf = (env, row) => row.media_key ? {kind:row.media_type, url:env.PUBLIC_BASE + "/media/" + row.media_key, seconds:row.media_seconds || 0,
  expired:row.created_at < now() - MEDIA_DAYS * 86400} : null;
// Trust the bytes, not the header, for sound as well.
function voiceMatches(type, data) {
  const at = (offset, text) => [...text].every((c, i) => data[offset + i] === c.charCodeAt(0));
  if (type === "audio/mp4" || type === "audio/x-m4a") return at(4, "ftyp");
  if (type === "audio/ogg") return at(0, "OggS");
  if (type === "audio/webm") return data[0] === 0x1a && data[1] === 0x45 && data[2] === 0xdf && data[3] === 0xa3;
  if (type === "audio/aac") return data[0] === 0xff && (data[1] & 0xf0) === 0xf0;
  return type === "audio/mpeg" && (at(0, "ID3") || (data[0] === 0xff && (data[1] & 0xe0) === 0xe0));
}
const uuidPattern = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const ONLINE_FOR = 75;
const pairOf = (a, b) => a < b ? [a, b] : [b, a];
const person = (row) => ({id:row.id, username:row.username, display_name:row.display_name, bio:row.bio || "",
  avatar_version:row.avatar_set ? row.avatar_version : 0, banner_version:row.banner_set ? row.banner_version : 0,
  equipped:equippedOf(row.equipped)});
async function friendship(env, me, other) {
  const [low, high] = pairOf(me, other);
  return env.DB.prepare("SELECT * FROM friendships WHERE low=? AND high=?").bind(low, high).first();
}
async function requireFriend(env, me, other) {
  if (!uuidPattern.test(other)) throw new HttpError(404, "Not found.");
  const row = await friendship(env, me, other);
  if (row?.status !== "accepted") throw new HttpError(403, "You are not friends with that person.");
}
// Lyric looks as the app sends them, kept only when every part is well formed: "item:variant" names (or empty for
// "the usual"), at most 2000 songs with their own look, and a time.
// Where the words sit on the listener's own picture (fractions of the screen): absent or null is none, a bad one fails.
function lyricSpot(p) {
  if (p === undefined || p === null) return undefined;
  const n = (v, lo, hi) => typeof v === "number" && Number.isFinite(v) && v >= lo && v <= hi;
  if (typeof p !== "object" || !n(p.x, 0, 1) || !n(p.y, 0, 1) || !n(p.width, 0.15, 0.95) || typeof p.left !== "boolean" || !n(p.size, 0.5, 2)) return null;
  return {x: p.x, y: p.y, width: p.width, left: p.left, size: p.size};
}
function lyricStyles(input) {
  const look = (v) => v === undefined || v === "" ? "" : (typeof v === "string" && /^lfx_[a-z0-9_]{1,30}:[a-z0-9_]{1,20}$|^lbg_[a-z0-9_]{1,30}:[a-z0-9_]{1,20}$/.test(v) ? v : null);
  if (!input || typeof input !== "object" || !Number.isSafeInteger(input.at) || input.at <= 0) return null;
  const fx = look(input.fx), bg = look(input.bg);
  if (fx === null || bg === null) return null;
  const songs = {};
  const given = input.songs && typeof input.songs === "object" ? Object.entries(input.songs) : [];
  if (given.length > 2000) return null;
  for (const [id, pick] of given) {
    if (typeof id !== "string" || !id || id.length > 200 || !pick || typeof pick !== "object") return null;
    const own = {fx: look(pick.fx), bg: look(pick.bg)};
    const spot = lyricSpot(pick.spot);
    if (own.fx === null || own.bg === null || spot === null) return null;
    if (spot) own.spot = spot;
    if (own.fx || own.bg || spot) songs[id] = own;
  }
  const spot = lyricSpot(input.spot);
  if (spot === null) return null;
  return {fx, bg, songs, at: input.at, ...(spot ? {spot} : {})};
}
async function socialSnapshot(env, user) {
  const stamp = now();
  const {results} = await env.DB.prepare(
    "SELECT f.status,f.requester,f.quick_icon,u.id,u.username,u.display_name,u.bio,u.equipped,u.avatar_set,u.avatar_version,u.banner_set,u.banner_version,p.seen_at,p.invisible,p.listening "
    + "FROM friendships f JOIN users u ON u.id=CASE WHEN f.low=?1 THEN f.high ELSE f.low END "
    + "LEFT JOIN presence p ON p.user_id=u.id WHERE f.low=?1 OR f.high=?1 ORDER BY f.created_at DESC"
  ).bind(user.id).all();
  const unread = Object.create(null);
  // Unread messages to me, from both sides of each chat. Each half uses its own small unread-only index
  // (migration 0018), so this reads only the unread rows; an OR across low/high would read the whole table.
  // The newest one per sender comes along, so a notification can show what was said.
  const pending = await env.DB.prepare(
    "SELECT sender,COUNT(*) AS n,MAX(id) AS newest FROM (SELECT id,sender FROM messages WHERE low=?1 AND read=0 AND sender!=?1 "
    + "UNION ALL SELECT id,sender FROM messages WHERE high=?1 AND read=0 AND sender!=?1) GROUP BY sender"
  ).bind(user.id).all();
  for (const row of pending.results) unread[row.sender] = row.n;
  const latest = Object.create(null);
  if (pending.results.length) {
    const ids = pending.results.map((row) => row.newest);
    const fresh = await env.DB.prepare(`SELECT sender,body FROM messages WHERE id IN (${ids.map(() => "?").join(",")})`).bind(...ids).all();
    for (const row of fresh.results) latest[row.sender] = row.body.slice(0, 140);
  }
  const asks = await env.DB.prepare(
    "SELECT u.id,u.username,u.display_name,u.bio,u.equipped,u.avatar_set,u.avatar_version,u.banner_set,u.banner_version FROM blend_requests b JOIN users u ON u.id=b.asker WHERE b.owner=? AND b.status='pending' ORDER BY b.created_at DESC LIMIT 20"
  ).bind(user.id).all();
  const out = {now:stamp, friends:[], incoming:[], outgoing:[], blend_requests:asks.results.map(person), unread, latest};
  for (const row of results) {
    if (row.status === "accepted") {
      const online = !row.invisible && row.seen_at > stamp - ONLINE_FOR;
      let listening = null;
      if (online && row.listening) { try { listening = JSON.parse(row.listening); } catch {} }
      out.friends.push({...person(row), quick:row.quick_icon || null, online, listening, last_seen:row.invisible ? null : row.seen_at || null});
    } else if (row.requester === user.id) out.outgoing.push(person(row));
    else out.incoming.push(person(row));
  }
  return out;
}
function listeningState(input) {
  if (input === null || input === undefined) return null;
  if (typeof input !== "object" || Array.isArray(input)) throw new HttpError(400, "Invalid listening state.");
  const number = (value, max) => Number.isFinite(value) && value >= 0 ? Math.min(value, max) : 0;
  const title = str(input.title).trim().slice(0, 200);
  if (!title) return null;
  return {title, artist:str(input.artist).trim().slice(0, 200),
    cover:/^https:\/\//i.test(str(input.cover)) ? input.cover.slice(0, 2048) : null,
    duration:number(input.duration, 86_400), position:number(input.position, 86_400), playing:input.playing === true, at:now()};
}
// The smoke tests run with TEST_CLOCK=1 (git-ignored .dev.vars) so they can move time forward and top up Orbs; production has neither.
const stamp = (request, env) => env.TEST_CLOCK === "1" && /^\d{9,11}$/.test(request.headers.get("x-test-now") || "") ? Number(request.headers.get("x-test-now")) : now();
async function socialRoute(request, env, user, path, url) {
  if (path === "/social" && request.method === "GET") return reply(await socialSnapshot(env, user));
  if (path === "/presence" && request.method === "PUT") {
    await rate(env, request, "presence", 400, user.id);
    const body = await json(request, 4096);
    const listening = listeningState(body.listening);
    await env.DB.prepare("INSERT INTO presence(user_id,invisible,seen_at,listening) VALUES (?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET invisible=excluded.invisible,seen_at=excluded.seen_at,listening=excluded.listening")
      .bind(user.id, body.invisible === true ? 1 : 0, now(), listening && JSON.stringify(listening)).run();
    // Listening time for the daily quests is counted here, from what the server sees. A failure never breaks presence.
    try { await credit(env, user.id, listening, stamp(request, env)); } catch (error) { console.error("Quest credit failed", error?.name); }
    return reply({ok:true});
  }
  if (path === "/quests" && request.method === "GET") return reply(await questState(env, user.id, stamp(request, env)));
  if (path === "/quests/claim" && request.method === "POST") {
    await rate(env, request, "claim", 60, user.id);
    return reply(await claim(env, user.id, str((await json(request)).id), stamp(request, env), HttpError));
  }
  if (path === "/shop/test-grant" && request.method === "POST" && env.TEST_CLOCK === "1") {
    await env.DB.prepare("UPDATE users SET orbs=orbs+? WHERE id=?").bind(Number((await json(request)).orbs) || 0, user.id).run();
    return reply(await shopState(env, user.id));
  }
  if (path === "/shop" && request.method === "GET") return reply(await shopState(env, user.id));
  // A moving lyric background: its still for anyone signed in (shop tiles), its clip only for those who bought it.
  const sceneFile = path.match(/^\/scenes\/(lbg_vid_[a-z0-9_]{1,30})\/(video|poster)$/);
  if (sceneFile && request.method === "GET") {
    const scene = SCENES.find((s) => s.id === sceneFile[1]);
    if (!scene) throw new HttpError(404, "That background is not in the shop.");
    const video = sceneFile[2] === "video";
    if (video) {
      await rate(env, request, "scene", 60, user.id);
      const own = await env.DB.prepare("SELECT 1 AS x FROM inventory WHERE user_id=? AND item=?").bind(user.id, scene.id).first();
      if (!own) throw new HttpError(403, "Buy this background first.");
    }
    const file = await env.MEDIA.get(`scenes/${scene.id}-${scene.sha256.slice(0, 12)}.${video ? "mp4" : "jpg"}`);
    if (!file) throw new HttpError(404, "That file is missing.");
    return new Response(file.body, { headers: {
      "content-type": video ? "video/mp4" : "image/jpeg", "content-length": String(file.size), "cache-control": "private, max-age=31536000, immutable",
      "x-content-type-options": "nosniff", "content-security-policy": "default-src 'none'",
    }});
  }
  if (path === "/shop/buy" && request.method === "POST") {
    await rate(env, request, "buy", 60, user.id);
    const body = await json(request);
    return reply(await buy(env, user.id, str(body.item), str(body.variant), now(), HttpError));
  }
  if (path === "/me/equip" && request.method === "POST") {
    await rate(env, request, "equip", 120, user.id);
    const body = await json(request);
    return reply(await equip(env, user.id, str(body.kind), body.item === null ? null : str(body.item), str(body.variant), HttpError));
  }
  // The lyric looks of the account: an effect and background for every song, and songs with their own. Kept apart
  // from the library snapshot so a device that does not know about them can never wipe them; the newest change wins.
  if (path === "/me/lyrics" && (request.method === "GET" || request.method === "PUT")) {
    if (request.method === "PUT") {
      await rate(env, request, "lyrics", 240, user.id);
      const input = await json(request, 128_000);
      const styles = lyricStyles(input);
      if (!styles) throw new HttpError(400, "Those lyric looks could not be read.");
      // An app from before the picture position sends none: keep the ones saved (null clears one).
      const old = await env.DB.prepare("SELECT data FROM lyric_styles WHERE user_id=?").bind(user.id).first();
      const saved = old ? JSON.parse(old.data) : {};
      if (input.spot === undefined && saved.spot) styles.spot = saved.spot;
      for (const [id, pick] of Object.entries(styles.songs)) {
        const sent = input.songs?.[id];
        if (sent && typeof sent === "object" && !("spot" in sent) && saved.songs?.[id]?.spot) pick.spot = saved.songs[id].spot;
      }
      await env.DB.prepare("INSERT INTO lyric_styles(user_id,data,at) VALUES (?,?,?) ON CONFLICT(user_id) DO UPDATE SET data=excluded.data,at=excluded.at WHERE excluded.at>lyric_styles.at")
        .bind(user.id, JSON.stringify(styles), styles.at).run();
    }
    const row = await env.DB.prepare("SELECT data FROM lyric_styles WHERE user_id=?").bind(user.id).first();
    return reply({styles: row ? JSON.parse(row.data) : null});
  }
  if (path === "/friends/request" && request.method === "POST") {
    await rate(env, request, "friend", 20, user.id);
    const username = str((await json(request)).username).trim().replace(/^@/, "").toLowerCase();
    if (!/^[a-z0-9_]{3,24}$/.test(username)) throw new HttpError(400, "Enter a username, 3–24 letters, numbers or underscores.");
    const other = await env.DB.prepare("SELECT id,display_name FROM users WHERE username=?").bind(username).first();
    if (!other) throw new HttpError(404, "Nobody has that username.");
    if (other.id === user.id) throw new HttpError(400, "That is your own username.");
    const existing = await friendship(env, user.id, other.id);
    if (existing?.status === "accepted") throw new HttpError(409, "You are already friends.");
    if (existing && existing.requester === user.id) throw new HttpError(409, "Friend request already sent.");
    const [low, high] = pairOf(user.id, other.id);
    if (existing) {
      await env.DB.prepare("UPDATE friendships SET status='accepted' WHERE low=? AND high=?").bind(low, high).run();
      return reply({ok:true, accepted:true, name:other.display_name});
    }
    await env.DB.prepare("INSERT INTO friendships(low,high,requester,status,created_at) VALUES (?,?,?,'pending',?)").bind(low, high, user.id, now()).run();
    return reply({ok:true, accepted:false, name:other.display_name});
  }
  const friendAction = path.match(/^\/friends\/(accept|decline)$/);
  if (friendAction && request.method === "POST") {
    const id = str((await json(request)).id);
    if (!uuidPattern.test(id)) throw new HttpError(404, "Not found.");
    const [low, high] = pairOf(user.id, id);
    if (friendAction[1] === "accept") {
      const row = await env.DB.prepare("UPDATE friendships SET status='accepted' WHERE low=? AND high=? AND status='pending' AND requester!=? RETURNING low").bind(low, high, user.id).first();
      if (!row) throw new HttpError(404, "That request is gone.");
    } else {
      await env.DB.prepare("DELETE FROM friendships WHERE low=? AND high=? AND status='pending'").bind(low, high).run();
    }
    return reply({ok:true});
  }
  const removal = path.match(/^\/friends\/([0-9a-f-]{36})$/);
  if (removal && request.method === "DELETE") {
    if (!uuidPattern.test(removal[1])) throw new HttpError(404, "Not found.");
    const [low, high] = pairOf(user.id, removal[1]);
    // The conversation's photos and voice messages go with it.
    if (env.MEDIA) {
      const files = await env.DB.prepare("SELECT media_key FROM messages WHERE low=? AND high=? AND media_key IS NOT NULL").bind(low, high).all();
      if (files.results.length) await env.MEDIA.delete(files.results.map((f) => "chat/" + f.media_key));
    }
    await env.DB.batch([
      env.DB.prepare("DELETE FROM friendships WHERE low=? AND high=?").bind(low, high),
      env.DB.prepare("DELETE FROM message_reactions WHERE message_id IN (SELECT id FROM messages WHERE low=? AND high=?)").bind(low, high),
      env.DB.prepare("DELETE FROM messages WHERE low=? AND high=?").bind(low, high),
    ]);
    return reply({ok:true});
  }
  if (path === "/friends/suggestions" && request.method === "GET") {
    // People you may know: friends of your friends you have no request with yet, most shared friends first.
    await rate(env, request, "suggest", 60, user.id);
    const {results} = await env.DB.prepare(
      // Friends of friends, walked through the friendship keys from each side (low is the primary key, high has its own
      // index), so only the rows around you and your friends are read instead of every friendship.
      "WITH mine AS (SELECT high AS id FROM friendships WHERE low=?1 AND status='accepted' UNION ALL SELECT low FROM friendships WHERE high=?1 AND status='accepted'), "
      + "related AS (SELECT high AS id FROM friendships WHERE low=?1 UNION ALL SELECT low FROM friendships WHERE high=?1), "
      + "fof AS (SELECT f.high AS id FROM mine JOIN friendships f ON f.low=mine.id AND f.status='accepted' "
      + "UNION ALL SELECT f.low FROM mine JOIN friendships f ON f.high=mine.id AND f.status='accepted') "
      + "SELECT u.id,u.username,u.display_name,u.bio,u.equipped,u.avatar_set,u.avatar_version,u.banner_set,u.banner_version,COUNT(*) AS mutual "
      + "FROM fof JOIN users u ON u.id=fof.id WHERE fof.id!=?1 AND fof.id NOT IN (SELECT id FROM related) "
      + "GROUP BY u.id ORDER BY mutual DESC,u.display_name LIMIT 12"
    ).bind(user.id).all();
    return reply({suggestions:results.map((row) => ({...person(row), mutual:row.mutual}))});
  }
  const profile = path.match(/^\/people\/([0-9a-f-]{36})$/);
  if (profile && request.method === "GET") {
    // Someone's profile card: friends, people with a pending request, and friends of your friends. Shows the friends you share.
    await rate(env, request, "profile", 120, user.id);
    const other = profile[1];
    const row = await env.DB.prepare("SELECT id,username,display_name,bio,equipped,avatar_set,avatar_version,banner_set,banner_version,created_at FROM users WHERE id=?").bind(other).first();
    if (!row) throw new HttpError(404, "Not found.");
    const link = await friendship(env, user.id, other);
    const mine = "SELECT CASE WHEN low=?1 THEN high ELSE low END AS id FROM friendships WHERE (low=?1 OR high=?1) AND status='accepted'";
    const shared = (await env.DB.prepare(
      "SELECT u.id,u.username,u.display_name,u.bio,u.equipped,u.avatar_set,u.avatar_version,u.banner_set,u.banner_version FROM users u "
      + "WHERE u.id IN (" + mine + ") AND u.id IN (" + mine.replaceAll("?1", "?2") + ") ORDER BY u.display_name LIMIT 30"
    ).bind(user.id, other).all()).results;
    if (other !== user.id && !link && !shared.length) throw new HttpError(403, "You can only open the profile of people you know.");
    const relation = other === user.id ? "me" : !link ? "none" : link.status === "accepted" ? "friend" : link.requester === user.id ? "outgoing" : "incoming";
    return reply({...person(row), joined: row.created_at, friends_since: relation === "friend" ? link.created_at : null, relation, mutual: shared.map(person)});
  }
  // The owner of the taste answers a Blend request: accept lets that friend blend with them, otherwise it is dropped.
  const answer = path.match(/^\/blend\/([0-9a-f-]{36})\/answer$/);
  if (answer && request.method === "POST") {
    await rate(env, request, "blend", 60, user.id);
    await requireFriend(env, user.id, answer[1]);
    if ((await json(request, 1024)).accept === true) await env.DB.prepare("UPDATE blend_requests SET status='accepted' WHERE owner=? AND asker=?").bind(user.id, answer[1]).run();
    else await env.DB.prepare("DELETE FROM blend_requests WHERE owner=? AND asker=?").bind(user.id, answer[1]).run();
    return reply({ok:true});
  }
  const taste = path.match(/^\/friends\/([0-9a-f-]{36})\/taste$/);
  if (taste && request.method === "GET") {
    // Blend: a friend's most-loved songs, so the app can mix them with yours. Friends only, and only when they allow it.
    await rate(env, request, "taste", 60, user.id);
    await requireFriend(env, user.id, taste[1]);
    const row = await env.DB.prepare("SELECT u.taste_open,u.display_name,m.snapshot FROM users u LEFT JOIN music m ON m.user_id=u.id WHERE u.id=?").bind(taste[1]).first();
    if (!row) throw new HttpError(404, "Not found.");
    // Private unless they opened it to every friend or accepted this friend's request; asking sends the request.
    if (row.taste_open !== 1) {
      const ok = await env.DB.prepare("SELECT status FROM blend_requests WHERE owner=? AND asker=?").bind(taste[1], user.id).first();
      if (ok?.status !== "accepted") {
        if (!ok) await env.DB.prepare("INSERT INTO blend_requests(owner,asker,status,created_at) VALUES (?,?,'pending',?)").bind(taste[1], user.id, now()).run();
        throw new HttpError(403, "You asked " + row.display_name + " to Blend. They need to accept first.");
      }
    }
    const snapshot = row.snapshot ? JSON.parse(row.snapshot) : {tracks:{}, favorites:[], history:[]};
    const score = new Map();
    for (const id of snapshot.favorites || []) score.set(id, (score.get(id) || 0) + 5);
    for (const id of snapshot.dislikes || []) score.delete(id);
    for (const event of (snapshot.history || []).slice(-400)) score.set(event.track_id, (score.get(event.track_id) || 0) + 1);
    for (const id of snapshot.dislikes || []) score.delete(id);
    const ranked = [...score.entries()].sort((x, y) => y[1] - x[1]).map(([id]) => snapshot.tracks[id]).filter(Boolean).slice(0, 60);
    return reply({name: row.display_name, tracks: ranked});
  }
  // Long poll for the phone's background service: answers the moment a friend's message newer than `after` exists, or after ~16 s.
  if (path === "/inbox/wait" && request.method === "GET") {
    const after = Number(new URL(request.url).searchParams.get("after"));
    // The newest message to me from each side of my chats, each found from the end of its own index (migration 0018).
    const newest = async () => (await env.DB.prepare(
      "SELECT COALESCE(MAX(id),0) AS id FROM (SELECT id FROM (SELECT id FROM messages WHERE low=?1 AND sender!=?1 ORDER BY id DESC LIMIT 1) "
      + "UNION ALL SELECT id FROM (SELECT id FROM messages WHERE high=?1 AND sender!=?1 ORDER BY id DESC LIMIT 1))"
    ).bind(user.id).first()).id;
    let id = await newest();
    for (let waited = 0; after >= 0 && id <= after && waited < 16_000; waited += 2_000) {
      await new Promise((resolve) => setTimeout(resolve, 2_000));
      id = await newest();
    }
    return reply({id});
  }
  const chat = path.match(/^\/messages\/([0-9a-f-]{36})$/);
  if (chat) {
    await requireFriend(env, user.id, chat[1]);
    const [low, high] = pairOf(user.id, chat[1]);
    if (request.method === "GET") {
      const after = Number.parseInt(url.searchParams.get("after") || "0", 10) || 0;
      const {results} = await env.DB.prepare(
        "SELECT m.id,m.sender,m.body,m.created_at,m.reply_to,m.media_key,m.media_type,m.media_seconds,r.sender AS reply_sender,r.body AS reply_body FROM messages m LEFT JOIN messages r ON r.id=m.reply_to "
        + "WHERE m.low=? AND m.high=? AND m.id>? ORDER BY m.id DESC LIMIT 100"
      ).bind(low, high, after).all();
      if (url.searchParams.get("read") === "1") {
        await env.DB.prepare("UPDATE messages SET read=1 WHERE low=? AND high=? AND sender=? AND read=0").bind(low, high, chat[1]).run();
      }
      // Reactions on the latest messages come with every poll, since a reaction changes without a new message.
      const found = await env.DB.prepare(
        // Starts from the reactions table's own message_id order, so only recent reactions are read, not all of them.
        "SELECT x.message_id,x.user_id,x.emoji FROM message_reactions x JOIN messages m ON m.id=x.message_id "
        + "WHERE x.message_id>(SELECT COALESCE(MAX(id),0)-60 FROM messages WHERE low=?1 AND high=?2) AND m.low=?1 AND m.high=?2"
      ).bind(low, high).all();
      const reactions = Object.create(null);
      for (const x of found.results) (reactions[x.message_id] ||= []).push({emoji:x.emoji, mine:x.user_id === user.id});
      const pair = await friendship(env, user.id, chat[1]);
      return reply({
        quick:pair?.quick_icon || null,
        messages:results.reverse().map((m) => ({id:m.id, mine:m.sender === user.id, body:m.body, at:m.created_at, media:mediaOf(env, m),
          reply:m.reply_to ? {id:m.reply_to, mine:m.reply_sender === user.id, body:(m.reply_body || "").slice(0, 120)} : null})),
        reactions,
      });
    }
    if (request.method === "POST") {
      await rate(env, request, "message", 150, user.id);
      const input = await json(request, 4096);
      const body = str(input.body).replace(/\r\n/g, "\n").trim();
      if (!body || body.length > 1000) throw new HttpError(400, "Write a message up to 1000 characters.");
      let replyTo = null;
      if (input.reply_to !== undefined && input.reply_to !== null) {
        const target = await env.DB.prepare("SELECT id FROM messages WHERE id=? AND low=? AND high=?").bind(Number(input.reply_to) || 0, low, high).first();
        if (!target) throw new HttpError(404, "That message is gone.");
        replyTo = target.id;
      }
      const row = await env.DB.prepare("INSERT INTO messages(low,high,sender,body,created_at,reply_to) VALUES (?,?,?,?,?,?) RETURNING id,created_at").bind(low, high, user.id, body, now(), replyTo).first();
      return reply({id:row.id, mine:true, body, at:row.created_at, reply:null});
    }
  }
  const media = path.match(/^\/messages\/([0-9a-f-]{36})\/media$/);
  if (media && request.method === "POST") {
    await rate(env, request, "media", 60, user.id);
    await requireFriend(env, user.id, media[1]);
    if (!env.MEDIA) throw new HttpError(503, "Photos and voice messages are not available right now.");
    const [low, high] = pairOf(user.id, media[1]);
    const kind = url.searchParams.get("kind");
    if (!(kind in MEDIA_LIMITS)) throw new HttpError(400, "Send a photo or a voice message.");
    const type = (request.headers.get("content-type") || "").split(";")[0].trim().toLowerCase();
    const data = await bytes(request, MEDIA_LIMITS[kind]);
    if (!data.length || (kind === "image" ? !imageMatches(type, data) : !voiceMatches(type, data))) {
      throw new HttpError(400, kind === "image" ? "Use a JPEG, PNG or WebP photo under 450 KB." : "That sound could not be read.");
    }
    const seconds = Math.min(180, Math.max(0, Math.round(Number(url.searchParams.get("seconds")) || 0)));
    if (kind === "voice" && !seconds) throw new HttpError(400, "A voice message needs its length.");
    const used = await env.DB.prepare("SELECT COALESCE(SUM(media_size),0) AS n FROM messages WHERE sender=? AND media_key IS NOT NULL AND created_at>?").bind(user.id, now() - MEDIA_DAYS * 86400).first();
    if (used.n + data.length > MEDIA_QUOTA) throw new HttpError(413, "You have used up your space for photos and voice messages. Older ones expire after " + MEDIA_DAYS + " days.");
    let replyTo = null;
    const wanted = Number(url.searchParams.get("reply_to"));
    if (wanted) {
      const target = await env.DB.prepare("SELECT id FROM messages WHERE id=? AND low=? AND high=?").bind(wanted, low, high).first();
      if (target) replyTo = target.id;
    }
    const key = crypto.randomUUID().replaceAll("-", "");
    await env.MEDIA.put("chat/" + key, data, {httpMetadata:{contentType:type}});
    const row = await env.DB.prepare("INSERT INTO messages(low,high,sender,body,created_at,reply_to,media_key,media_type,media_seconds,media_size) VALUES (?,?,?,?,?,?,?,?,?,?) RETURNING id,created_at,media_key,media_type,media_seconds")
      .bind(low, high, user.id, MEDIA_WORDS[kind], now(), replyTo, key, kind, seconds, data.length).first();
    return reply({id:row.id, mine:true, body:MEDIA_WORDS[kind], at:row.created_at, media:mediaOf(env, row), reply:null});
  }
  const quick = path.match(/^\/messages\/([0-9a-f-]{36})\/quick$/);
  if (quick && request.method === "PUT") {
    await rate(env, request, "quick", 60, user.id);
    await requireFriend(env, user.id, quick[1]);
    const [low, high] = pairOf(user.id, quick[1]);
    const text = str((await json(request, 1024)).emoji).trim();
    // One emoji, like a reaction; an empty value goes back to the default thumbs up.
    if (text && ([...text].length > 8 || !/\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(text))) throw new HttpError(400, "Pick an emoji.");
    await env.DB.prepare("UPDATE friendships SET quick_icon=? WHERE low=? AND high=?").bind(text || null, low, high).run();
    return reply({quick:text || null});
  }
  const react = path.match(/^\/messages\/([0-9a-f-]{36})\/(\d{1,12})\/react$/);
  if (react && request.method === "POST") {
    await rate(env, request, "react", 240, user.id);
    await requireFriend(env, user.id, react[1]);
    const [low, high] = pairOf(user.id, react[1]);
    const id = Number(react[2]);
    const message = await env.DB.prepare("SELECT id FROM messages WHERE id=? AND low=? AND high=?").bind(id, low, high).first();
    if (!message) throw new HttpError(404, "That message is gone.");
    const emoji = (await json(request, 1024)).emoji;
    if (emoji === null || emoji === undefined || emoji === "") {
      await env.DB.prepare("DELETE FROM message_reactions WHERE message_id=? AND user_id=?").bind(id, user.id).run();
    } else {
      const text = str(emoji).trim();
      // One emoji (a few code points at most), never text pretending to be one.
      if (!text || [...text].length > 8 || !/\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(text)) throw new HttpError(400, "Pick an emoji.");
      await env.DB.prepare("INSERT INTO message_reactions(message_id,user_id,emoji) VALUES (?,?,?) ON CONFLICT(message_id,user_id) DO UPDATE SET emoji=excluded.emoji").bind(id, user.id, text).run();
    }
    return reply({ok:true});
  }
  return null;
}
async function route(request, env, ctx) {
  const url = new URL(request.url);
  if (!url.pathname.startsWith(PREFIX+"/")) throw new HttpError(404,"Not found.");
  const path = url.pathname.slice(PREFIX.length);
  if (path === "/health" && request.method === "GET") return reply({ready:true,google:!!(env.GOOGLE_CLIENT_ID && env.GOOGLE_CLIENT_SECRET),link:available(env),email:mailReady(env)});
  if (request.method === "POST" && (path === "/register" || path === "/login")) {
    ctx.waitUntil(env.DB.batch([
      env.DB.prepare("DELETE FROM auth_limits WHERE expires_at<=?").bind(now()),
      env.DB.prepare("DELETE FROM google_attempts WHERE expires_at<=?").bind(now()),
      env.DB.prepare("DELETE FROM sessions WHERE expires_at<=?").bind(now()),
      env.DB.prepare("DELETE FROM link_attempts WHERE expires_at<=?").bind(now()),
    ]).catch(()=>{}));
    return credentials(request,env,path==="/register");
  }
  if (request.method==="POST" && path==="/password/forgot") return passwordForgot(request,env);
  if (request.method==="POST" && path==="/password/reset") return passwordReset(request,env);
  if (env.MAIL_TEST_OUTBOX && request.method==="GET" && path==="/test/outbox") {
    const row = await env.DB.prepare("SELECT body FROM mail_outbox WHERE to_address=? ORDER BY id DESC LIMIT 1").bind(url.searchParams.get("to") || "").first();
    return reply({ body: row?.body || null });
  }
  if (request.method==="POST" && path==="/google/start") return googleBegin(request,env);
  if (request.method==="POST" && path==="/google/pickup") return googlePickup(request,env);
  if (request.method==="GET" && path==="/google/callback") return googleCallback(url,env);
  const mediaFile = path.match(/^\/media\/([0-9a-f]{32})$/);
  if (request.method==="GET" && mediaFile) {
    const file = env.MEDIA ? await env.MEDIA.get("chat/" + mediaFile[1]) : null;
    if (!file) throw new HttpError(404, "This file has expired.");
    return new Response(file.body, { headers: {
      "content-type": file.httpMetadata?.contentType || "application/octet-stream", "cache-control": "public, max-age=2592000",
      "x-content-type-options": "nosniff", "content-security-policy": "default-src 'none'", "cross-origin-resource-policy": "cross-origin",
    }});
  }
  if (request.method==="GET" && path.startsWith("/avatar/")) return avatar(path.slice(8),env);
  if (request.method==="GET" && path.startsWith("/banner/")) return avatar(path.slice(8),env,"banners");
  const coverPath = path.match(/^\/playlist-cover\/([0-9a-f-]{36})\/([0-9a-zA-Z_-]{8,64})$/);
  if (request.method==="GET" && coverPath) {
    const row = await env.DB.prepare("SELECT content_type,data FROM playlist_covers WHERE user_id=? AND playlist_id=?").bind(coverPath[1],coverPath[2]).first();
    if (!row) throw new HttpError(404, "Not found.");
    return new Response(new Uint8Array(row.data), { headers: {
      "content-type": row.content_type, "cache-control": "public, max-age=31536000, immutable",
      "x-content-type-options": "nosniff", "content-security-policy": "default-src 'none'",
      "cross-origin-resource-policy": "cross-origin",
    }});
  }
  if (request.method==="GET" && path==="/link/callback") return linkCallback(url,env);
  const {user,hash} = await authenticate(request,env);
  const social = await socialRoute(request,env,user,path,url);
  if (social) return social;
  const groups = await groupRoute(request,env,user,path,url,{reply,json,bytes,rate,HttpError,now,str,person,uuidPattern,friendship,
    imageMatches,voiceMatches,mediaOf,MEDIA_LIMITS,MEDIA_WORDS,MEDIA_QUOTA,MEDIA_DAYS});
  if (groups) return groups;
  if (path==="/links" && request.method==="GET") return reply(await linkList(env,user));
  const linkRoute = path.match(/^\/link\/(google|spotify)(?:\/(start|token))?$/);
  if (linkRoute) {
    const [, provider, action] = linkRoute;
    if (action==="start" && request.method==="POST") return linkStart(request,env,user,provider);
    if (action==="token" && request.method==="POST") return linkToken(request,env,user,provider);
    if (!action && request.method==="DELETE") {
      await env.DB.prepare("DELETE FROM links WHERE user_id=? AND provider=?").bind(user.id,provider).run();
      return reply(await linkList(env,user));
    }
  }
  if (path==="/me" && request.method==="GET") return reply({account:publicUser(user,env.PUBLIC_BASE)});
  if (path==="/me" && request.method==="PATCH") {
    const body = await json(request);
    const sets = [];
    const values = [];
    if ("display_name" in body) {
      const name = str(body.display_name).trim();
      if (!name || name.length>48 || /[\u0000-\u001f]/.test(name)) throw new HttpError(400,"Enter a display name up to 48 characters.");
      sets.push("display_name=?"); values.push(name);
    }
    if ("share_taste" in body) {
      sets.push("taste_open=?"); values.push(body.share_taste === true ? 1 : 0);
    }
    if ("bio" in body) {
      const bio = str(body.bio).replace(/\s+/g," ").trim();
      if (bio.length>160) throw new HttpError(400,"Keep your bio to 160 characters or fewer.");
      sets.push("bio=?"); values.push(bio);
    }
    if ("birthday" in body) {
      const day = str(body.birthday).trim();
      const real = day === "" || (/^\d{4}-\d{2}-\d{2}$/.test(day) && new Date(day + "T00:00:00Z").toISOString().startsWith(day) && day >= "1900-01-01" && day <= new Date().toISOString().slice(0, 10));
      if (!real) throw new HttpError(400, "Enter a real birthday as year-month-day.");
      sets.push("birthday=?"); values.push(day || null);
    }
    if ("username" in body) {
      await rate(env, request, "username", 10, user.id);
      const name = usernameOf(body.username);
      if (!name) throw new HttpError(400,"Use 3–24 letters, numbers or underscores.");
      sets.push("username=?"); values.push(name);
    }
    if (!sets.length) throw new HttpError(400,"Nothing to update.");
    let updated;
    try {
      updated = await env.DB.prepare("UPDATE users SET "+sets.join(",")+" WHERE id=? RETURNING *").bind(...values,user.id).first();
    } catch (error) {
      if (String(error?.message).includes("UNIQUE")) throw new HttpError(409,"That username is already taken. Try another.");
      throw error;
    }
    return reply({account:publicUser(updated,env.PUBLIC_BASE)});
  }
  if (path==="/username/check" && request.method==="GET") {
    await rate(env, request, "usercheck", 200, user.id);
    const name = usernameOf(url.searchParams.get("name"));
    if (!name) return reply({valid:false, available:false});
    const taken = await env.DB.prepare("SELECT id FROM users WHERE username=? AND id!=?").bind(name,user.id).first();
    return reply({valid:true, available:!taken, username:name});
  }
  if (path==="/me/password" && request.method==="PUT") {
    await rate(env, request, "password", 10, user.id);
    const body = await json(request);
    const next = str(body.password);
    if (next.length < 6 || next.length > 128) throw new HttpError(400,"Use a password of 6 to 128 characters.");
    if (user.password) {
      const [scheme, salt, expected] = user.password.split(":");
      if (scheme !== "scrypt" || !equal(await passwordHash(str(body.current), salt), expected)) throw new HttpError(401,"Your current password is not correct.");
    }
    const salt = random();
    try {
      await env.DB.prepare("UPDATE users SET password=? WHERE id=?").bind("scrypt:"+salt+":"+await passwordHash(next, salt), user.id).run();
    } catch (error) {
      if (String(error?.message).includes("UNIQUE")) throw new HttpError(409,"Another account already signs in with this email and a password.");
      throw error;
    }
    // Changing a password signs every other device out.
    await env.DB.prepare("DELETE FROM sessions WHERE user_id=? AND token_hash!=?").bind(user.id, hash).run();
    return reply({account:publicUser({...user, password:"set"},env.PUBLIC_BASE)});
  }
  if (path==="/email/verify" && request.method==="POST") {
    if (user.email_verified) return reply({account:publicUser(user,env.PUBLIC_BASE)});
    await rate(env, request, "emailverify", 20, user.id);
    const code = str((await json(request)).code).trim();
    const wrong = new HttpError(400,"That code is not right or has expired.");
    const row = await env.DB.prepare("SELECT * FROM email_codes WHERE user_id=?").bind(user.id).first();
    if (!/^\d{6}$/.test(code) || !row || row.expires_at <= now() || row.email !== user.email) throw wrong;
    if (row.code_hash !== await digest(user.id + ":email:" + code)) {
      const tries = await env.DB.prepare("UPDATE email_codes SET attempts=attempts+1 WHERE user_id=? RETURNING attempts").bind(user.id).first();
      if (tries.attempts >= RESET_TRIES) await env.DB.prepare("DELETE FROM email_codes WHERE user_id=?").bind(user.id).run();
      throw wrong;
    }
    const [, done] = await env.DB.batch([
      env.DB.prepare("DELETE FROM email_codes WHERE user_id=?").bind(user.id),
      env.DB.prepare("UPDATE users SET email_verified=1 WHERE id=? RETURNING *").bind(user.id),
    ]);
    return reply({account:publicUser(done.results[0],env.PUBLIC_BASE)});
  }
  if (path==="/email/resend" && request.method==="POST") {
    if (user.email_verified) throw new HttpError(400,"Your email is already verified.");
    await rate(env, request, "emailresend", 3, user.id);
    try { await issueEmailCode(env, user); } catch (error) {
      console.error("Verification email failed", error?.code || error?.name);
      throw new HttpError(503,"Could not send the email right now. Try again in a moment.");
    }
    return reply({ok:true});
  }
  if (path==="/me/email" && request.method==="PUT") {
    if (user.email_verified) throw new HttpError(400,"Your email is already verified.");
    await rate(env, request, "emailchange", 5, user.id);
    const email = str((await json(request)).email).trim().toLowerCase();
    if (email.length > 254 || !emailPattern.test(email)) throw new HttpError(400,"Enter a valid email address.");
    let updated;
    try {
      updated = await env.DB.prepare("UPDATE users SET email=? WHERE id=? RETURNING *").bind(email, user.id).first();
    } catch (error) {
      if (String(error?.message).includes("UNIQUE")) throw new HttpError(409,"That email is already used by another account.");
      throw error;
    }
    try { await issueEmailCode(env, updated); } catch (error) {
      console.error("Verification email failed", error?.code || error?.name);
      throw new HttpError(503,"Could not send the email right now. Try again in a moment.");
    }
    return reply({account:publicUser(updated,env.PUBLIC_BASE)});
  }
  const cover = path.match(/^\/playlists\/([0-9a-zA-Z_-]{8,64})\/cover$/);
  if (cover && request.method==="PUT") {
    await rate(env, request, "cover", 60, user.id);
    const type = (request.headers.get("content-type") || "").split(";")[0].trim().toLowerCase();
    const data = await bytes(request, 250_000);
    if (!data.length || !imageMatches(type, data)) throw new HttpError(400,"Use a JPEG, PNG or WebP image under 250 KB.");
    const have = await env.DB.prepare("SELECT COUNT(*) AS n, MAX(CASE WHEN playlist_id=?2 THEN version END) AS v FROM playlist_covers WHERE user_id=?1").bind(user.id,cover[1]).first();
    if (have.v === null && have.n >= 100) throw new HttpError(409,"You can have pictures on up to 100 playlists.");
    // The version only grows, so every device can tell which picture is newer.
    const version = Math.max((have.v || 0) + 1, now());
    await env.DB.prepare("INSERT INTO playlist_covers(user_id,playlist_id,content_type,data,version) VALUES (?,?,?,?,?) ON CONFLICT(user_id,playlist_id) DO UPDATE SET content_type=excluded.content_type,data=excluded.data,version=excluded.version")
      .bind(user.id,cover[1],type,data.buffer,version).run();
    return reply({version});
  }
  if (cover && request.method==="DELETE") {
    await env.DB.prepare("DELETE FROM playlist_covers WHERE user_id=? AND playlist_id=?").bind(user.id,cover[1]).run();
    // A negative version means "taken away at this time": other devices see it is newer than the picture they have.
    return reply({version:-now()});
  }
  if (path==="/me/avatar" && request.method==="PUT") {
    await rate(env, request, "avatar", 20, user.id);
    const type = (request.headers.get("content-type") || "").split(";")[0].trim().toLowerCase();
    const data = await bytes(request, 150_000);
    if (!data.length || !imageMatches(type, data)) throw new HttpError(400,"Use a JPEG, PNG or WebP image under 150 KB.");
    const [, update] = await env.DB.batch([
      env.DB.prepare("INSERT INTO avatars(user_id,content_type,data) VALUES (?,?,?) ON CONFLICT(user_id) DO UPDATE SET content_type=excluded.content_type,data=excluded.data")
        .bind(user.id,type,data.buffer),
      env.DB.prepare("UPDATE users SET avatar_set=1,avatar_version=avatar_version+1 WHERE id=? RETURNING *").bind(user.id),
    ]);
    return reply({account:publicUser(update.results[0],env.PUBLIC_BASE)});
  }
  if (path==="/me/avatar" && request.method==="DELETE") {
    const [, update] = await env.DB.batch([
      env.DB.prepare("DELETE FROM avatars WHERE user_id=?").bind(user.id),
      env.DB.prepare("UPDATE users SET avatar_set=0,avatar_version=avatar_version+1 WHERE id=? RETURNING *").bind(user.id),
    ]);
    return reply({account:publicUser(update.results[0],env.PUBLIC_BASE)});
  }
  if (path==="/me/banner" && request.method==="PUT") {
    await rate(env, request, "banner", 20, user.id);
    const type = (request.headers.get("content-type") || "").split(";")[0].trim().toLowerCase();
    const data = await bytes(request, 400_000);
    if (!data.length || !imageMatches(type, data)) throw new HttpError(400,"Use a JPEG, PNG or WebP image under 400 KB.");
    const [, update] = await env.DB.batch([
      env.DB.prepare("INSERT INTO banners(user_id,content_type,data) VALUES (?,?,?) ON CONFLICT(user_id) DO UPDATE SET content_type=excluded.content_type,data=excluded.data")
        .bind(user.id,type,data.buffer),
      env.DB.prepare("UPDATE users SET banner_set=1,banner_version=banner_version+1 WHERE id=? RETURNING *").bind(user.id),
    ]);
    return reply({account:publicUser(update.results[0],env.PUBLIC_BASE)});
  }
  if (path==="/me/banner" && request.method==="DELETE") {
    const [, update] = await env.DB.batch([
      env.DB.prepare("DELETE FROM banners WHERE user_id=?").bind(user.id),
      env.DB.prepare("UPDATE users SET banner_set=0,banner_version=banner_version+1 WHERE id=? RETURNING *").bind(user.id),
    ]);
    return reply({account:publicUser(update.results[0],env.PUBLIC_BASE)});
  }
  if (path==="/logout" && request.method==="POST") {
    await env.DB.prepare("DELETE FROM sessions WHERE token_hash=?").bind(hash).run();
    return reply({ok:true});
  }
  if (path==="/music" && request.method==="GET") {
    const row = await env.DB.prepare("SELECT * FROM music WHERE user_id=?").bind(user.id).first();
    return reply(row ? {revision:row.revision,updated_at:row.updated_at,snapshot:JSON.parse(row.snapshot)} : {revision:0});
  }
  if (path==="/music" && request.method==="PUT") {
    const body = await json(request,950_000);
    if (!Number.isSafeInteger(body.revision) || body.revision<0) throw new HttpError(400,"Invalid library revision.");
    const snapshot = JSON.stringify(musicSnapshot(body.snapshot));
    const stamp = now();
    const write = body.revision === 0
      ? env.DB.prepare("INSERT OR IGNORE INTO music VALUES (?,1,?,?) RETURNING revision").bind(user.id,snapshot,stamp)
      : env.DB.prepare("UPDATE music SET revision=revision+1,snapshot=?,updated_at=? WHERE user_id=? AND revision=? RETURNING revision").bind(snapshot,stamp,user.id,body.revision);
    const row = await write.first();
    if (!row) throw new HttpError(409,"The cloud library changed. Download it before uploading again.");
    return reply({revision:row.revision,updated_at:stamp});
  }
  throw new HttpError(404,"Not found.");
}
