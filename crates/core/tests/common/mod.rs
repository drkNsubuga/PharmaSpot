#![allow(dead_code)]
use pharmaspot_core::App;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicI64, Ordering::Relaxed},
};

pub const PIN: &str = "2468";
/// Wednesday 30 December 2026, 09:00 in Kampala.
pub const START: i64 = 1_798_610_400_000;
pub const DAY: i64 = 86_400_000;

pub struct Shop {
    pub app: App,
    clock: Arc<AtomicI64>,
    pub recovery: String,
}

impl Shop {
    pub fn new() -> Self {
        let clock = Arc::new(AtomicI64::new(START));
        let read = clock.clone();
        let mut app = App::in_memory(Box::new(move || read.load(Relaxed))).unwrap();
        let input = json!({"name": "Test Pharmacy", "country": "UG", "currency": "UGX", "decimals": 0,
            "language": "en", "time_zone": "Africa/Kampala", "pin": PIN});
        let recovery = app.call("setup", &json!({"input": input})).unwrap().as_str().unwrap().to_string();
        Self { app, clock, recovery }
    }

    pub fn wait(&self, ms: i64) {
        self.clock.fetch_add(ms, Relaxed);
    }

    pub fn ok(&mut self, name: &str, args: Value) -> Value {
        self.app.call(name, &args).unwrap_or_else(|e| panic!("{name} failed: {e}"))
    }

    pub fn err(&mut self, name: &str, args: Value) -> String {
        match self.app.call(name, &args) {
            Ok(v) => panic!("{name} should fail, but returned {v}"),
            Err(e) => e.code,
        }
    }

    pub fn owner(&mut self) {
        self.ok("owner_unlock", json!({"pin": PIN}));
    }

    pub fn lock(&mut self) {
        self.ok("owner_lock", json!({}));
    }

    /// Tablets at 100, strips of 10 at 1,000 and boxes of 100 at 9,000.
    pub fn product(&mut self, name: &str, strength: &str) -> String {
        self.product_with(name, strength, "warn")
    }

    pub fn product_with(&mut self, name: &str, strength: &str, zero_rule: &str) -> String {
        let input = json!({"id": null, "name": name, "strength": strength, "form": "tablet", "brand": "", "shelf": "A1",
            "low": 20, "zero_rule": zero_rule, "barcodes": [format!("{name}{strength}").replace(' ', "")],
            "units": [{"name": "Tablet", "size": 1, "price": 100}, {"name": "Strip", "size": 10, "price": 1000}, {"name": "Box", "size": 100, "price": 9000}]});
        self.ok("save_product", json!({"input": input}))["id"].as_str().unwrap().into()
    }

    /// Counts and approves boxes of 100.
    pub fn receive(&mut self, product: &str, batch: &str, expires: &str, boxes: i64, cost: i64) {
        let line = json!({"product_id": product, "unit": 2, "batch": batch, "expires": expires, "qty": boxes});
        let id = self.ok("delivery_count", json!({"input": {"id": null, "supplier": "Medical Stores", "invoice": "1", "lines": [line]}}));
        self.owner();
        self.ok("delivery_approve", json!({"input": {"id": id, "stated": null, "costs": [cost]}}));
        self.lock();
    }

    pub fn stock(&mut self, product: &str) -> i64 {
        self.ok("product", json!({"id": product}))["stock"].as_i64().unwrap()
    }

    pub fn sell(&mut self, product: &str, unit: usize, qty: i64) -> Value {
        let cart = cart(&[(product, unit, qty)]);
        self.ok("sale_complete", json!({"id": id(), "cart": cart, "pay": cash(1_000_000_000)}))
    }
}

pub fn id() -> String {
    uuid::Uuid::now_v7().to_string()
}

pub fn cart(lines: &[(&str, usize, i64)]) -> Value {
    let lines: Vec<Value> = lines.iter().map(|(p, u, q)| json!({"product_id": p, "unit": u, "qty": q})).collect();
    json!({"lines": lines, "percent": 0, "amount": 0})
}

pub fn cash(given: i64) -> Value {
    json!({"method": "cash", "given": given, "reference": ""})
}
