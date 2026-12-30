-- Money: whole minor units. Quantities: whole base units (one tablet). Times: Unix milliseconds, UTC.
CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;

CREATE TABLE product (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, strength TEXT NOT NULL, form TEXT NOT NULL,
  brand TEXT NOT NULL, shelf TEXT NOT NULL, low INTEGER NOT NULL,
  zero_rule TEXT NOT NULL CHECK (zero_rule IN ('warn', 'block')),
  recount INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX product_name ON product (lower(name));

CREATE TABLE product_unit (
  product_id TEXT NOT NULL REFERENCES product, pos INTEGER NOT NULL, name TEXT NOT NULL,
  size INTEGER NOT NULL CHECK (size > 0), price INTEGER NOT NULL CHECK (price >= 0),
  PRIMARY KEY (product_id, pos)
) STRICT;

CREATE TABLE product_barcode (
  code TEXT PRIMARY KEY, product_id TEXT NOT NULL REFERENCES product, unit_pos INTEGER NOT NULL
) STRICT;

CREATE INDEX barcode_product ON product_barcode (product_id);

-- The batch with an empty code holds stock whose batch is unknown, and shortages.
CREATE TABLE batch (
  id TEXT PRIMARY KEY, product_id TEXT NOT NULL REFERENCES product, code TEXT NOT NULL,
  expires TEXT NOT NULL, -- 'YYYY-MM', usable to the end of that month; '' when unknown
  qty INTEGER NOT NULL DEFAULT 0,
  cost INTEGER NOT NULL DEFAULT 0, cost_size INTEGER NOT NULL DEFAULT 1, -- cost of a pack, units in it
  UNIQUE (product_id, code, expires, cost, cost_size)
) STRICT;

CREATE TABLE stock_movement (
  id INTEGER PRIMARY KEY AUTOINCREMENT, product_id TEXT NOT NULL REFERENCES product,
  batch_id TEXT NOT NULL REFERENCES batch, qty INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('delivery', 'sale', 'refund', 'count', 'disposal')),
  ref TEXT NOT NULL, -- the sale line, or the delivery
  note TEXT NOT NULL DEFAULT '', at INTEGER NOT NULL
) STRICT;
CREATE INDEX movement_product ON stock_movement (product_id, id);
CREATE INDEX movement_ref ON stock_movement (ref);

CREATE TABLE sale (
  id TEXT PRIMARY KEY, number INTEGER NOT NULL UNIQUE, at INTEGER NOT NULL,
  gross INTEGER NOT NULL, discount INTEGER NOT NULL, total INTEGER NOT NULL,
  CHECK (total = gross - discount AND discount >= 0 AND total >= 0)
) STRICT;
CREATE INDEX sale_at ON sale (at);
CREATE INDEX sale_total ON sale (total);

CREATE TABLE sale_line (
  id TEXT PRIMARY KEY, sale_id TEXT NOT NULL REFERENCES sale, pos INTEGER NOT NULL,
  product_id TEXT NOT NULL REFERENCES product, name TEXT NOT NULL, unit TEXT NOT NULL,
  unit_size INTEGER NOT NULL, qty INTEGER NOT NULL CHECK (qty > 0), price INTEGER NOT NULL,
  net INTEGER NOT NULL, cost INTEGER NOT NULL -- net: after its share of the discount
) STRICT;
CREATE INDEX sale_line_product ON sale_line (product_id);
CREATE INDEX sale_line_sale ON sale_line (sale_id);

CREATE TABLE payment (
  id TEXT PRIMARY KEY, sale_id TEXT NOT NULL REFERENCES sale,
  method TEXT NOT NULL CHECK (method IN ('cash', 'mobile', 'card')),
  amount INTEGER NOT NULL, given INTEGER NOT NULL, reference TEXT NOT NULL
) STRICT;
CREATE INDEX payment_sale ON payment (sale_id);

CREATE TABLE refund (
  id TEXT PRIMARY KEY, sale_id TEXT NOT NULL REFERENCES sale, at INTEGER NOT NULL,
  total INTEGER NOT NULL, reason TEXT NOT NULL, to_shelf INTEGER NOT NULL, method TEXT NOT NULL
) STRICT;
CREATE INDEX refund_sale ON refund (sale_id);
CREATE INDEX refund_at ON refund (at);

CREATE TABLE refund_line (
  refund_id TEXT NOT NULL REFERENCES refund, sale_line_id TEXT NOT NULL REFERENCES sale_line,
  qty INTEGER NOT NULL CHECK (qty > 0), amount INTEGER NOT NULL, cost INTEGER NOT NULL
) STRICT;
CREATE INDEX refund_line_refund ON refund_line (refund_id);
CREATE INDEX refund_line_sale_line ON refund_line (sale_line_id);

CREATE TABLE delivery (
  id TEXT PRIMARY KEY, supplier TEXT NOT NULL, invoice TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('waiting', 'recount', 'approved')),
  counted_at INTEGER NOT NULL, approved_at INTEGER, stated INTEGER, lines TEXT NOT NULL
) STRICT;

CREATE TABLE held_sale (id TEXT PRIMARY KEY, at INTEGER NOT NULL, body TEXT NOT NULL) STRICT;

CREATE TABLE day_close (
  id TEXT PRIMARY KEY, at INTEGER NOT NULL, float_amount INTEGER NOT NULL,
  expected INTEGER NOT NULL, counted INTEGER NOT NULL, note TEXT NOT NULL
) STRICT;

CREATE TABLE audit_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL, action TEXT NOT NULL, detail TEXT NOT NULL
) STRICT;

-- Records of money and stock are only ever added.
CREATE TRIGGER sale_fixed BEFORE UPDATE ON sale BEGIN SELECT RAISE(ABORT, 'fixed'); END;
CREATE TRIGGER sale_kept BEFORE DELETE ON sale BEGIN SELECT RAISE(ABORT, 'kept'); END;
CREATE TRIGGER sale_line_fixed BEFORE UPDATE ON sale_line BEGIN SELECT RAISE(ABORT, 'fixed'); END;
CREATE TRIGGER sale_line_kept BEFORE DELETE ON sale_line BEGIN SELECT RAISE(ABORT, 'kept'); END;
CREATE TRIGGER payment_fixed BEFORE UPDATE ON payment BEGIN SELECT RAISE(ABORT, 'fixed'); END;
CREATE TRIGGER payment_kept BEFORE DELETE ON payment BEGIN SELECT RAISE(ABORT, 'kept'); END;
CREATE TRIGGER refund_fixed BEFORE UPDATE ON refund BEGIN SELECT RAISE(ABORT, 'fixed'); END;
CREATE TRIGGER refund_kept BEFORE DELETE ON refund BEGIN SELECT RAISE(ABORT, 'kept'); END;
CREATE TRIGGER movement_fixed BEFORE UPDATE ON stock_movement BEGIN SELECT RAISE(ABORT, 'fixed'); END;
CREATE TRIGGER movement_kept BEFORE DELETE ON stock_movement BEGIN SELECT RAISE(ABORT, 'kept'); END;
CREATE TRIGGER audit_fixed BEFORE UPDATE ON audit_log BEGIN SELECT RAISE(ABORT, 'fixed'); END;
CREATE TRIGGER audit_kept BEFORE DELETE ON audit_log BEGIN SELECT RAISE(ABORT, 'kept'); END;
