mod common;
use common::*;

#[tokio::test]
async fn about_tells_the_owner_the_installed_version() {
    let (hub, owner) = spawn_with_owner().await;
    let r = owner.get(hub.url("/api/v1/about")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    // os testes falam com o hub pela própria máquina
    assert_eq!(v["local"], true);
    assert_eq!(v["web_url"], hub.base);
    // o caminho da pasta de dados não sai do servidor: quem abre a pasta é o painel
    assert!(v.get("data_dir").is_none());
}

#[tokio::test]
async fn about_needs_the_owner_session() {
    let (hub, _owner) = spawn_with_owner().await;
    assert_eq!(client().get(hub.url("/api/v1/about")).send().await.unwrap().status(), 401);
}
