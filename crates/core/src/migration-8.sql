-- The drawer, counted while the owner was away. The numbers say up to which sale it was counted.
CREATE TABLE cash_count (
  id TEXT PRIMARY KEY, at INTEGER NOT NULL, counted INTEGER NOT NULL CHECK (counted >= 0), note TEXT NOT NULL,
  sale_to INTEGER NOT NULL, refund_to INTEGER NOT NULL, cash_to INTEGER NOT NULL, approved_at INTEGER
) STRICT;
CREATE TRIGGER cash_count_kept BEFORE DELETE ON cash_count BEGIN SELECT RAISE(ABORT, 'kept'); END;
-- 1: staff added it, and the owner has not looked at the price yet.
ALTER TABLE product ADD COLUMN unchecked INTEGER NOT NULL DEFAULT 0;
