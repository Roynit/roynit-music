-- The lyric looks of each account (effect and background for every song, and songs with their own), as JSON.
CREATE TABLE lyric_styles (
  user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  data TEXT NOT NULL,
  at INTEGER NOT NULL
);
