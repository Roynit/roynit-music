-- Groups like Discord servers: members, text channels and voice channels. A voice channel is a listening room: everyone
-- in it hears the music the host (the first one in) picks, in step.
CREATE TABLE groups (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  owner TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL
);
CREATE TABLE group_members (
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  joined_at INTEGER NOT NULL,
  PRIMARY KEY (group_id, user_id)
);
CREATE INDEX group_members_user ON group_members(user_id);
CREATE TABLE channels (
  id TEXT PRIMARY KEY,
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('text', 'voice')),
  name TEXT NOT NULL,
  position INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE INDEX channels_group ON channels(group_id, position);
CREATE TABLE channel_messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
  sender TEXT NOT NULL,
  body TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  media_key TEXT,
  media_type TEXT,
  media_seconds INTEGER NOT NULL DEFAULT 0,
  media_size INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX channel_messages_channel ON channel_messages(channel_id, id);
CREATE INDEX channel_messages_media ON channel_messages(sender, created_at) WHERE media_key IS NOT NULL;
-- One voice channel per person at a time, on one device: joining from another device takes the place over.
CREATE TABLE voice_presence (
  user_id TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
  device TEXT NOT NULL,
  joined_at INTEGER NOT NULL, -- milliseconds: the first one in hosts
  seen_at INTEGER NOT NULL
);
CREATE INDEX voice_presence_channel ON voice_presence(channel_id, joined_at);
CREATE TABLE voice_rooms (
  channel_id TEXT PRIMARY KEY REFERENCES channels(id) ON DELETE CASCADE,
  host TEXT,
  host_left_at INTEGER,
  state TEXT NOT NULL DEFAULT '{}',
  version INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE voice_requests (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
  user_id TEXT NOT NULL,
  track TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX voice_requests_channel ON voice_requests(channel_id, id);
