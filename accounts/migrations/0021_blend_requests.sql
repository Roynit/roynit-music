-- Blend is opt-in: a friend's taste is read only when they switch sharing on for everyone (taste_open) or accept
-- this person's request. share_taste (default on) is no longer used.
ALTER TABLE users ADD COLUMN taste_open INTEGER NOT NULL DEFAULT 0;
CREATE TABLE blend_requests (
  owner TEXT NOT NULL,
  asker TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending',
  created_at INTEGER NOT NULL,
  PRIMARY KEY (owner, asker)
);
CREATE INDEX blend_requests_owner ON blend_requests(owner, status);
