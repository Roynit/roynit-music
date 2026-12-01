-- Unread messages, found from either side of a chat without reading the whole messages table. Only unread rows are in
-- these indexes, so they stay tiny and finding someone's unread messages reads just those rows.
CREATE INDEX messages_unread_low ON messages(low, sender) WHERE read = 0;
CREATE INDEX messages_unread_high ON messages(high, sender) WHERE read = 0;
-- Someone's newest message from either side, for the phone's inbox long poll, without walking back through everyone's.
CREATE INDEX messages_low_id ON messages(low, id);
CREATE INDEX messages_high_id ON messages(high, id);
