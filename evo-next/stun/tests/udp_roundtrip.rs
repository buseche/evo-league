use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use evo_stun::server;
use tokio::net::UdpSocket;
use tokio::time::timeout;

const TXID: [u8; 16] = *b"roundtrip-txid!!";

async fn start_server() -> SocketAddr {
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = socket.local_addr().unwrap();
    tokio::spawn(server::run(socket, Ipv4Addr::new(203, 0, 113, 9)));
    addr
}

fn binding_request(attrs: &[u8]) -> Vec<u8> {
    let mut buf = vec![0x00, 0x01];
    buf.extend_from_slice(&(attrs.len() as u16).to_be_bytes());
    buf.extend_from_slice(&TXID);
    buf.extend_from_slice(attrs);
    buf
}

#[tokio::test]
async fn replies_with_client_address_and_echoed_txid() {
    let server_addr = start_server().await;
    let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let client_addr = client.local_addr().unwrap();
    client
        .send_to(&binding_request(&[]), server_addr)
        .await
        .unwrap();

    let mut buf = [0u8; 512];
    let (len, from) = timeout(Duration::from_secs(2), client.recv_from(&mut buf))
        .await
        .expect("no reply")
        .unwrap();
    assert_eq!(from, server_addr);
    assert_eq!(&buf[0..2], &[0x01, 0x01]);
    assert_eq!(&buf[4..20], &TXID);
    let SocketAddr::V4(v4) = client_addr else {
        unreachable!()
    };
    assert_eq!(&buf[20..24], &[0, 1, 0, 8]);
    assert_eq!(&buf[26..28], &v4.port().to_be_bytes());
    assert_eq!(&buf[28..32], &v4.ip().octets());
    // SOURCE-ADDRESS carries the public ip and the receiving port.
    assert_eq!(&buf[38..40], &server_addr.port().to_be_bytes());
    assert_eq!(&buf[40..44], &[203, 0, 113, 9]);
    assert_eq!(len, 88);
}

#[tokio::test]
async fn change_ip_request_is_answered_from_same_socket() {
    let server_addr = start_server().await;
    let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let change = [0x00, 0x03, 0x00, 0x04, 0, 0, 0, 0x04];
    client
        .send_to(&binding_request(&change), server_addr)
        .await
        .unwrap();

    let mut buf = [0u8; 512];
    let (len, from) = timeout(Duration::from_secs(1), client.recv_from(&mut buf))
        .await
        .expect("server must reply")
        .unwrap();
    assert_eq!(from, server_addr);
    assert_eq!(&buf[0..2], &[0x01, 0x01]);
    assert_eq!(len, 88);
}

#[tokio::test]
async fn change_port_request_gets_no_reply() {
    let server_addr = start_server().await;
    let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let change = [0x00, 0x03, 0x00, 0x04, 0, 0, 0, 0x02];
    client
        .send_to(&binding_request(&change), server_addr)
        .await
        .unwrap();

    let mut buf = [0u8; 512];
    let res = timeout(Duration::from_millis(300), client.recv_from(&mut buf)).await;
    assert!(res.is_err(), "server must stay silent");
}
