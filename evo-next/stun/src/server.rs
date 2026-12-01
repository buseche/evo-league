use std::net::{Ipv4Addr, SocketAddr};

use thiserror::Error;
use tokio::net::UdpSocket;
use tracing::{debug, warn};

use crate::protocol::{build_response, parse_request};

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("socket error: {0}")]
    Io(#[from] std::io::Error),
}

pub async fn run(socket: UdpSocket, public_ip: Ipv4Addr) -> Result<(), ServerError> {
    let local_port = socket.local_addr()?.port();
    // Larger than any valid request so oversized datagrams fail the length check.
    let mut buf = [0u8; 2048];
    loop {
        let (len, peer) = match socket.recv_from(&mut buf).await {
            Ok(received) => received,
            Err(err) => {
                warn!(%err, "recv_from failed");
                continue;
            }
        };
        let SocketAddr::V4(client) = peer else {
            debug!(%peer, "ignoring non-IPv4 sender");
            continue;
        };
        match parse_request(&buf[..len]) {
            Ok(txid) => {
                let reply = build_response(&txid, client, public_ip, local_port);
                if let Err(err) = socket.send_to(&reply, peer).await {
                    warn!(%err, %peer, "send_to failed");
                }
            }
            Err(reason) => debug!(%peer, %reason, "dropped packet"),
        }
    }
}
