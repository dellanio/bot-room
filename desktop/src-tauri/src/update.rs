//! Atualização do painel: procura versão nova no endereço configurado em
//! `tauri.conf.json`, pergunta ao dono e instala. Quem baixa, confere a
//! assinatura e roda o instalador é o plugin do Tauri; aqui ficam só a hora
//! de procurar e as conversas com o dono.
//!
//! O painel não fala com a internet sem o dono pedir: a procura automática só
//! começa depois de um "sim" dele, guardado em `settings.json`, e pode ser
//! desligada no menu do ícone ao lado do relógio.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, MenuItem};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Identificador do item "Procurar atualização" no menu da bandeja.
pub const MENU_ID: &str = "update";
/// Identificador da opção "Procurar atualizações sozinho" no mesmo menu.
pub const AUTO_MENU_ID: &str = "update-auto";
pub const AUTO_MENU_LABEL: &str = "Procurar atualizações sozinho";
const TITLE: &str = "BotRoom";
const FIRST_CHECK: Duration = Duration::from_secs(15);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

pub struct Updates {
    item: MenuItem<Wry>,
    auto_item: CheckMenuItem<Wry>,
    settings: PathBuf,
    busy: AtomicBool,
    /// Versão já oferecida nesta execução: a pergunta automática não se repete.
    offered: Mutex<Option<String>>,
}

impl Updates {
    pub fn new(item: MenuItem<Wry>, auto_item: CheckMenuItem<Wry>, settings: PathBuf) -> Updates {
        Updates { item, auto_item, settings, busy: AtomicBool::new(false), offered: Mutex::new(None) }
    }
}

/// Onde fica a escolha do dono, dentro da pasta de configuração do painel.
pub fn settings_file(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

/// A escolha do dono sobre a procura automática. `None`: ainda não respondeu.
pub fn load_auto(file: &Path) -> Option<bool> {
    let text = std::fs::read_to_string(file).ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()?.get("auto_update")?.as_bool()
}

pub fn save_auto(file: &Path, auto: bool) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, serde_json::json!({ "auto_update": auto }).to_string())
}

pub fn consent_text() -> String {
    "O BotRoom pode procurar atualizações sozinho?\n\n\
     Se sim, ao abrir e a cada seis horas ele consulta a página de versões do projeto no GitHub (github.com) para saber se há versão nova. \
     Nada seu é enviado: nem mensagens, nem salas, nem dados dos bots. Como em qualquer acesso à internet, \
     o servidor vê o seu endereço IP.\n\n\
     Você muda essa escolha quando quiser, em \"Procurar atualizações sozinho\", no menu do ícone ao lado do relógio."
        .into()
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

/// Com o "sim" do dono, procura logo depois de abrir e, depois, a cada seis horas.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            if allowed(&app) {
                run(&app, false);
            }
            std::thread::sleep(EVERY);
        }
    });
}

/// A escolha guardada; sem escolha ainda, pergunta uma vez e guarda a resposta.
fn allowed(app: &AppHandle) -> bool {
    #[cfg(debug_assertions)]
    if std::env::var_os("BOTROOM_UPDATE_DRYRUN").is_some() {
        return true;
    }
    let Some(state) = app.try_state::<Updates>() else { return false };
    if let Some(auto) = load_auto(&state.settings) {
        return auto;
    }
    let yes = app
        .dialog()
        .message(consent_text())
        .title(TITLE)
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom("Sim, procurar".into(), "Não".into()))
        .blocking_show();
    let _ = save_auto(&state.settings, yes);
    let _ = state.auto_item.set_checked(yes);
    yes
}

/// Clique na opção do menu: guarda o novo estado da marca.
pub fn toggle_auto(app: &AppHandle) {
    let Some(state) = app.try_state::<Updates>() else { return };
    if let Ok(on) = state.auto_item.is_checked() {
        let _ = save_auto(&state.settings, on);
    }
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
    fn automatic_search_has_no_answer_until_the_owner_gives_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = settings_file(dir.path());
        assert_eq!(load_auto(&file), None);
        for junk in ["{ lixo", "{}", r#"{"auto_update":"sim"}"#] {
            std::fs::write(&file, junk).unwrap();
            assert_eq!(load_auto(&file), None, "{junk}");
        }
    }

    #[test]
    fn the_owner_choice_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        // a pasta de configuração ainda não existe na primeira execução
        let file = settings_file(&dir.path().join("com.botroom.desktop"));
        save_auto(&file, false).unwrap();
        assert_eq!(load_auto(&file), Some(false));
        save_auto(&file, true).unwrap();
        assert_eq!(load_auto(&file), Some(true));
    }

    #[test]
    fn consent_says_what_is_contacted_and_how_to_turn_it_off() {
        let text = consent_text();
        assert!(text.contains("github.com") && text.contains("endereço IP"), "{text}");
        assert!(text.contains("Nada seu é enviado") && text.contains(AUTO_MENU_LABEL), "{text}");
    }

    #[test]
    fn up_to_date_message_names_the_current_version() {
        assert_eq!(up_to_date_text("0.2.0"), "Você já está na versão mais recente do BotRoom (0.2.0).");
    }
}
