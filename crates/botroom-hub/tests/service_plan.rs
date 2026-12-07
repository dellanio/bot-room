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

#[test]
fn data_dir_is_closed_to_other_users() {
    let steps = plan().data_dir_acl_steps();
    let dir = r"C:\ProgramData\BotRoom".to_string();
    // 1) a pasta passa a ser dos Administradores, mesmo que outra conta a tenha criado antes
    assert_eq!(steps[0], [dir.as_str(), "/setowner", "*S-1-5-32-544", "/T", "/C", "/Q"]);
    // 2) sem herança de C:\ProgramData (que deixa qualquer usuário criar arquivos)
    assert_eq!(steps[1][0], dir);
    for want in ["/inheritance:r", "/grant:r", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-544:(OI)(CI)F", r"MEU-PC\fulano:(OI)(CI)RX"] {
        assert!(steps[1].iter().any(|x| x == want), "faltou {want}: {:?}", steps[1]);
    }
    // 3) o que já existia lá dentro perde as permissões antigas
    assert_eq!(steps[2], [format!(r"{dir}\*").as_str(), "/reset", "/T", "/C", "/Q"]);
    for step in &steps {
        assert!(!step.iter().any(|x| x.contains("S-1-5-32-545") || x.contains("S-1-1-0")), "nada para Usuários ou Todos");
    }
}

#[test]
fn acl_falls_back_when_the_installing_user_is_unknown() {
    let secret = PathBuf::from(r"C:\ProgramData\BotRoom\panel.secret");
    let attempts = plan().secret_acl_attempts(&secret);
    assert_eq!(attempts.len(), 2);
    assert!(attempts[0].iter().any(|x| x.ends_with(":R")));
    assert!(!attempts[1].iter().any(|x| x.contains("fulano")), "a segunda tentativa não depende do nome do usuário");
    let dirs = plan().data_dir_acl_attempts();
    assert_eq!(dirs.len(), 2);
    assert!(!dirs[1].iter().flatten().any(|x| x.contains("fulano")));
    let none = InstallPlan { grant_user: None, ..plan() };
    assert_eq!(none.secret_acl_attempts(&secret).len(), 1);
}

#[test]
fn other_networks_get_a_rule_of_their_own() {
    use botroom_hub::service::{firewall_extra_add_args, firewall_extra_command, firewall_extra_delete_args, FIREWALL_RULE_EXTRA};
    assert_eq!(FIREWALL_RULE_EXTRA, "BotRoom (outras redes)");
    let ranges = ["192.168.1.0/24".to_string(), "10.8.0.0/16".to_string()];
    let a = firewall_extra_add_args(8780, &ranges);
    assert_eq!(&a[..4], ["advfirewall", "firewall", "add", "rule"]);
    for want in ["name=BotRoom (outras redes)", "dir=in", "action=allow", "protocol=TCP", "localport=8780", "remoteip=192.168.1.0/24,10.8.0.0/16"] {
        assert!(a.iter().any(|x| x == want), "faltou {want}: {a:?}");
    }
    assert_eq!(firewall_extra_delete_args(), ["advfirewall", "firewall", "delete", "rule", "name=BotRoom (outras redes)"]);
    // a regra do Tailscale não muda por causa das outras redes
    assert!(plan().firewall_add_args().iter().any(|x| x == "remoteip=100.64.0.0/10,fd7a:115c:a1e0::/48"));

    // o que o dono cola no terminal quando o hub não roda como serviço
    let cmd = firewall_extra_command(8780, &ranges);
    assert_eq!(
        cmd,
        "netsh advfirewall firewall delete rule \"name=BotRoom (outras redes)\" & netsh advfirewall firewall add rule \"name=BotRoom (outras redes)\" dir=in action=allow protocol=TCP localport=8780 remoteip=192.168.1.0/24,10.8.0.0/16"
    );
    assert_eq!(firewall_extra_command(8780, &[]), "netsh advfirewall firewall delete rule \"name=BotRoom (outras redes)\"");
}
