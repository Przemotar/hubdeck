-- One row per installation and week: a report sent again in the same week replaces the one before.
CREATE TABLE reports (
  install TEXT NOT NULL,
  week TEXT NOT NULL,
  version TEXT NOT NULL,
  os TEXT NOT NULL,
  body TEXT NOT NULL,
  PRIMARY KEY (install, week)
) WITHOUT ROWID;
CREATE INDEX reports_week ON reports (week);

-- Crash reports, each sent by a person's own click. Not tied to an installation.
CREATE TABLE crashes (
  id INTEGER PRIMARY KEY,
  day TEXT NOT NULL,
  version TEXT NOT NULL,
  os TEXT NOT NULL,
  place TEXT NOT NULL,
  body TEXT NOT NULL
);
CREATE INDEX crashes_day ON crashes (day);
