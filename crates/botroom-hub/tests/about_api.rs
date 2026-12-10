mod common;
use common::*;

#[tokio::test]
async fn about_tells_the_owner_the_version_and_the_data_folder() {
    let (hub, owner) = spawn_with_owner().await;
    let r = owner.get(hub.url("/api/v1/about")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["data_dir"], hub.dir.path().display().to_string());
}

#[tokio::test]
async fn about_needs_the_owner_session() {
    let (hub, _owner) = spawn_with_owner().await;
    // o caminho da pasta diz algo sobre a máquina: só o dono vê
    assert_eq!(client().get(hub.url("/api/v1/about")).send().await.unwrap().status(), 401);
}
