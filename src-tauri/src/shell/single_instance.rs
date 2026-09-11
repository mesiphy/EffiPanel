//! Single-instance guard via `tauri-plugin-single-instance`.
//!
//! Second launches notify the primary instance, which focuses and shows the panel.

use tauri::AppHandle;

use crate::shell::hotkeys;

/// Build the single-instance plugin. Must be the **first** plugin on the Builder.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_single_instance::init(|app: &AppHandle, _args, _cwd| {
        // Second launch → focus existing instance and show launcher panel.
        hotkeys::show_panel(app);
    })
}
