use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Runtime, Theme, Window};
use tauri_plugin_autostart::ManagerExt;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AppSettings {
    pub language: String,
    pub theme_mode: ThemeMode,
    pub start_at_login: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "zh-CN".to_string(),
            theme_mode: ThemeMode::System,
            start_at_login: false,
        }
    }
}

fn get_settings_path<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to get app config directory: {e}"))?;

    fs::create_dir_all(&app_dir)
        .map_err(|e| format!("Failed to create app config directory: {e}"))?;
    Ok(app_dir.join("settings.json"))
}

fn write_settings<R: Runtime>(app: &AppHandle<R>, settings: &AppSettings) -> Result<(), String> {
    let settings_path = get_settings_path(app)?;
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;
    fs::write(settings_path, json).map_err(|e| format!("Failed to write settings: {e}"))
}

#[tauri::command]
pub fn get_settings<R: Runtime>(app: AppHandle<R>) -> Result<AppSettings, String> {
    let settings_path = get_settings_path(&app)?;

    if !settings_path.exists() {
        let default_settings = AppSettings::default();
        write_settings(&app, &default_settings)?;

        return Ok(default_settings);
    }

    let content = fs::read_to_string(&settings_path)
        .map_err(|e| format!("Failed to read settings file: {}", e))?;

    serde_json::from_str(&content).map_err(|e| format!("Failed to parse settings JSON: {}", e))
}

#[tauri::command]
pub fn save_settings<R: Runtime>(app: AppHandle<R>, settings: AppSettings) -> Result<(), String> {
    write_settings(&app, &settings)
}

#[tauri::command]
pub fn set_language<R: Runtime>(app: AppHandle<R>, language: String) -> Result<(), String> {
    let mut settings = get_settings(app.clone())?;
    settings.language = language;
    save_settings(app, settings)
}

#[tauri::command]
pub fn set_theme_mode<R: Runtime>(app: AppHandle<R>, theme_mode: ThemeMode) -> Result<(), String> {
    let mut settings = get_settings(app.clone())?;
    settings.theme_mode = theme_mode;
    save_settings(app, settings)
}

#[tauri::command]
pub fn get_system_theme<R: Runtime>(window: Window<R>) -> Result<bool, String> {
    match window.theme() {
        Ok(Theme::Dark) => Ok(true),
        Ok(Theme::Light) => Ok(false),
        Ok(_) => Ok(false),
        Err(e) => Err(format!("Failed to get system theme: {}", e)),
    }
}

#[tauri::command]
pub fn check_autolaunch<R: Runtime>(app: AppHandle<R>) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| format!("Failed to check autolaunch status: {}", e))
}

#[tauri::command]
pub fn set_autolaunch<R: Runtime>(app: AppHandle<R>, enable: bool) -> Result<(), String> {
    let mut settings = get_settings(app.clone())?;
    let was_enabled = app
        .autolaunch()
        .is_enabled()
        .map_err(|e| format!("Failed to check autolaunch: {e}"))?;

    if enable {
        app.autolaunch()
            .enable()
            .map_err(|e| format!("Failed to enable autolaunch: {e}"))?;
    } else {
        app.autolaunch()
            .disable()
            .map_err(|e| format!("Failed to disable autolaunch: {e}"))?;
    }

    settings.start_at_login = enable;
    if let Err(write_error) = write_settings(&app, &settings) {
        let rollback_result = if was_enabled {
            app.autolaunch().enable()
        } else {
            app.autolaunch().disable()
        };

        return match rollback_result {
            Ok(_) => Err(format!(
                "Failed to persist autolaunch setting; restored the previous OS state: {write_error}"
            )),
            Err(rollback_error) => Err(format!(
                "Failed to persist autolaunch setting ({write_error}) and failed to restore the previous OS state: {rollback_error}"
            )),
        };
    }

    Ok(())
}
