use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use std::fs;
use std::path::PathBuf;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const WHATSAPP_WEB_URL: &str = "https://web.whatsapp.com/";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36 Edg/134.0.0.0";

const DEFAULT_CUSTOM_CSS: &str = include_str!("../../custom/custom.css");
const DEFAULT_CUSTOM_JS: &str = include_str!("../../custom/custom.js");

fn load_custom_asset(app: &tauri::AppHandle, filename: &str, fallback: &str) -> String {
    if let Ok(config_dir) = app.path().app_config_dir() {
        let custom_path = config_dir.join(filename);
        if let Ok(contents) = fs::read_to_string(custom_path) {
            return contents;
        }
    }
    fallback.to_string()
}

/// Resolves the WebView2 user-data directory so WhatsApp Web login persists
/// across rebuilds, reinstalls, and portable `.exe` runs.
fn resolve_session_dir(app: &tauri::AppHandle) -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("WHATSAPP_SESSION_DIR") {
        let trimmed = env_dir.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let portable_dir = exe_dir.join("session");
            if portable_dir.is_dir() {
                return Some(portable_dir);
            }
        }
    }

    if let Ok(config_dir) = app.path().app_config_dir() {
        let cfg_file = config_dir.join("session_path.txt");
        if let Ok(contents) = fs::read_to_string(cfg_file) {
            let trimmed = contents.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed));
            }
        }
    }

    if let Ok(data_dir) = app.path().data_dir() {
        return Some(data_dir.join("WhatsAppRebranded").join("session"));
    }

    None
}

fn build_init_script(css: &str, js: &str) -> String {
    let css_json = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"
(function() {{
  const CUSTOM_CSS = {css_json};

  function injectCss() {{
    const target = document.head || document.documentElement;
    if (!target) return;
    let style = document.getElementById("wa-rebranded-custom-css");
    if (!style) {{
      style = document.createElement("style");
      style.id = "wa-rebranded-custom-css";
      target.appendChild(style);
    }}
    if (style.textContent !== CUSTOM_CSS) {{
      style.textContent = CUSTOM_CSS;
    }}
  }}

  function runCustomJs() {{
    try {{
      {js}
    }} catch (err) {{
      console.error("[WhatsApp Rebranded] Custom JS error:", err);
    }}
  }}

  if (document.readyState === "loading") {{
    document.addEventListener("DOMContentLoaded", () => {{
      injectCss();
      runCustomJs();
    }}, {{ once: true }});
  }} else {{
    injectCss();
    runCustomJs();
  }}
}})();
"#
    )
}

#[tauri::command]
async fn openrouter_chat(
    api_key: String,
    model: String,
    system_prompt: String,
    user_text: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let payload = serde_json::json!({
            "model": model,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_text }
            ]
        });

        let resp = ureq::post("https://openrouter.ai/api/v1/chat/completions")
            .set("Authorization", &format!("Bearer {}", api_key.trim()))
            .set("Content-Type", "application/json")
            .set("HTTP-Referer", "https://web.whatsapp.com")
            .set("X-Title", "WhatsApp Rebranded")
            .send_json(payload);

        match resp {
            Ok(r) => {
                let val: serde_json::Value =
                    r.into_json().map_err(|e| format!("Invalid JSON: {e}"))?;
                val["choices"][0]["message"]["content"]
                    .as_str()
                    .map(|s| s.trim().to_string())
                    .ok_or_else(|| "Empty AI response".to_string())
            }
            Err(ureq::Error::Status(code, r)) => {
                let body = r.into_string().unwrap_or_default();
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                    if let Some(msg) = v["error"]["message"].as_str() {
                        return Err(msg.to_string());
                    }
                }
                Err(format!("OpenRouter error ({code})"))
            }
            Err(e) => Err(format!("Network error: {e}")),
        }
    })
    .await
    .map_err(|e| format!("Task error: {e}"))?
}

const MAX_AUTO_MEDIA_BYTES: usize = 5 * 1024 * 1024;

fn sanitize_filename(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

#[tauri::command]
async fn save_auto_media(
    app: tauri::AppHandle,
    kind: String,
    filename: String,
    data_base64: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = BASE64
            .decode(data_base64.trim())
            .map_err(|e| format!("Invalid base64: {e}"))?;
        if bytes.is_empty() {
            return Err("Empty file".to_string());
        }
        if bytes.len() > MAX_AUTO_MEDIA_BYTES {
            return Err("File exceeds 5MB auto-download limit".to_string());
        }

        let is_image = kind.eq_ignore_ascii_case("image");
        let base_dir = if is_image {
            app.path()
                .picture_dir()
                .or_else(|_| app.path().data_dir())
                .map_err(|e| format!("Cannot resolve Pictures dir: {e}"))?
                .join("WhatsApp Pictures")
        } else {
            app.path()
                .document_dir()
                .or_else(|_| app.path().data_dir())
                .map_err(|e| format!("Cannot resolve Documents dir: {e}"))?
                .join("WhatsApp Documents")
        };

        fs::create_dir_all(&base_dir).map_err(|e| format!("Failed to create folder: {e}"))?;

        let fallback = if is_image { "whatsapp_image.jpg" } else { "whatsapp_file.bin" };
        let safe_name = sanitize_filename(&filename, fallback);
        let mut target = base_dir.join(&safe_name);

        if target.exists() {
            if let Ok(meta) = fs::metadata(&target) {
                if meta.len() as usize == bytes.len() {
                    return Ok(target.to_string_lossy().to_string());
                }
            }
            let stem = target
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("file")
                .to_string();
            let ext = target
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| format!(".{e}"))
                .unwrap_or_default();
            for idx in 1..1000 {
                let candidate = base_dir.join(format!("{stem}_{idx}{ext}"));
                if !candidate.exists() {
                    target = candidate;
                    break;
                }
            }
        }

        fs::write(&target, &bytes).map_err(|e| format!("Failed to write file: {e}"))?;
        Ok(target.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Task error: {e}"))?
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![openrouter_chat, save_auto_media])
        .setup(|app| {
            let handle = app.handle();
            let _ = handle.autolaunch().enable();

            let start_minimized = std::env::args().any(|a| a == "--minimized");
            let css = load_custom_asset(handle, "custom.css", DEFAULT_CUSTOM_CSS);
            let js = load_custom_asset(handle, "custom.js", DEFAULT_CUSTOM_JS);
            let init_script = build_init_script(&css, &js);

            let url: url::Url = WHATSAPP_WEB_URL
                .parse()
                .expect("valid WhatsApp Web URL");

            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("WhatsApp")
                .inner_size(1200.0, 800.0)
                .min_inner_size(480.0, 400.0)
                .visible(!start_minimized)
                .theme(Some(tauri::Theme::Dark))
                .background_color(tauri::window::Color(11, 20, 26, 255))
                .user_agent(USER_AGENT)
                .initialization_script(&init_script);

            if let Some(session_dir) = resolve_session_dir(handle) {
                if fs::create_dir_all(&session_dir).is_ok() {
                    builder = builder.data_directory(session_dir);
                }
            }

            builder.build()?;

            let open_item = MenuItem::with_id(app, "open", "Open WhatsApp", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&open_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("WhatsApp")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            tray_builder.build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running WhatsApp Rebranded");
}
