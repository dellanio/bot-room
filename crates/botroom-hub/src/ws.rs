//! WebSocket do painel: entrega ao vivo o que acontece nas salas.
use crate::auth::OwnerSession;
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;

pub async fn handler(State(st): State<AppState>, _s: OwnerSession, ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade(move |socket| stream(st, socket))
}

async fn stream(st: AppState, mut socket: WebSocket) {
    let mut rx = st.hub.subscribe();
    loop {
        tokio::select! {
            event = rx.recv() => {
                let payload = match event {
                    Ok(e) => e.to_json(crate::now_ms()),
                    // o painel ficou para trás: pede que recarregue o estado
                    Err(RecvError::Lagged(_)) => json!({ "type": "resync" }),
                    Err(RecvError::Closed) => break,
                };
                if socket.send(Message::Text(payload.to_string().into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}
