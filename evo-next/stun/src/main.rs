use std::env;
use std::net::Ipv4Addr;
use std::process::ExitCode;

use evo_stun::server;
use tokio::net::UdpSocket;
use tracing::{error, info};

const DEFAULT_PORTS: &str = "3478,3479";

fn load_config() -> Result<(Ipv4Addr, Vec<u16>), String> {
    let ip = env::var("STUN_PUBLIC_IP").map_err(|_| "STUN_PUBLIC_IP is required".to_string())?;
    let ip: Ipv4Addr = ip
        .trim()
        .parse()
        .map_err(|e| format!("STUN_PUBLIC_IP={ip:?} is not an IPv4 address: {e}"))?;
    let raw = env::var("STUN_PORTS").unwrap_or_else(|_| DEFAULT_PORTS.to_string());
    let ports = raw
        .split(',')
        .map(|p| {
            p.trim()
                .parse::<u16>()
                .map_err(|e| format!("bad port {p:?} in STUN_PORTS: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if ports.is_empty() {
        return Err("STUN_PORTS is empty".to_string());
    }
    Ok((ip, ports))
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("info".parse().unwrap()),
        )
        .init();
    let (public_ip, ports) = match load_config() {
        Ok(cfg) => cfg,
        Err(msg) => {
            error!("{msg}");
            return ExitCode::FAILURE;
        }
    };
    let mut tasks = tokio::task::JoinSet::new();
    for port in ports {
        let socket = match UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).await {
            Ok(s) => s,
            Err(err) => {
                error!(port, %err, "cannot bind UDP port");
                return ExitCode::FAILURE;
            }
        };
        info!(port, %public_ip, "stun listening");
        tasks.spawn(server::run(socket, public_ip));
    }
    tokio::select! {
        _ = tokio::signal::ctrl_c() => info!("shutting down"),
        Some(res) = tasks.join_next() => error!(?res, "server task exited"),
    }
    ExitCode::SUCCESS
}
