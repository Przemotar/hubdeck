-- How often the coffee button of HubDeck's card was pressed, by day. A number and nothing about who.
CREATE TABLE clicks (
  day TEXT NOT NULL,
  what TEXT NOT NULL,
  n INTEGER NOT NULL,
  PRIMARY KEY (day, what)
);
