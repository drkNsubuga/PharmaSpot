-- VAT is inside the price. Rates are hundredths of a percent: 1650 is 16.5%. Old sales keep no VAT.
ALTER TABLE product ADD COLUMN vat INTEGER NOT NULL DEFAULT 0 CHECK (vat IN (0, 1));
ALTER TABLE sale_line ADD COLUMN vat_rate INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sale_line ADD COLUMN vat INTEGER NOT NULL DEFAULT 0;
ALTER TABLE refund_line ADD COLUMN vat INTEGER NOT NULL DEFAULT 0;
