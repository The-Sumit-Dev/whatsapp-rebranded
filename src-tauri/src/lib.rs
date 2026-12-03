use std::fs;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle();
            let css = load_custom_asset(handle, "custom.css", DEFAULT_CUSTOM_CSS);
            let js = load_custom_asset(handle, "custom.js", DEFAULT_CUSTOM_JS);
            let init_script = build_init_script(&css, &js);

            let url: url::Url = WHATSAPP_WEB_URL
                .parse()
                .expect("valid WhatsApp Web URL");

            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("WhatsApp Rebranded")
                .inner_size(1200.0, 800.0)
                .min_inner_size(480.0, 400.0)
                .theme(Some(tauri::Theme::Dark))
                .background_color(tauri::window::Color(11, 20, 26, 255))
                .user_agent(USER_AGENT)
                .initialization_script(&init_script)
                .build()?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running WhatsApp Rebranded");
}
