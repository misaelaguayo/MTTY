use std::sync::{Arc, Mutex};

use futures_util::{SinkExt, StreamExt};
use mtty_grid::Grid;
use serde::Deserialize;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::tungstenite::Message;

use crate::TermCommand;

#[derive(Deserialize)]
struct ResizeMessage {
    cols: u16,
    rows: u16,
}

/// Accepts WebSocket connections and bridges each one to the terminal: it
/// gets a full grid snapshot on connect, then a stream of `GridUpdate`
/// deltas; input (raw bytes) and resize requests flow back the other way.
/// This is the only WebSocket-specific code in the crate — a native
/// renderer could instead just hold `grid`/`update_tx`/`cmd_tx` directly.
pub async fn serve(
    addr: &str,
    grid: Arc<Mutex<Grid>>,
    update_tx: broadcast::Sender<String>,
    cmd_tx: mpsc::UnboundedSender<TermCommand>,
) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(addr).await?;
    log::info!("Listening for WebSocket connections on {addr}");

    loop {
        let (stream, peer) = listener.accept().await?;
        let grid = grid.clone();
        let update_tx = update_tx.clone();
        let cmd_tx = cmd_tx.clone();

        tokio::spawn(async move {
            if let Err(e) = handle_connection(stream, grid, update_tx, cmd_tx).await {
                log::debug!("Connection from {peer} ended: {e}");
            }
        });
    }
}

async fn handle_connection(
    stream: TcpStream,
    grid: Arc<Mutex<Grid>>,
    update_tx: broadcast::Sender<String>,
    cmd_tx: mpsc::UnboundedSender<TermCommand>,
) -> Result<(), Box<dyn std::error::Error>> {
    let ws_stream = tokio_tungstenite::accept_async(stream).await?;
    let (mut write, mut read) = ws_stream.split();

    // Subscribe *before* reading the snapshot: if an update lands in between,
    // it'll be reflected in the snapshot and also sitting in `rx`'s queue,
    // and replaying it is a harmless no-op. Subscribing after the snapshot
    // could instead silently miss that update, leaving the client stale.
    let mut rx = update_tx.subscribe();

    let full_json = {
        let grid = grid.lock().expect("grid mutex poisoned");
        serde_json::to_string(&grid.full_update())?
    };
    write.send(Message::Text(full_json.into())).await?;

    loop {
        tokio::select! {
            update = rx.recv() => {
                match update {
                    Ok(json) => {
                        if write.send(Message::Text(json.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let full_json = {
                            let grid = grid.lock().expect("grid mutex poisoned");
                            serde_json::to_string(&grid.full_update())?
                        };
                        if write.send(Message::Text(full_json.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = read.next() => {
                match incoming {
                    Some(Ok(Message::Binary(data))) => {
                        let _ = cmd_tx.send(TermCommand::Input(data.into()));
                    }
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(resize) = serde_json::from_str::<ResizeMessage>(&text) {
                            let _ = cmd_tx.send(TermCommand::Resize {
                                cols: resize.cols,
                                rows: resize.rows,
                            });
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    Ok(())
}
