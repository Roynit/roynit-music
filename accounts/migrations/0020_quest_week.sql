-- Weekly quests already paid out. Their progress is added up from the week's quest_day rows.
CREATE TABLE quest_week (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  week INTEGER NOT NULL,
  quest TEXT NOT NULL,
  PRIMARY KEY (user_id, week, quest)
);
