//! Painel desktop do BotRoom: uma janela que abre a interface servida pelo
//! hub local, já com a sessão do dono, e um ícone de bandeja com o estado do
//! servidor. Não tem lógica de sala: tudo acontece no hub.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod panel;
mod update;

use panel::{classify_navigation, resolve_entry, Entry, Http, LocalHttp, Nav};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const WINDOW: &str = "main";
const TRAY: &str = "botroom";
/// Endereço da tela de servidor parado, que vem embutida no painel. Logo após
/// criar a janela ela ainda responde `about:blank`, por isso o endereço é fixo.
#[cfg(windows)]
const OFFLINE_PAGE: &str = "http://tauri.localhost/index.html";
#[cfg(not(windows))]
const OFFLINE_PAGE: &str = "tauri://localhost/index.html";
const TIP_UP: &str = "BotRoom: servidor rodando";
const TIP_DOWN: &str = "BotRoom: servidor parado";

fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(WINDOW) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn open_outside(url: &Url) {
    let _ = tauri_plugin_opener::open_url(url.as_str(), None::<&str>);
}

/// Mantém a janela no lugar certo: dentro do hub quando ele responde, na tela
/// de servidor parado quando não. `wake` antecipa a próxima conferência.
fn watch_hub(app: AppHandle, offline_page: Url, wake: mpsc::Receiver<()>) {
    let data_dir = panel::data_dir();
    let http = LocalHttp;
    let mut showing_offline = true;
    let mut misses = 0u32;
    loop {
        let up = if showing_offline {
            match resolve_entry(&data_dir, &http) {
                Entry::Enter(url) | Entry::Plain(url) => {
                    if let (Some(w), Ok(url)) = (app.get_webview_window(WINDOW), Url::parse(&url)) {
                        showing_offline = w.navigate(url).is_err();
                    }
                    misses = 0;
                    true
                }
                Entry::Offline(_) => false,
            }
        } else {
            let up = http.get_ok(&format!("{}/healthz", panel::base_url(panel::hub_port(&data_dir))));
            misses = if up { 0 } else { misses + 1 };
            // duas falhas seguidas: o hub caiu mesmo; troca a página quebrada pela tela de servidor parado
            if misses >= 2 {
                if let Some(w) = app.get_webview_window(WINDOW) {
                    showing_offline = w.navigate(offline_page.clone()).is_ok();
                }
            }
            up
        };
        if let Some(tray) = app.tray_by_id(TRAY) {
            let _ = tray.set_tooltip(Some(if up { TIP_UP } else { TIP_DOWN }));
        }
        let wait = Duration::from_secs(if showing_offline || !up { 3 } else { 10 });
        match wake.recv_timeout(wait) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn main() {
    tauri::Builder::default()
        // abrir de novo só traz a janela que já existe para a frente
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let port = panel::hub_port(&panel::data_dir());
            let (wake_tx, wake_rx) = mpsc::channel::<()>();

            let nav_wake = wake_tx.clone();
            WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html".into()))
                .title("BotRoom")
                .inner_size(1360.0, 860.0)
                .min_inner_size(380.0, 560.0)
                .initialization_script(format!("window.__BOTROOM_PORT = {port};"))
                .on_navigation(move |url| match classify_navigation(url.as_str(), port) {
                    Nav::Allow => true,
                    Nav::Retry => {
                        let _ = nav_wake.send(());
                        false
                    }
                    Nav::External => {
                        open_outside(url);
                        false
                    }
                    Nav::Deny => false,
                })
                // links que pedem janela nova (como o de baixar o Tailscale) vão para o navegador
                .on_new_window(move |url, _features| {
                    if classify_navigation(url.as_str(), port) == Nav::External {
                        open_outside(&url);
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            let offline_page = Url::parse(OFFLINE_PAGE)?;

            let open = MenuItem::with_id(app, "open", "Abrir BotRoom", true, None::<&str>)?;
            let update_item = MenuItem::with_id(app, update::MENU_ID, update::menu_label(None), true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?;
            let settings = update::settings_file(&app.path().app_config_dir()?);
            let auto_on = update::load_auto(&settings) == Some(true);
            let auto_item =
                CheckMenuItem::with_id(app, update::AUTO_MENU_ID, update::AUTO_MENU_LABEL, true, auto_on, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &update_item, &auto_item, &quit])?;
            app.manage(update::Updates::new(update_item, auto_item, settings));
            let mut tray = TrayIconBuilder::with_id(TRAY)
                .tooltip(TIP_DOWN)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_window(app),
                    update::MENU_ID => update::check_now(app),
                    update::AUTO_MENU_ID => update::toggle_auto(app),
                    // sair fecha só o painel; o serviço continua rodando
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_window(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            let handle = app.handle().clone();
            std::thread::spawn(move || watch_hub(handle, offline_page, wake_rx));
            update::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // fechar esconde na bandeja; quem encerra é o "Sair" do menu
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("não consegui iniciar o painel do BotRoom");
}
