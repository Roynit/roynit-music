-- "Dang's" shelf: songs the admin account adds for everyone. Files live in R2 under dang/.
CREATE TABLE IF NOT EXISTS dang_tracks (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  artist TEXT NOT NULL DEFAULT '',
  album TEXT NOT NULL DEFAULT '',
  duration REAL NOT NULL DEFAULT 0,
  audio_type TEXT NOT NULL,
  has_cover INTEGER NOT NULL DEFAULT 0,
  lyrics TEXT NOT NULL DEFAULT '',
  scene TEXT,
  effect TEXT,
  added_at INTEGER NOT NULL
);

-- How each person's name looks (font, effect, colour). Anyone signed in sets their own.
CREATE TABLE IF NOT EXISTS name_styles (
  user_id TEXT PRIMARY KEY,
  font TEXT NOT NULL,
  effect TEXT NOT NULL,
  color TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

-- Name styles sold in the shop: prices the admin changed, and what each person bought.
CREATE TABLE IF NOT EXISTS name_prices (
  kind TEXT NOT NULL,
  id TEXT NOT NULL,
  price INTEGER NOT NULL,
  PRIMARY KEY (kind, id)
);
CREATE TABLE IF NOT EXISTS name_owned (
  user_id TEXT NOT NULL,
  kind TEXT NOT NULL,
  id TEXT NOT NULL,
  acquired_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, kind, id)
);

-- The art frame each person wears round their profile card (one per person).
CREATE TABLE IF NOT EXISTS frame_worn (
  user_id TEXT PRIMARY KEY,
  frame TEXT NOT NULL
);

-- The artists each person plays most, shown on their profile.
CREATE TABLE IF NOT EXISTS top_artists (
  user_id TEXT PRIMARY KEY,
  data TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);

-- Switches the admin flips for every app, such as the event look.
CREATE TABLE IF NOT EXISTS app_flags (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- Tết lucky money each person opened (orbs 0 = empty), to keep it to a few a day.
CREATE TABLE IF NOT EXISTS lixi_opened (
  user_id TEXT NOT NULL,
  day INTEGER NOT NULL,
  at INTEGER NOT NULL,
  orbs INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS lixi_opened_user ON lixi_opened(user_id, day);
