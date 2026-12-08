//! Registro do serviço no Windows, firewall, permissões e ponto de entrada.
use super::{firewall_delete_args, http_ok, InstallPlan, ServiceCommand, SERVICE_DESCRIPTION, SERVICE_NAME};
use crate::config::{default_data_dir, Config, DEFAULT_PORT};
use crate::hubfile::HubFile;
use anyhow::{anyhow, bail, Context};
use std::ffi::OsString;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows_service::service::{
    ServiceAccess, ServiceControl, ServiceControlAccept, ServiceErrorControl, ServiceExitCode, ServiceInfo,
    ServiceStartType, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};

const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_FAILED_SERVICE_CONTROLLER_CONNECT: i32 = 1063;

fn os_code(e: &windows_service::Error) -> Option<i32> {
    match e {
        windows_service::Error::Winapi(io) => io.raw_os_error(),
        _ => None,
    }
}

fn explain(e: windows_service::Error) -> anyhow::Error {
    match os_code(&e) {
        Some(ERROR_ACCESS_DENIED) => anyhow!("acesso negado: execute como administrador"),
        Some(ERROR_SERVICE_DOES_NOT_EXIST) => anyhow!("o serviço BotRoom não está instalado"),
        _ => anyhow!("{e:?}"),
    }
}

fn manager(access: ServiceManagerAccess) -> anyhow::Result<ServiceManager> {
    ServiceManager::local_computer(None::<&str>, access).map_err(explain)
}

pub fn dispatch(cmd: ServiceCommand) -> anyhow::Result<i32> {
    match cmd {
        ServiceCommand::Install { data_dir, port, grant_user, installer_lang } => {
            let data_dir = data_dir.unwrap_or_else(default_data_dir);
            if let Some(lcid) = installer_lang {
                // antes de o serviço subir: é ele que cria o banco, e a escolha precisa estar lá
                crate::lang::settle(&data_dir, crate::lang::Lang::from_lcid(lcid));
            }
            let port = port.or_else(|| HubFile::load(&data_dir).map(|h| h.port)).unwrap_or(DEFAULT_PORT);
            let plan = InstallPlan {
                exe: std::env::current_exe()?,
                data_dir,
                port,
                grant_user: grant_user.or_else(current_user),
            };
            install(&plan)?;
            println!("Serviço BotRoom instalado e rodando na porta {port}.");
            Ok(0)
        }
        ServiceCommand::Uninstall { data_dir, purge_data } => {
            uninstall(&data_dir.unwrap_or_else(default_data_dir), purge_data)?;
            println!("Serviço BotRoom removido.");
            Ok(0)
        }
        ServiceCommand::Start => {
            let m = manager(ServiceManagerAccess::CONNECT)?;
            let s = m.open_service(SERVICE_NAME, ServiceAccess::START | ServiceAccess::QUERY_STATUS).map_err(explain)?;
            if s.query_status().map_err(explain)?.current_state != ServiceState::Running {
                s.start::<OsString>(&[]).map_err(explain)?;
            }
            Ok(0)
        }
        ServiceCommand::Stop => {
            let m = manager(ServiceManagerAccess::CONNECT)?;
            match m.open_service(SERVICE_NAME, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS) {
                Ok(s) => stop_and_wait(&s)?,
                // parar o que não existe não é erro: a reinstalação chama isto às cegas
                Err(e) if os_code(&e) == Some(ERROR_SERVICE_DOES_NOT_EXIST) => {}
                Err(e) => return Err(explain(e)),
            }
            Ok(0)
        }
        ServiceCommand::Status => {
            println!("{}", status()?);
            Ok(0)
        }
        ServiceCommand::Run { data_dir, port } => {
            let data_dir = data_dir.unwrap_or_else(default_data_dir);
            let port = port.or_else(|| HubFile::load(&data_dir).map(|h| h.port)).unwrap_or(DEFAULT_PORT);
            let _ = RUN_ARGS.set((data_dir, port));
            match service_dispatcher::start(SERVICE_NAME, ffi_service_main) {
                Ok(()) => Ok(0),
                Err(e) if os_code(&e) == Some(ERROR_FAILED_SERVICE_CONTROLLER_CONNECT) => {
                    bail!("`service run` só funciona quando chamado pelo Windows. Para rodar à mão use `botroom-hub run`.")
                }
                Err(e) => Err(explain(e)),
            }
        }
    }
}

