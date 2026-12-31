-- A batch that must not be sold: the authority or the maker recalled it. `code` has only letters and digits, so
-- "P-63" and "p63" are the same, and it also stops deliveries that arrive later.
CREATE TABLE recall (
  id INTEGER PRIMARY KEY AUTOINCREMENT, product_id TEXT NOT NULL REFERENCES product, code TEXT NOT NULL,
  at INTEGER NOT NULL, lifted_at INTEGER
) STRICT;
CREATE UNIQUE INDEX recall_open ON recall (product_id, code) WHERE lifted_at IS NULL;
CREATE TRIGGER recall_kept BEFORE DELETE ON recall BEGIN SELECT RAISE(ABORT, 'kept'); END;
