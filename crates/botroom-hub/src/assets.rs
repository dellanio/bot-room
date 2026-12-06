//! Interface web embutida no binário.
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/../../ui/dist"]
struct Ui;

fn file(path: &str) -> Option<Response> {
    let f = Ui::get(path)?;
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    // arquivos do Vite têm hash no nome e podem ser guardados para sempre
    let cache = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    Some(([(header::CONTENT_TYPE, mime.as_ref().to_string()), (header::CACHE_CONTROL, cache.to_string())], f.data).into_response())
}

/// Serve o arquivo pedido ou, se não existir, o `index.html` (as rotas da
/// interface são resolvidas no navegador).
pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    // caminhos do servidor que não casaram com nenhuma rota não viram página
    if ["api/", "bot/", "avatars/", "invite/", "ws"].iter().any(|p| path.starts_with(p)) {
        return crate::error::ApiError::not_found().into_response();
    }
    file(path)
        .or_else(|| file("index.html"))
        .unwrap_or_else(|| (StatusCode::NOT_FOUND, "interface não encontrada").into_response())
}
