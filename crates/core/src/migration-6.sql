-- Money that goes into or out of the drawer without a sale. Above 0 is in, below 0 is out.
-- A mistake is not deleted: another line takes it back.
CREATE TABLE cash_move (
  id TEXT PRIMARY KEY, at INTEGER NOT NULL, amount INTEGER NOT NULL CHECK (amount <> 0),
  kind TEXT NOT NULL CHECK (kind IN ('expense', 'supplier', 'bank', 'owner', 'change', 'other')),
  note TEXT NOT NULL, undoes TEXT UNIQUE REFERENCES cash_move
) STRICT;
CREATE TRIGGER cash_move_fixed BEFORE UPDATE ON cash_move BEGIN SELECT RAISE(ABORT, 'fixed'); END;
CREATE TRIGGER cash_move_kept BEFORE DELETE ON cash_move BEGIN SELECT RAISE(ABORT, 'kept'); END;
ALTER TABLE day_close ADD COLUMN cash_to INTEGER NOT NULL DEFAULT 0;
