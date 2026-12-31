// No extra console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use pharmaspot_core::{App, Error, ExportInput};
use serde_json::Value;
use std::sync::{
    Mutex, PoisonError,
    mpsc::{Sender, channel},
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

/// The shop, or the reason it could not be opened. The screen shows that reason.
struct Shop(Mutex<Result<App, Error>>);

/// Wakes the thread that makes backups, so a day that was just closed is safe before somebody switches the computer off.
struct Copies(Mutex<Sender<()>>);

/// Every rule and permission is checked inside the core.
#[tauri::command(async)]
fn core(shop: State<Shop>, copies: State<Copies>, name: &str, args: Value) -> Result<Value, Error> {
    let answer = shop.0.lock().unwrap_or_else(PoisonError::into_inner).as_mut().map_err(|e| e.clone())?.call(name, &args);
    if answer.is_ok() && ["day_close", "cash_send", "restore"].contains(&name) {
        let _ = copies.0.lock().unwrap_or_else(PoisonError::into_inner).send(());
    }
    answer
}

/// Asks for a folder with the window of the system. None when the person goes back.
#[tauri::command(async)]
fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    let folder = app.dialog().file().blocking_pick_folder()?;
    Some(folder.into_path().ok()?.display().to_string())
}

/// Makes a spreadsheet and asks where to save it. False when the person goes back.
/// The screens cannot choose what is written or where: the core makes the file, and the person picks the place.
#[tauri::command(async)]
fn save_sheet(app: tauri::AppHandle, shop: State<Shop>, input: ExportInput) -> Result<bool, Error> {
    // The shop is free again before the window opens, so a sale never waits for it.
    let sheet = shop.0.lock().unwrap_or_else(PoisonError::into_inner).as_mut().map_err(|e| e.clone())?.sheet_export(input)?;
    let Some(place) = app.dialog().file().set_file_name(&sheet.name).add_filter("Excel", &["xlsx"]).blocking_save_file() else {
        return Ok(false);
    };
    let failed = |e: String| Error::about("sheet_not_saved", e);
    let place = place.into_path().map_err(|e| failed(e.to_string()))?;
    std::fs::write(place, sheet.content.0).map_err(|e| failed(e.to_string()))?;
    Ok(true)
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
        .plugin(tauri_plugin_dialog::init())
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
            let (wake, woken) = channel();
            app.manage(Copies(Mutex::new(wake)));
            std::thread::spawn(move || {
                let shop = handle.state::<Shop>();
                let lock = || shop.0.lock().unwrap_or_else(PoisonError::into_inner);
                loop {
                    // The Backup page shows when the last copy was made, and when one last went to the second folder.
                    let out = lock().as_ref().ok().and_then(|shop| {
                        let _ = shop.backup_if_due();
                        shop.copy_out_due().ok().flatten()
                    });
                    // Not while holding the shop: a slow stick must not stop a sale.
                    if let Some(name) = out.and_then(|copy| copy.run().ok())
                        && let Ok(shop) = &*lock()
                    {
                        let _ = shop.copied_out(&name);
                    }
                    let _ = woken.recv_timeout(std::time::Duration::from_secs(600));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![core, open_page, pick_folder, save_sheet])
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
