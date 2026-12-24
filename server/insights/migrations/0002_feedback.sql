-- What people wrote on the author's card, each sent by their own click. Not tied to an installation.
CREATE TABLE feedback (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  day TEXT NOT NULL,
  version TEXT NOT NULL,
  os TEXT NOT NULL,
  kind TEXT NOT NULL,
  text TEXT NOT NULL,
  contact TEXT NOT NULL
);
CREATE INDEX feedback_day ON feedback (day);