fn current_user() -> Option<String> {
    let user = std::env::var("USERNAME").ok().filter(|u| !u.is_empty() && !u.ends_with('$'))?;
    match std::env::var("USERDOMAIN").ok().filter(|d| !d.is_empty()) {
        Some(domain) => Some(format!("{domain}\\{user}")),
        None => Some(user),
    }
}

pub fn status() -> anyhow::Result<&'static str> {
    let m = manager(ServiceManagerAccess::CONNECT)?;
    match m.open_service(SERVICE_NAME, ServiceAccess::QUERY_STATUS) {
        Ok(s) => Ok(match s.query_status().map_err(explain)?.current_state {
            ServiceState::Stopped | ServiceState::StopPending => "stopped",
            _ => "running",
        }),
        Err(e) if os_code(&e) == Some(ERROR_SERVICE_DOES_NOT_EXIST) => Ok("not-installed"),
        Err(e) => Err(explain(e)),
    }
}

fn stop_and_wait(s: &windows_service::service::Service) -> anyhow::Result<()> {
    if s.query_status().map_err(explain)?.current_state != ServiceState::Stopped {
        // já estar parando não é erro
        let _ = s.stop();
    }
    let start = Instant::now();
    while s.query_status().map_err(explain)?.current_state != ServiceState::Stopped {
        if start.elapsed() > Duration::from_secs(30) {
            bail!("o serviço BotRoom não parou em 30 segundos");
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

fn run_tool(tool: &str, args: &[String]) -> anyhow::Result<()> {
    let out = Command::new(tool).args(args).output().with_context(|| format!("não consegui executar {tool}"))?;
    if out.status.success() {
        return Ok(());
    }
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    bail!("{tool} falhou: {}", text.trim())
}

fn install(plan: &InstallPlan) -> anyhow::Result<()> {
    let m = manager(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    let info = ServiceInfo {
        name: OsString::from(SERVICE_NAME),
        display_name: OsString::from(SERVICE_NAME),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: plan.exe.clone(),
        launch_arguments: plan.service_args().into_iter().map(OsString::from).collect(),
        dependencies: vec![],
        account_name: None, // LocalSystem
        account_password: None,
    };
    let access = ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::START | ServiceAccess::CHANGE_CONFIG;
    let service = match m.open_service(SERVICE_NAME, access) {
        Ok(existing) => {
            // reinstalação: para, e aponta o serviço para o binário e a porta novos
            stop_and_wait(&existing)?;
            existing.change_config(&info).map_err(explain)?;
            existing
        }
        Err(e) if os_code(&e) == Some(ERROR_SERVICE_DOES_NOT_EXIST) => m.create_service(&info, access).map_err(explain)?,
        Err(e) => return Err(explain(e)),
    };
    service.set_description(SERVICE_DESCRIPTION).map_err(explain)?;

    std::fs::create_dir_all(plan.data_dir.join("avatars"))?;
    HubFile { port: plan.port }.save(&plan.data_dir)?;
    // Segredo novo a cada instalação: se outra conta tiver deixado um arquivo
    // pronto nesta pasta antes de o BotRoom existir, ele não vale mais.
    let secret = plan.data_dir.join("panel.secret");
    let _ = std::fs::remove_file(&secret);
    std::fs::write(&secret, botroom_core::token::new_token())?;

    // Fecha a pasta de dados. Se o Windows não reconhecer o usuário que
    // instalou, segue sem ele: o painel desktop passa a pedir a senha.
    let mut closed = false;
    for steps in plan.data_dir_acl_attempts() {
        // trocar o dono e limpar permissões antigas falham sem prejuízo numa pasta nova
        let _ = run_tool("icacls", &steps[0]);
        if run_tool("icacls", &steps[1]).is_ok() {
            let _ = run_tool("icacls", &steps[2]);
            closed = true;
            break;
        }
    }
    if !closed {
        bail!("não consegui restringir o acesso a {}", plan.data_dir.display());
    }
    let mut last = None;
    for args in plan.secret_acl_attempts(&secret) {
        match run_tool("icacls", &args) {
            Ok(()) => {
                last = None;
                break;
            }
            Err(e) => last = Some(e),
        }
    }
    if let Some(e) = last {
        return Err(e.context("não consegui proteger o segredo do painel"));
    }

    // apaga a regra antiga (se houver) para nunca acumular duas com o mesmo nome
    let _ = Command::new("netsh").args(firewall_delete_args()).output();
    run_tool("netsh", &plan.firewall_add_args())?;

    service.start::<OsString>(&[]).map_err(explain)?;
    let addr = SocketAddr::from(([127, 0, 0, 1], plan.port));
    let start = Instant::now();
    while !http_ok(addr, "/healthz", Duration::from_secs(1)) {
        if start.elapsed() > Duration::from_secs(15) {
            bail!(
                "o serviço foi registrado, mas o hub não respondeu na porta {}. Ela pode estar em uso por outro programa. Veja {}",
                plan.port,
                plan.data_dir.join("logs").display()
            );
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Ok(())
}

fn uninstall(data_dir: &Path, purge_data: bool) -> anyhow::Result<()> {
    let m = manager(ServiceManagerAccess::CONNECT)?;
    match m.open_service(SERVICE_NAME, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE) {
        Ok(s) => {
            stop_and_wait(&s)?;
            s.delete().map_err(explain)?;
        }
        Err(e) if os_code(&e) == Some(ERROR_SERVICE_DOES_NOT_EXIST) => {}
        Err(e) => return Err(explain(e)),
    }
    let _ = Command::new("netsh").args(firewall_delete_args()).output();
    let _ = Command::new("netsh").args(super::firewall_extra_delete_args()).output();
    if purge_data && data_dir.exists() {
        std::fs::remove_dir_all(data_dir).with_context(|| format!("não consegui apagar {}", data_dir.display()))?;
    }
    Ok(())
}

static RUN_ARGS: OnceLock<(PathBuf, u16)> = OnceLock::new();

define_windows_service!(ffi_service_main, service_main);

fn service_main(_args: Vec<OsString>) {
    let Some((data_dir, port)) = RUN_ARGS.get().cloned() else { return };
    // sem console: o registro vai para um arquivo no diretório de dados
    let _ = std::fs::create_dir_all(data_dir.join("logs"));
    let (writer, _guard) = tracing_appender::non_blocking(tracing_appender::rolling::never(data_dir.join("logs"), "hub.log"));
    let _ = tracing_subscriber::fmt().with_ansi(false).with_writer(writer).try_init();
    if let Err(e) = serve_as_service(data_dir, port) {
        tracing::error!(erro = %e, "o serviço BotRoom parou com erro");
    }
}

fn serve_as_service(data_dir: PathBuf, port: u16) -> anyhow::Result<()> {
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let tx = std::sync::Mutex::new(Some(tx));
    let handle = service_control_handler::register(SERVICE_NAME, move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            if let Some(tx) = tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = tx.send(());
            }
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })
    .map_err(explain)?;

    let report = |state: ServiceState, exit: u32| {
        let accepts = if state == ServiceState::Running {
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
        } else {
            ServiceControlAccept::empty()
        };
        let _ = handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: accepts,
            exit_code: ServiceExitCode::Win32(exit),
            checkpoint: 0,
            wait_hint: if state == ServiceState::StartPending { Duration::from_secs(10) } else { Duration::default() },
            process_id: None,
        });
    };

    report(ServiceState::StartPending, 0);
    let result = (|| -> anyhow::Result<()> {
        let cfg = Config { data_dir, port, public_url: None, allow_any_source: false, allow_ranges: Vec::new(), as_service: true };
        let rt = tokio::runtime::Runtime::new()?;
        // Reporta "rodando" assim que o laço começa; se a porta estiver ocupada,
        // run_hub volta com erro e o serviço é reportado como parado com falha.
        report(ServiceState::Running, 0);
        rt.block_on(super::run_hub(cfg, async {
            let _ = rx.await;
        }))
    })();
    report(ServiceState::Stopped, if result.is_ok() { 0 } else { 1 });
    result
}
