// No extra console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use pharmaspot_core::{App, Error};
use serde_json::Value;
use std::sync::{Mutex, PoisonError};
use tauri::{Manager, State};

/// The shop, or the reason it could not be opened. The screen shows that reason.
struct Shop(Mutex<Result<App, Error>>);

/// Every rule and permission is checked inside the core.
#[tauri::command(async)]
fn core(shop: State<Shop>, name: &str, args: Value) -> Result<Value, Error> {
    let mut shop = shop.0.lock().unwrap_or_else(PoisonError::into_inner);
    shop.as_mut().map_err(|e| e.clone())?.call(name, &args)
}

/// Pages about PharmaSpot that a person may open in the browser. Nothing else can be opened from the screens.
const OUR_PAGES: [&str; 2] = ["https://github.com/drkNsubuga/PharmaSpot", "https://drknsubuga.github.io/PharmaSpot/"];

fn is_our_page(address: &str) -> bool {
    let rest = OUR_PAGES.iter().find_map(|page| address.strip_prefix(page));
    let plain = address.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~:/?#=&%+".contains(&b)) && !address.contains("..");
    plain && rest.is_some_and(|r| r.is_empty() || address.starts_with(OUR_PAGES[1]) || r.starts_with(['/', '?']))
}

#[tauri::command(async)]
fn open_page(address: &str) -> Result<(), Error> {
    if !is_our_page(address) {
        return Err(Error::new("bad_request"));
    }
    open::that_detached(address).map_err(|_| Error::about("no_browser", address))
}

fn main() {
    tauri::Builder::default()
        // Two windows would show two open sales in one shop. Starting the app again brings the first one to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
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
        .invoke_handler(tauri::generate_handler![core, open_page])
        .run(tauri::generate_context!())
        .expect("PharmaSpot could not start");
}

#[cfg(test)]
mod tests {
    use super::is_our_page;

    #[test]
    fn only_pages_about_pharmaspot_open() {
        for good in [
            "https://github.com/drkNsubuga/PharmaSpot",
            "https://github.com/drkNsubuga/PharmaSpot/issues/new?template=bug.yml&version=2.0.0-alpha.1&system=Windows",
            "https://drknsubuga.github.io/PharmaSpot/",
            "https://drknsubuga.github.io/PharmaSpot/problems",
        ] {
            assert!(is_our_page(good), "{good}");
        }
        for bad in [
            "https://github.com/drkNsubuga/PharmaSpot-evil",
            "https://github.com/drkNsubuga/PharmaSpot.evil.com",
            "https://github.com/drkNsubuga/PharmaSpot/../../evil/evil",
            "https://github.com/drkNsubuga/PharmaSpot/ & calc",
            "https://evil.com/https://github.com/drkNsubuga/PharmaSpot/",
            "http://github.com/drkNsubuga/PharmaSpot/",
            "file:///C:/Windows/System32/calc.exe",
            "calc.exe",
            "",
        ] {
            assert!(!is_our_page(bad), "{bad}");
        }
    }
}
