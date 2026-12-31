//! One door into the core. The desktop app and the test server both call `App::call`.
use crate::{App, Error, Result};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> Result<T> {
    serde_json::from_value(args.get(name).cloned().unwrap_or(Value::Null)).map_err(|e| Error::about("bad_request", format!("{name}: {e}")))
}

fn out<T: Serialize>(value: T) -> Result<Value> {
    Ok(serde_json::to_value(value)?)
}

impl App {
    /// Keep in step with `Api` in apps/client/src/lib/core.ts.
    pub fn call(&mut self, name: &str, a: &Value) -> Result<Value> {
        let text = |n: &str| arg::<String>(a, n);
        // A wrong date blocks good medicine and spoils the records, so first somebody looks at it.
        if !["status", "clock_right", "logo"].contains(&name) && self.clock_doubt().is_some_and(|d| d.ahead) {
            return Err(Error::new("clock_ahead"));
        }
        match name {
            "status" => out(self.status()?),
            "clock_right" => out(self.clock_right()?),
            "setup" => out(self.setup(arg(a, "input")?)?),
            "save_shop" => out(self.save_shop(arg(a, "shop")?)?),
            "logo" => out(self.logo()?),
            "save_logo" => out(self.save_logo(&text("content")?)?),
            "owner_unlock" => out(self.owner_unlock(&text("pin")?)?),
            "owner_confirm" => out(self.require_owner()?),
            "owner_lock" => {
                self.owner_lock();
                out(())
            }
            "owner_recover" => out(self.owner_recover(&text("code")?, &text("pin")?)?),
            "owner_change_pin" => out(self.owner_change_pin(&text("pin")?)?),
            "owner_new_code" => out(self.owner_new_code()?),
            "search" => out(self.search(&text("query")?, arg(a, "limit")?)?),
            "popular" => out(self.popular()?),
            "scan" => out(self.scan(&text("code")?)?),
            "product" => out(self.product(&text("id")?)?),
            "pictures" => out(self.pictures(arg(a, "ids")?)?),
            "save_product" => out(self.save_product(arg(a, "input")?)?),
            "product_retire" => out(self.product_retire(&text("id")?, arg(a, "retired")?)?),
            "products_checked" => out(self.products_checked(arg(a, "ids")?)?),
            "products_vat" => out(self.products_vat(arg(a, "ids")?, arg(a, "vat")?)?),
            "products_shelf" => out(self.products_shelf(arg(a, "ids")?, &text("shelf")?)?),
            "strengths" => out(self.strengths()?),
            "products_strength" => out(self.products_strength(arg(a, "list")?)?),
            "retired" => out(self.retired()?),
            "sale_quote" => out(self.sale_quote(arg(a, "cart")?)?),
            "sale_complete" => out(self.sale_complete(&text("id")?, arg(a, "cart")?, arg(a, "pay")?)?),
            "hold" => out(self.hold(arg(a, "cart")?)?),
            "held" => out(self.held()?),
            "held_drop" => out(self.held_drop(&text("id")?)?),
            "resume" => out(self.resume(&text("id")?)?),
            "receipts" => out(self.receipts(&text("query")?)?),
            "refund" => out(self.refund(arg(a, "input")?)?),
            "recall_find" => out(self.recall_find(&text("code")?)?),
            "recall_start" => out(self.recall_start(&text("product")?, &text("code")?)?),
            "recall_lift" => out(self.recall_lift(&text("product")?, &text("code")?)?),
            "recall" => out(self.recall(&text("product")?, &text("code")?)?),
            "stock_list" => out(self.stock_list(&text("query")?)?),
            "stock_detail" => out(self.stock_detail(&text("id")?)?),
            "dispose" => out(self.dispose(&text("batch")?, arg(a, "qty")?, &text("reason")?)?),
            "batch_correct" => out(self.batch_correct(&text("batch")?, &text("code")?, &text("expires")?)?),
            "stock_mark" => out(self.stock_mark()?),
            "count_compare" => out(self.count_compare(arg(a, "lines")?)?),
            "count_apply" => out(self.count_apply(arg(a, "lines")?, &text("reason")?)?),
            "delivery_count" => out(self.delivery_count(arg(a, "input")?)?),
            "deliveries" => out(self.deliveries()?),
            "delivery_recount" => out(self.delivery_recount(&text("id")?)?),
            "delivery_approve" => out(self.delivery_approve(arg(a, "input")?)?),
            "cash_move" => out(self.cash_move(arg(a, "input")?)?),
            "cash_moves" => out(self.cash_moves()?),
            "cash_undo" => out(self.cash_undo(&text("id")?)?),
            "cash_check" => out(self.cash_check()?),
            "cash_send" => out(self.cash_send(&text("id")?, arg(a, "counted")?, &text("note")?)?),
            "cash_waiting" => out(self.cash_waiting()?),
            "cash_approve" => out(self.cash_approve(&text("id")?, &text("note")?)?),
            "day_close" => out(self.day_close(arg(a, "counted")?, arg(a, "leave")?, &text("note")?)?),
            "report_today" => out(self.report_today()?),
            "past_totals" => out(self.past_totals(&text("period")?, &text("from")?, &text("to")?)?),
            "past_sales" => out(self.past_sales(&text("from")?, &text("to")?, arg(a, "after")?)?),
            "past_sale" => out(self.past_sale(&text("id")?)?),
            "past_cash_ups" => out(self.past_cash_ups(arg(a, "after")?)?),
            "past_deliveries" => out(self.past_deliveries(arg(a, "after")?)?),
            "past_changes" => out(self.past_changes(&text("kind")?, arg(a, "after")?)?),
            "backups" => out(self.backups()?),
            "backup_now" => {
                let name = self.backup_now()?;
                // Somebody is waiting for the answer, so the second folder gets it now. A missing stick is shown on the page.
                if let Some(done) = self.copy_out_due()?.and_then(|c| c.run().ok()) {
                    self.copied_out(&done)?;
                }
                out(name)
            }
            "backup_second" => out(self.backup_second(&text("folder")?)?),
            "restore" => out(self.restore(&text("name")?)?),
            "sheet_read" => out(self.sheet_read(&text("file")?, arg(a, "words")?)?),
            "sheet_check" => out(self.sheet_check(arg(a, "columns")?)?),
            "sheet_import" => out(self.sheet_import()?),
            "sheet_export" => out(self.sheet_export(arg(a, "input")?)?),
            "v1_read" => out(self.v1_read(arg(a, "file")?)?),
            "v1_next_picture" => out(self.v1_next_picture()?),
            "v1_save_picture" => out(self.v1_save_picture(&text("content")?)?),
            "v1_import" => out(self.v1_import()?),
            _ => Err(Error::about("bad_request", name)),
        }
    }
}
