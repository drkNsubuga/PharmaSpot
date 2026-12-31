-- Room for what comes from PharmaSpot 1.x: its order numbers, and products that were deleted there but appear in old sales.
ALTER TABLE sale ADD COLUMN old_number TEXT NOT NULL DEFAULT '';
CREATE INDEX sale_old_number ON sale (old_number) WHERE old_number <> '';
ALTER TABLE product ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
