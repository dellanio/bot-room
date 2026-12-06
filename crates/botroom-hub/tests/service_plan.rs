use botroom_hub::hubfile::HubFile;
use botroom_hub::service::{firewall_delete_args, InstallPlan, FIREWALL_RULE, SERVICE_NAME};
use std::path::PathBuf;

fn plan() -> InstallPlan {
    InstallPlan {
        exe: PathBuf::from(r"C:\Program Files\BotRoom\botroom-hub.exe"),
        data_dir: PathBuf::from(r"C:\ProgramData\BotRoom"),
        port: 8780,
        grant_user: Some(r"MEU-PC\fulano".into()),
    }
}

#[test]
fn names_match_the_design() {
    assert_eq!(SERVICE_NAME, "BotRoom");
    assert_eq!(FIREWALL_RULE, "BotRoom (Tailscale)");
}

#[test]
fn service_starts_with_data_dir_and_port() {
    assert_eq!(plan().service_args(), ["service", "run", "--data-dir", r"C:\ProgramData\BotRoom", "--port", "8780"]);
}

#[test]
fn firewall_opens_only_to_tailscale() {
    let a = plan().firewall_add_args();
    assert_eq!(&a[..4], ["advfirewall", "firewall", "add", "rule"]);
    for want in ["name=BotRoom (Tailscale)", "dir=in", "action=allow", "protocol=TCP", "localport=8780",
                 "remoteip=100.64.0.0/10,fd7a:115c:a1e0::/48"] {
        assert!(a.iter().any(|x| x == want), "faltou {want}: {a:?}");
    }
    assert!(!a.iter().any(|x| x.contains("remoteip=any")));
    assert_eq!(firewall_delete_args(), ["advfirewall", "firewall", "delete", "rule", "name=BotRoom (Tailscale)"]);
}

#[test]
fn secret_is_readable_by_system_admins_and_installer_only() {
    let a = plan().secret_acl_args(&PathBuf::from(r"C:\ProgramData\BotRoom\panel.secret"));
    assert!(a.contains(&"/inheritance:r".to_string()));
    assert!(a.contains(&"*S-1-5-18:F".to_string())); // SYSTEM
    assert!(a.contains(&"*S-1-5-32-544:F".to_string())); // Administradores
    assert!(a.contains(&r"MEU-PC\fulano:R".to_string()));
    assert!(!a.iter().any(|x| x.contains("S-1-5-32-545") || x.contains("S-1-1-0")), "nada para Usuários ou Todos");
    let none = InstallPlan { grant_user: None, ..plan() };
    assert_eq!(none.secret_acl_args(&PathBuf::from("x")).len(), 5);
}

#[test]
fn install_plan_is_idempotent() {
    // o mesmo plano gera os mesmos comandos: instalar duas vezes não acumula regras
    assert_eq!(plan().firewall_add_args(), plan().firewall_add_args());
    assert_eq!(plan().service_args(), plan().service_args());
}

#[test]
fn hub_file_roundtrip_and_garbage() {
    let dir = tempfile::tempdir().unwrap();
    assert!(HubFile::load(dir.path()).is_none());
    HubFile { port: 9123 }.save(dir.path()).unwrap();
    assert_eq!(HubFile::load(dir.path()).unwrap().port, 9123);
    std::fs::write(dir.path().join("hub.json"), "{ não é json").unwrap();
    assert!(HubFile::load(dir.path()).is_none());
}
