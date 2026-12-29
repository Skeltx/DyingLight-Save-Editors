#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    dl_app_core::builder(dl_core::GameId::Beast)
        .run(tauri::generate_context!())
        .expect("ne udalos zapustit redaktor");
}

