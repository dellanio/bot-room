//! Garante que `ui/dist` existe, para o binário compilar mesmo antes de a
//! interface ser construída (`npm run build` em `ui/`).
use std::{fs, path::Path};

fn main() {
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/dist");
    let index = dist.join("index.html");
    if !index.exists() {
        fs::create_dir_all(&dist).expect("criar ui/dist");
        fs::write(
            &index,
            "<!doctype html><meta charset=\"utf-8\"><title>BotRoom</title>\
             <p>Interface ainda não compilada: rode <code>npm run build</code> em <code>ui/</code>.</p>",
        )
        .expect("escrever ui/dist/index.html");
    }
    println!("cargo:rerun-if-changed=../../ui/dist");
}
