//! A porta do hub precisa estar livre também no loopback: no Windows dá para
//! abrir 0.0.0.0:P com outro programa já em 127.0.0.1:P, e aí o painel local
//! cai no programa errado sem erro nenhum.

use botroom_hub::net::bind_hub;
use std::net::TcpListener;

#[test]
fn refuses_port_taken_on_loopback() {
    let other = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = other.local_addr().unwrap().port();
    let err = bind_hub(port).expect_err("deveria recusar porta ocupada no loopback");
    assert!(err.to_string().contains(&port.to_string()), "mensagem deve citar a porta: {err}");
    assert!(err.to_string().contains("--port"), "mensagem deve dizer como trocar: {err}");
}

#[test]
fn binds_free_port_on_all_interfaces() {
    let probe = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    let listener = bind_hub(port).unwrap();
    assert!(listener.local_addr().unwrap().ip().is_unspecified());
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
}
