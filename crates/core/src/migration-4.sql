-- When somebody last counted a product, so the app can suggest the next shelf.
ALTER TABLE product ADD COLUMN counted_at INTEGER NOT NULL DEFAULT 0;
CREATE INDEX movement_disposal ON stock_movement (at) WHERE kind = 'disposal';
