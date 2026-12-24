use crossbeam_channel::{Receiver, Sender, unbounded};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::ClientRequestBuilder;
use tokio_tungstenite::tungstenite::handshake::client::Response;
use tokio_tungstenite::tungstenite::http::Uri;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use crate::exchange::{Endpoint, NetEvent};

pub struct Transport {
    outgoing: mpsc::UnboundedSender<Vec<u8>>,
    pub events: Receiver<NetEvent>,
}

impl Transport {
    pub fn connect(endpoint: Endpoint) -> Self {
        let (outgoing, out_rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let (event_tx, events) = unbounded();
        std::thread::Builder::new()
            .name("net".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("net runtime");
                let reason = match runtime.block_on(run(endpoint, out_rx, event_tx.clone())) {
                    Ok(()) => "closed".to_string(),
                    Err(e) => e,
                };
                let _ = event_tx.send(NetEvent::Closed(reason));
            })
            .expect("spawn net thread");
        Self { outgoing, events }
    }

    pub fn send(&self, bytes: Vec<u8>) {
        let _ = self.outgoing.send(bytes);
    }
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn open(request: ClientRequestBuilder) -> Result<(Socket, Response), Error> {
    let disable_nagle = true;
    tokio_tungstenite::connect_async_with_config(request, None, disable_nagle).await
}

async fn run(endpoint: Endpoint, mut out: mpsc::UnboundedReceiver<Vec<u8>>, events: Sender<NetEvent>) -> Result<(), String> {
    let uri: Uri = endpoint.url.parse().map_err(|e| format!("bad url: {e}"))?;
    let mut request = ClientRequestBuilder::new(uri).with_sub_protocol(endpoint.subprotocol.clone());
    if let Some(origin) = &endpoint.origin {
        request = request.with_header("Origin", origin.clone());
    }
    let (socket, response) = open(request).await.map_err(|e| format!("connect: {e}"))?;
    let agreed = response.headers().get("sec-websocket-protocol").and_then(|v| v.to_str().ok());
    if agreed != Some(endpoint.subprotocol.as_str()) {
        let mut socket = socket;
        let _ = socket.close(None).await;
        return Err("WebSocket subprotocol was not negotiated".into());
    }
    events.send(NetEvent::Opened).map_err(|_| "client gone")?;
    let (mut sink, mut stream) = socket.split();
    let writer = async move {
        while let Some(bytes) = out.recv().await {
            sink.send(Message::Binary(bytes.into())).await.map_err(|e| format!("send: {e}"))?;
        }
        let _ = sink.close().await;
        Ok::<(), String>(())
    };
    let reader = async move {
        loop {
            match stream.next().await {
                Some(Ok(Message::Binary(data))) => events.send(NetEvent::Data(data.to_vec())).map_err(|_| "client gone")?,
                Some(Ok(Message::Text(text))) => events.send(NetEvent::Data(text.as_bytes().to_vec())).map_err(|_| "client gone")?,
                Some(Ok(Message::Close(frame))) => {
                    return Err(frame.map_or("server closed".into(), |f| format!("server closed: {}", f.reason)));
                }
                Some(Ok(_)) => {}
                Some(Err(e)) => return Err(format!("read: {e}")),
                None => return Err("read: connection closed".into()),
            }
        }
    };
    tokio::select! {
        result = writer => result,
        result = reader => result,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::handshake::server::{Request, Response as Accepted};
    use tokio_tungstenite::tungstenite::protocol::CloseFrame;
    use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

    use super::*;

    const TIMEOUT: Duration = Duration::from_secs(5);

    fn spawn_server(
        script: impl AsyncFnOnce(tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>) + Send + 'static,
    ) -> (u16, std::thread::JoinHandle<()>) {
        let (port_tx, port_rx) = channel();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async move {
                let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                port_tx.send(listener.local_addr().unwrap().port()).unwrap();
                let (stream, _) = listener.accept().await.unwrap();
                let socket = tokio_tungstenite::accept_hdr_async(stream, |_: &Request, mut response: Accepted| {
                    response.headers_mut().insert("Sec-WebSocket-Protocol", "test".parse().unwrap());
                    Ok(response)
                })
                .await
                .unwrap();
                script(socket).await;
            });
        });
        (port_rx.recv().unwrap(), thread)
    }

    fn endpoint(port: u16) -> Endpoint {
        Endpoint { url: format!("ws://127.0.0.1:{port}/websocket"), subprotocol: "test".into(), origin: None }
    }

    fn next(transport: &Transport) -> NetEvent {
        transport.events.recv_timeout(TIMEOUT).expect("network event")
    }

    #[test]
    fn stays_connected_across_idle_roundtrips_and_server_close() {
        let (port, server) = spawn_server(async |mut socket| {
            tokio::time::sleep(Duration::from_millis(300)).await;
            socket.send(Message::Binary(b"hello".as_slice().into())).await.unwrap();
            match futures_util::StreamExt::next(&mut socket).await.unwrap().unwrap() {
                Message::Binary(data) => assert_eq!(&data[..], b"ping"),
                other => panic!("unexpected client message: {other:?}"),
            }
            socket.send(Message::Binary(b"pong".as_slice().into())).await.unwrap();
            let frame = CloseFrame { code: CloseCode::Normal, reason: "bye".into() };
            socket.send(Message::Close(Some(frame))).await.unwrap();
        });
        let transport = Transport::connect(endpoint(port));
        assert!(matches!(next(&transport), NetEvent::Opened));
        match next(&transport) {
            NetEvent::Data(data) => assert_eq!(data, b"hello"),
            other => panic!("unexpected event: {other:?}"),
        }
        transport.send(b"ping".to_vec());
        match next(&transport) {
            NetEvent::Data(data) => assert_eq!(data, b"pong"),
            other => panic!("unexpected event: {other:?}"),
        }
        match next(&transport) {
            NetEvent::Closed(reason) => assert_eq!(reason, "server closed: bye"),
            other => panic!("unexpected event: {other:?}"),
        }
        server.join().unwrap();
    }

    #[test]
    fn a_message_is_sent_without_waiting_for_the_one_before() {
        let (port, server) = spawn_server(async |_| {});
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let request = ClientRequestBuilder::new(endpoint(port).url.parse().unwrap()).with_sub_protocol("test");
        let (socket, _) = runtime.block_on(open(request)).unwrap();
        let MaybeTlsStream::Plain(stream) = socket.get_ref() else { panic!("a plain connection") };
        assert!(stream.nodelay().unwrap());
        server.join().unwrap();
    }

    #[test]
    fn drop_closes_the_connection() {
        let (port, server) = spawn_server(async |mut socket| {
            loop {
                match futures_util::StreamExt::next(&mut socket).await {
                    None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return,
                    Some(Ok(_)) => {}
                }
            }
        });
        let transport = Transport::connect(endpoint(port));
        assert!(matches!(next(&transport), NetEvent::Opened));
        drop(transport);
        server.join().unwrap();
    }
}
