//! `pharmaspot-devserver <folder with the web build> [port]`
//! Each value of the `x-shop` header gets its own empty shop in memory; "demo…" gets sample products, "busy…" also nine days of sales.
//! `/clock` moves the clock of one shop by a number of days, for tests of a wrong date.
mod demo;

use pharmaspot_core::App;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering::Relaxed},
    },
    time::Instant,
};
use tiny_http::{Header, Method, Request, Response, Server};

/// Wednesday 30 December 2026, 14:00 in Kampala. Tests always see the same calendar.
const NOW: i64 = 1_798_628_400_000;

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("valid header")
}

/// A shop and the clock it reads.
struct Shop {
    app: App,
    start: Arc<AtomicI64>,
}

/// Every shop has its own lock, so preparing one never keeps the others waiting.
type Shops = Mutex<HashMap<String, Arc<Mutex<Option<Shop>>>>>;

fn new_shop(name: &str) -> pharmaspot_core::Result<Shop> {
    let (started, start) = (Instant::now(), Arc::new(AtomicI64::new(NOW)));
    let read = start.clone();
    let mut app = App::in_memory(Box::new(move || read.load(Relaxed) + started.elapsed().as_millis() as i64))?;
    let backups = std::env::temp_dir().join("pharmaspot-devserver").join(name);
    if name.starts_with("demo") || name.starts_with("busy") {
        start.store(NOW - 40 * 86_400_000, Relaxed); // so one batch has expired since it arrived
        demo::fill(&mut app)?;
        if name.starts_with("busy") {
            for day in (1..=9).rev() {
                start.store(NOW - day * 86_400_000, Relaxed);
                if day == 1 {
                    app.keep_backups_in(backups.clone()); // one copy is enough to show, and writing them is slow
                }
                demo::trade(&mut app, day as usize)?;
            }
        }
        start.store(NOW, Relaxed);
    }
    app.keep_backups_in(backups);
    Ok(Shop { app, start })
}

fn answer(shops: &Shops, request: &mut Request) -> Result<Value, Value> {
    let bad = |e: String| json!({"code": "bad_request", "about": e});
    let name = request.headers().iter().find(|h| h.field.equiv("x-shop")).map_or("demo".into(), |h| h.value.to_string());
    let body: Value = serde_json::from_reader(request.as_reader()).map_err(|e| bad(e.to_string()))?;
    let shop = shops.lock().map_err(|e| bad(e.to_string()))?.entry(name.clone()).or_default().clone();
    let mut shop = shop.lock().map_err(|e| bad(e.to_string()))?;
    if shop.is_none() {
        *shop = Some(new_shop(&name).map_err(|e| bad(e.to_string()))?);
    }
    let Shop { app, start } = shop.as_mut().expect("just made");
    if request.url() == "/clock" {
        start.store(NOW + body["days"].as_i64().unwrap_or(0) * 86_400_000, Relaxed);
        return Ok(Value::Null);
    }
    app.call(body["name"].as_str().unwrap_or_default(), &body["args"]).map_err(|e| json!(e))
}

fn file(root: &Path, url: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    let path = PathBuf::from(url.split(['?', '#']).next().unwrap_or("").trim_start_matches('/'));
    let safe = path.components().all(|c| matches!(c, Component::Normal(_)));
    let found = Some(root.join(&path)).filter(|p| safe && p.is_file());
    let page = found.unwrap_or_else(|| root.join("index.html"));
    let kind = match page.extension().and_then(|e| e.to_str()) {
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json",
        _ => "text/html; charset=utf-8",
    };
    Response::from_data(fs::read(page).unwrap_or_default()).with_header(header("content-type", kind))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().expect("folder with the web build"));
    let port = args.next().unwrap_or("4173".into());
    let server = Server::http(format!("127.0.0.1:{port}")).expect("port is free");
    let _ = fs::remove_dir_all(std::env::temp_dir().join("pharmaspot-devserver"));
    println!("http://127.0.0.1:{port}");
    let shops = Shops::default();
    std::thread::scope(|s| {
        for request in server.incoming_requests() {
            s.spawn(|| serve(&root, &shops, request));
        }
    });
}

fn serve(root: &Path, shops: &Shops, mut request: Request) {
    let sent = if *request.method() == Method::Post && ["/call", "/clock"].contains(&request.url()) {
        let (status, body) = match answer(shops, &mut request) {
            Ok(v) => (200, v),
            Err(e) => (422, e),
        };
        request.respond(Response::from_string(body.to_string()).with_status_code(status).with_header(header("content-type", "application/json")))
    } else {
        let page = file(root, request.url());
        request.respond(page)
    };
    if let Err(e) = sent {
        eprintln!("{e}");
    }
}
