//! Painel desktop do BotRoom: uma janela que abre a interface servida pelo
//! hub local, já com a sessão do dono, e um ícone de bandeja com o estado do
//! servidor. Não tem lógica de sala: tudo acontece no hub.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod lang;
mod panel;
mod texts;
mod update;

use panel::{classify_navigation, resolve_entry, Action, Entry, Http, LocalHttp, Nav};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const WINDOW: &str = "main";
const TRAY: &str = "botroom";
/// Endereço da tela de servidor parado, que vem embutida no painel. Logo após
/// criar a janela ela ainda responde `about:blank`, por isso o endereço é fixo.
#[cfg(windows)]
const OFFLINE_PAGE: &str = "http://tauri.localhost/index.html";
#[cfg(not(windows))]
const OFFLINE_PAGE: &str = "tauri://localhost/index.html";

/// Os itens do menu da bandeja que não são da atualização, guardados para trocar de idioma.
struct TrayItems {
    open: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    /// Só no Linux: o aviso de que as atualizações vêm pelo gerenciador de pacotes.
    managed: Option<MenuItem<Wry>>,
}

/// Reescreve o menu da bandeja no idioma dado.
fn relabel_tray(app: &AppHandle, lang: lang::Lang) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.open.set_text(texts::tray_open(lang));
        let _ = items.quit.set_text(texts::tray_quit(lang));
        if let Some(managed) = &items.managed {
            let _ = managed.set_text(texts::managed_updates_label(lang));
        }
    }
    if let Some(updates) = app.try_state::<update::Updates>() {
        updates.relabel(lang);
    }
}

/// A tela de servidor parado, com o idioma no endereço para ela saber em que língua falar.
fn offline_url(page: &Url, lang: lang::Lang) -> Url {
    let mut url = page.clone();
    url.set_query(Some(&format!("lang={}", lang.code())));
    url
}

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

/// Atende um pedido da aba Geral. Roda fora da chamada de navegação, que não
/// pode esperar, e depois conta à página como ficou o início com o sistema.
fn run_action(app: &AppHandle, action: Action) {
    let app = app.clone();
    std::thread::spawn(move || {
        let auto = app.autolaunch();
        match action {
            Action::OpenDataDir => {
                let _ = tauri_plugin_opener::open_path(panel::data_dir(), None::<&str>);
                return;
            }
            Action::Autostart(on) => {
                let _ = if on { auto.enable() } else { auto.disable() };
            }
            Action::State => {}
        }
        // relê em vez de confiar no pedido: se o sistema recusou, o interruptor mostra o que valeu
        let on = auto.is_enabled().unwrap_or(false);
        if let Some(w) = app.get_webview_window(WINDOW) {
            let _ = w.eval(panel::state_script(on));
        }
    });
}

/// Mantém a janela no lugar certo: dentro do hub quando ele responde, na tela
/// de servidor parado quando não. `wake` antecipa a próxima conferência.
fn watch_hub(app: AppHandle, offline_page: Url, wake: mpsc::Receiver<()>) {
    let data_dir = panel::data_dir();
    let http = LocalHttp;
    let mut showing_offline = true;
    let mut misses = 0u32;
    let mut shown = lang::read(&data_dir);
    loop {
        // o dono pode trocar o idioma no painel: o menu acompanha em poucos segundos
        let lang = lang::read(&data_dir);
        if lang != shown {
            shown = lang;
            relabel_tray(&app, lang);
        }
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
                    showing_offline = w.navigate(offline_url(&offline_page, lang)).is_ok();
                }
            }
            up
        };
        if let Some(tray) = app.tray_by_id(TRAY) {
            let _ = tray.set_tooltip(Some(texts::tray_tip(lang, up)));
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
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![panel::AUTOSTART_ARG])))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let port = panel::hub_port(&panel::data_dir());
            let lang = lang::current();
            let (wake_tx, wake_rx) = mpsc::channel::<()>();

            let nav_wake = wake_tx.clone();
            let nav_app = app.handle().clone();
            // aberto pelo sistema no login, o painel fica na bandeja até o dono chamar
            let in_tray = panel::started_by_system(std::env::args());
            WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html".into()))
                .title("BotRoom")
                .inner_size(1360.0, 860.0)
                .min_inner_size(380.0, 560.0)
                .visible(!in_tray)
                .initialization_script(format!(
                    "window.__BOTROOM_DESKTOP = true; window.__BOTROOM_PORT = {port}; window.__BOTROOM_LANG = \"{}\";",
                    lang.code()
                ))
                .on_navigation(move |url| match classify_navigation(url.as_str(), port) {
                    Nav::Allow => true,
                    Nav::Retry => {
                        let _ = nav_wake.send(());
                        false
                    }
                    Nav::Action(action) => {
                        run_action(&nav_app, action);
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

            let open = MenuItem::with_id(app, "open", texts::tray_open(lang), true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", texts::tray_quit(lang), true, None::<&str>)?;
            let self_updating = !update::by_package_manager(std::env::consts::OS);
            let (menu, managed) = if self_updating {
                let update_item = MenuItem::with_id(app, update::MENU_ID, texts::menu_label(lang, None), true, None::<&str>)?;
                let settings = update::settings_file(&app.path().app_config_dir()?);
                let auto_on = update::load_auto(&settings) == Some(true);
                let auto_item =
                    CheckMenuItem::with_id(app, update::AUTO_MENU_ID, texts::auto_menu_label(lang), true, auto_on, None::<&str>)?;
                let menu = Menu::with_items(app, &[&open, &update_item, &auto_item, &quit])?;
                app.manage(update::Updates::new(update_item, auto_item, settings));
                (menu, None)
            } else {
                // item apagado: só informa, não há o que clicar
                let notice = MenuItem::with_id(app, "managed-updates", texts::managed_updates_label(lang), false, None::<&str>)?;
                (Menu::with_items(app, &[&open, &notice, &quit])?, Some(notice))
            };
            app.manage(TrayItems { open: open.clone(), quit: quit.clone(), managed });
            let mut tray = TrayIconBuilder::with_id(TRAY)
                .tooltip(texts::tray_tip(lang, false))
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
            if self_updating {
                update::start(app.handle().clone());
            }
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
