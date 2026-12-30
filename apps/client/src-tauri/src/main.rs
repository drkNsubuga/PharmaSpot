// No extra console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use pharmaspot_core::{App, Error};
use serde_json::Value;
use std::sync::{Mutex, PoisonError};
use tauri::{Manager, State};

/// The shop, or the reason it could not be opened. The screen shows that reason.
struct Shop(Mutex<Result<App, Error>>);

/// The only command. Every rule and permission is checked inside the core.
#[tauri::command(async)]
fn core(shop: State<Shop>, name: &str, args: Value) -> Result<Value, Error> {
    let mut shop = shop.0.lock().unwrap_or_else(PoisonError::into_inner);
    shop.as_mut().map_err(|e| e.clone())?.call(name, &args)
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let folder = app.path().app_data_dir()?;
            std::fs::create_dir_all(&folder)?;
            app.manage(Shop(Mutex::new(App::open(&folder.join("shop.db")))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![core])
        .run(tauri::generate_context!())
        .expect("PharmaSpot could not start");
}
