-- Crash reports people chose to send. The same crash is one row, however often it is sent.
CREATE TABLE IF NOT EXISTS crash (
  id TEXT PRIMARY KEY,
  first INTEGER NOT NULL,
  last INTEGER NOT NULL,
  times INTEGER NOT NULL DEFAULT 1,
  version TEXT NOT NULL,
  system TEXT NOT NULL,
  part TEXT NOT NULL,
  report TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS crash_last ON crash (last);
-- How often something with a daily limit was used. `who` is a hash that changes every day.
CREATE TABLE IF NOT EXISTS used (
  day TEXT NOT NULL,
  what TEXT NOT NULL,
  who TEXT NOT NULL,
  times INTEGER NOT NULL DEFAULT 1,
  PRIMARY KEY (day, what, who)
);
