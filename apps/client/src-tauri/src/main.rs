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
            // PHARMASPOT_FOLDER keeps everything in one place, for tests or a USB stick.
            let (folder, backups) = match std::env::var_os("PHARMASPOT_FOLDER").map(std::path::PathBuf::from) {
                Some(own) => (own.clone(), own.join("backups")),
                None => (app.path().app_data_dir()?, app.path().document_dir()?.join("PharmaSpot backups")),
            };
            std::fs::create_dir_all(&folder)?;
            let mut shop = App::open(&folder.join("shop.db"));
            if let Ok(shop) = &mut shop {
                shop.keep_backups_in(backups);
                // Electron keeps its data here on every system.
                shop.look_for_v1_in(app.path().config_dir()?.join("PharmaSpot/server/databases"));
            }
            app.manage(Shop(Mutex::new(shop)));
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    if let Ok(shop) = &*handle.state::<Shop>().0.lock().unwrap_or_else(PoisonError::into_inner) {
                        let _ = shop.backup_if_due(); // the Backup page shows when the last one was made
                    }
                    std::thread::sleep(std::time::Duration::from_secs(600));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![core])
        .run(tauri::generate_context!())
        .expect("PharmaSpot could not start");
}
