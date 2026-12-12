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
