// No console window in Windows release builds. The web pages are built into hub-portal.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // The studio web server. Bound before the window opens, so its first request waits
            // in the queue instead of failing.
            let portal = hub_portal::PortalConfig::from_env();
            let port = portal.port;
            match std::net::TcpListener::bind(("127.0.0.1", port)) {
                Ok(listener) => {
                    let (router, handle) = hub_portal::build(portal);
                    app.manage(handle);
                    tauri::async_runtime::spawn(async move {
                        if let Err(e) = hub_portal::serve_router(listener, router).await {
                            eprintln!("studio portal stopped: {e}");
                        }
                    });
                }
                // Most likely another copy is already serving it.
                Err(e) => eprintln!("studio portal not started on port {port}: {e}"),
            }

            // The window is built here (not from config) so debug builds can open a
            // WebView2 DevTools port for live tests: set LAH_CDP_PORT=9222.
            for mut cfg in app.config().app.windows.clone() {
                cfg.url = tauri::WebviewUrl::External(format!("http://127.0.0.1:{port}/").parse()?);
                #[allow(unused_mut)]
                let mut builder = tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg)?
                    // The music tab takes dropped files through HTML5 drag and drop.
                    .disable_drag_drop_handler()
                    // "Open full size" links; new windows are otherwise blocked.
                    .on_new_window(move |url, _| {
                        if url.host_str() == Some("127.0.0.1") && url.port() == Some(port) {
                            tauri::webview::NewWindowResponse::Allow
                        } else {
                            tauri::webview::NewWindowResponse::Deny
                        }
                    });
                #[cfg(all(debug_assertions, windows))]
                if let Ok(cdp) = std::env::var("LAH_CDP_PORT") {
                    if cdp.chars().all(|c| c.is_ascii_digit()) {
                        builder = builder.additional_browser_args(&format!(
                            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={cdp}"
                        ));
                    }
                }
                builder.build()?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running Local AI Studio")
        .run(|app, event| {
            // The process exits without dropping anything, so stop llama-server here.
            if let tauri::RunEvent::Exit = event {
                if let Some(portal) = app.try_state::<hub_portal::PortalHandle>() {
                    portal.shutdown();
                }
            }
        });
}
