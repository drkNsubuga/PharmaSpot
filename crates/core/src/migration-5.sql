-- The time of the newest record, so a wrong computer clock is noticed. Triggers, so no command can forget it.
INSERT OR IGNORE INTO setting SELECT 'last_at', CAST(at AS TEXT) FROM audit_log ORDER BY id DESC LIMIT 1;
CREATE TRIGGER audit_seen AFTER INSERT ON audit_log BEGIN
  INSERT INTO setting VALUES ('last_at', CAST(NEW.at AS TEXT)) ON CONFLICT (key) DO UPDATE SET value = excluded.value;
END;
CREATE TRIGGER movement_seen AFTER INSERT ON stock_movement BEGIN
  INSERT INTO setting VALUES ('last_at', CAST(NEW.at AS TEXT)) ON CONFLICT (key) DO UPDATE SET value = excluded.value;
END;
-- A cash-up counts to a sale, not to a time: the drawer is right whatever the clock says.
ALTER TABLE day_close ADD COLUMN sale_to INTEGER NOT NULL DEFAULT 0;
ALTER TABLE day_close ADD COLUMN refund_to INTEGER NOT NULL DEFAULT 0;
UPDATE day_close SET sale_to = (SELECT coalesce(max(number), 0) FROM sale WHERE at <= day_close.at), refund_to = (SELECT count(*) FROM refund WHERE at <= day_close.at);
