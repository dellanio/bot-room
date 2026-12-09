//! Atualização do painel: procura versão nova no endereço configurado em
//! `tauri.conf.json`, pergunta ao dono e instala. Quem baixa, confere a
//! assinatura e roda o instalador é o plugin do Tauri; aqui ficam só a hora
//! de procurar e as conversas com o dono.
//!
//! O painel não fala com a internet sem o dono pedir: a procura automática só
//! começa depois de um "sim" dele, guardado em `settings.json`, e pode ser
//! desligada no menu do ícone ao lado do relógio.
use crate::lang::{self, Lang};
use crate::texts;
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
    /// Versão nova já encontrada: o item do menu é o atalho para instalar.
    available: Mutex<Option<String>>,
}

impl Updates {
    pub fn new(item: MenuItem<Wry>, auto_item: CheckMenuItem<Wry>, settings: PathBuf) -> Updates {
        Updates { item, auto_item, settings, busy: AtomicBool::new(false), offered: Mutex::new(None), available: Mutex::new(None) }
    }

    /// Reescreve os itens do menu no idioma dado, mantendo a versão nova já anunciada.
    pub fn relabel(&self, lang: Lang) {
        let version = self.available.lock().map(|v| v.clone()).unwrap_or(None);
        let _ = self.item.set_text(texts::menu_label(lang, version.as_deref()));
        let _ = self.auto_item.set_text(texts::auto_menu_label(lang));
    }

    fn set_available(&self, version: Option<&str>) {
        if let Ok(mut slot) = self.available.lock() {
            *slot = version.map(str::to_string);
        }
        let _ = self.item.set_text(texts::menu_label(lang::current(), version));
    }
}

/// No Linux o BotRoom chega por pacote (.deb ou .rpm) e quem o atualiza é o
/// gerenciador de pacotes do sistema: o painel não procura nem instala nada.
pub fn by_package_manager(os: &str) -> bool {
    os == "linux"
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
    let lang = lang::current();
    let yes = app
        .dialog()
        .message(texts::consent_text(lang))
        .title(TITLE)
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(texts::consent_yes(lang).into(), texts::consent_no(lang).into()))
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
    let lang = lang::current();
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
            state.set_available(None);
            if asked {
                tell(app, MessageDialogKind::Info, texts::up_to_date_text(lang, &current));
            }
            return;
        }
        // sem internet ou com o endereço fora do ar: só incomoda quem pediu
        Err(_) => {
            if asked {
                tell(app, MessageDialogKind::Warning, texts::check_failed(lang).into());
            }
            return;
        }
    };
    state.set_available(Some(&update.version));
    let first_time = state.offered.lock().map(|mut o| o.replace(update.version.clone()).as_deref() != Some(&update.version));
    if !asked && !first_time.unwrap_or(true) {
        return;
    }
    let yes = app
        .dialog()
        .message(texts::offer_text(lang, &current, &update.version, update.body.as_deref()))
        .title(TITLE)
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(texts::offer_yes(lang).into(), texts::offer_later(lang).into()))
        .blocking_show();
    if yes {
        install(app, update);
    }
}

fn install(app: &AppHandle, update: Update) {
    // no Windows, o plugin encerra o painel ao abrir o instalador; ele reabre no fim
    if tauri::async_runtime::block_on(update.download_and_install(|_, _| {}, || {})).is_err() {
        tell(app, MessageDialogKind::Error, texts::install_failed(lang::current()));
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
    fn linux_leaves_updates_to_the_package_manager() {
        assert!(by_package_manager("linux"));
        assert!(!by_package_manager("windows"));
        assert!(!by_package_manager("macos"));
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
}
