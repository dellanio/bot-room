//! Atualização do painel: procura versão nova no endereço configurado em
//! `tauri.conf.json`, pergunta ao dono e instala. Quem baixa, confere a
//! assinatura e roda o instalador é o plugin do Tauri; aqui ficam só a hora
//! de procurar e as conversas com o dono.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Identificador do item "Procurar atualização" no menu da bandeja.
pub const MENU_ID: &str = "update";
const TITLE: &str = "BotRoom";
const FIRST_CHECK: Duration = Duration::from_secs(15);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

pub struct Updates {
    item: MenuItem<Wry>,
    busy: AtomicBool,
    /// Versão já oferecida nesta execução: a pergunta automática não se repete.
    offered: Mutex<Option<String>>,
}

impl Updates {
    pub fn new(item: MenuItem<Wry>) -> Updates {
        Updates { item, busy: AtomicBool::new(false), offered: Mutex::new(None) }
    }
}

/// Texto do item da bandeja: com versão nova conhecida, ele vira o atalho para instalar.
pub fn menu_label(new_version: Option<&str>) -> String {
    match new_version {
        Some(v) => format!("Atualizar para a versão {v}"),
        None => "Procurar atualização".into(),
    }
}

pub fn offer_text(current: &str, new_version: &str, notes: Option<&str>) -> String {
    let mut text = format!("Há uma versão nova do BotRoom: {new_version} (a sua é a {current}).");
    if let Some(notes) = notes.map(str::trim).filter(|n| !n.is_empty()) {
        text.push_str(&format!("\n\nO que mudou:\n{notes}"));
    }
    text.push_str(
        "\n\nAtualizar agora? O servidor para por alguns segundos e o BotRoom reabre sozinho. \
         O Windows vai pedir permissão de administrador.",
    );
    text
}

pub fn up_to_date_text(current: &str) -> String {
    format!("Você já está na versão mais recente do BotRoom ({current}).")
}

/// Procura logo depois de abrir e, depois, a cada seis horas.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            run(&app, false);
            std::thread::sleep(EVERY);
        }
    });
}

/// Pedido do dono, pelo menu da bandeja: sempre termina com uma resposta na tela.
pub fn check_now(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || run(&app, true));
}

fn tell(app: &AppHandle, kind: MessageDialogKind, text: String) {
    app.dialog().message(text).title(TITLE).kind(kind).blocking_show();
}

fn run(app: &AppHandle, asked: bool) {
    let Some(state) = app.try_state::<Updates>() else { return };
    if state.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    check(app, &state, asked);
    state.busy.store(false, Ordering::SeqCst);
}

fn check(app: &AppHandle, state: &Updates, asked: bool) {
    let current = app.package_info().version.to_string();
    let found = match app.updater() {
        Ok(updater) => tauri::async_runtime::block_on(updater.check()),
        Err(e) => Err(e),
    };
    #[cfg(debug_assertions)]
    if std::env::var_os("BOTROOM_UPDATE_DRYRUN").is_some() {
        return dry_run(&current, found);
    }
    let update = match found {
        Ok(Some(update)) => update,
        Ok(None) => {
            let _ = state.item.set_text(menu_label(None));
            if asked {
                tell(app, MessageDialogKind::Info, up_to_date_text(&current));
            }
            return;
        }
        // sem internet ou com o endereço fora do ar: só incomoda quem pediu
        Err(_) => {
            if asked {
                tell(
                    app,
                    MessageDialogKind::Warning,
                    "Não consegui procurar atualizações. Confira a internet e tente de novo.".into(),
                );
            }
            return;
        }
    };
    let _ = state.item.set_text(menu_label(Some(&update.version)));
    let first_time = state.offered.lock().map(|mut o| o.replace(update.version.clone()).as_deref() != Some(&update.version));
    if !asked && !first_time.unwrap_or(true) {
        return;
    }
    let yes = app
        .dialog()
        .message(offer_text(&current, &update.version, update.body.as_deref()))
        .title(TITLE)
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom("Atualizar agora".into(), "Depois".into()))
        .blocking_show();
    if yes {
        install(app, update);
    }
}

fn install(app: &AppHandle, update: Update) {
    // no Windows, o plugin encerra o painel ao abrir o instalador; ele reabre no fim
    if tauri::async_runtime::block_on(update.download_and_install(|_, _| {}, || {})).is_err() {
        tell(
            app,
            MessageDialogKind::Error,
            "A atualização não foi instalada. O BotRoom continua na versão atual; \
             tente de novo pelo menu \"Atualizar\" do ícone ao lado do relógio."
                .into(),
        );
    }
}

/// Só em desenvolvimento: confere a procura, o download e a assinatura sem
/// perguntar nada nem instalar.
#[cfg(debug_assertions)]
fn dry_run(current: &str, found: tauri_plugin_updater::Result<Option<Update>>) {
    match found {
        Err(e) => eprintln!("[atualização] versão {current}: falha ao procurar: {e}"),
        Ok(None) => eprintln!("[atualização] versão {current}: nada novo"),
        Ok(Some(update)) => {
            eprintln!("[atualização] versão {current}: disponível {}", update.version);
            match tauri::async_runtime::block_on(update.download(|_, _| {}, || {})) {
                Ok(bytes) => eprintln!("[atualização] assinatura conferida, {} bytes", bytes.len()),
                Err(e) => eprintln!("[atualização] download recusado: {e}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_item_names_the_new_version_when_there_is_one() {
        assert_eq!(menu_label(None), "Procurar atualização");
        assert_eq!(menu_label(Some("0.3.0")), "Atualizar para a versão 0.3.0");
    }

    #[test]
    fn offer_shows_both_versions_and_warns_about_the_pause() {
        let text = offer_text("0.2.0", "0.3.0", None);
        assert!(text.contains("0.3.0") && text.contains("a sua é a 0.2.0"), "{text}");
        assert!(text.contains("permissão de administrador") && text.contains("reabre sozinho"), "{text}");
        assert!(!text.contains("O que mudou"), "{text}");
    }

    #[test]
    fn offer_includes_release_notes_only_when_they_have_text() {
        assert!(offer_text("0.2.0", "0.3.0", Some(" Busca no painel\n")).contains("O que mudou:\nBusca no painel\n\n"));
        assert!(!offer_text("0.2.0", "0.3.0", Some("  \n")).contains("O que mudou"));
    }

    #[test]
    fn up_to_date_message_names_the_current_version() {
        assert_eq!(up_to_date_text("0.2.0"), "Você já está na versão mais recente do BotRoom (0.2.0).");
    }
}
