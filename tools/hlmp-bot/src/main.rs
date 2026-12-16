//! `hlmp-bot`: conecta N jogadores falsos que andam em círculo ao redor de um ponto.
//!
//! ```text
//! cargo run -p hlmp-bot -- --address 127.0.0.1:7777 --fingerprint <hex> --count 3
//! ```

use std::time::Duration;

use clap::Parser;
use hlmp_net::{CertVerification, ClientSession};
use hlmp_protocol::{
    Appearance, Hello, MovementMode, PROTOCOL_VERSION, PlayerState, Rot3, ServerDatagram,
    ServerMessage, Vec3,
};
use tracing::{info, warn};

#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    #[arg(long, default_value = "127.0.0.1:7777")]
    address: String,
    /// Fingerprint do servidor. Sem ele, o certificado não é verificado.
    #[arg(long)]
    fingerprint: Option<String>,
    #[arg(long, default_value_t = 1)]
    count: u32,
    /// Centro do círculo (x,y,z em cm). Use a posição do seu personagem para vê-los no jogo.
    #[arg(long, value_delimiter = ',', default_value = "0,0,0")]
    center: Vec<f32>,
    #[arg(long, default_value_t = 500.0)]
    radius: f32,
    #[arg(long)]
    password: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("info,quinn=warn")
        .init();
    let args = Args::parse();
    let center = match args.center.as_slice() {
        [x, y, z] => Vec3::new(*x, *y, *z),
        _ => anyhow::bail!("--center precisa de 3 valores: x,y,z"),
    };

    let mut tasks = Vec::new();
    for i in 0..args.count {
        let verification = match &args.fingerprint {
            Some(fp) => CertVerification::Pinned(fp.clone()),
            None => CertVerification::InsecureAcceptAny,
        };
        let hello = Hello {
            protocol_version: PROTOCOL_VERSION,
            client_version: format!("bot-{}", env!("CARGO_PKG_VERSION")),
            nickname: format!("Bot {}", i + 1),
            appearance: Appearance::default(),
            password: args.password.clone(),
        };
        let address = args.address.clone();
        let phase = i as f32 * std::f32::consts::TAU / args.count as f32;
        let radius = args.radius;
        tasks.push(tokio::spawn(async move {
            if let Err(e) = run_bot(&address, verification, hello, center, radius, phase).await {
                warn!("bot {}: {e:#}", i + 1);
            }
        }));
    }
    tokio::select! {
        _ = futures_join(tasks) => {}
        _ = tokio::signal::ctrl_c() => info!("encerrando bots"),
    }
    Ok(())
}

async fn futures_join(tasks: Vec<tokio::task::JoinHandle<()>>) {
    for t in tasks {
        let _ = t.await;
    }
}

async fn run_bot(
    address: &str,
    verification: CertVerification,
    hello: Hello,
    center: Vec3,
    radius: f32,
    phase: f32,
) -> anyhow::Result<()> {
    let nickname = hello.nickname.clone();
    let session = ClientSession::connect(address, verification, hello).await?;
    info!(%nickname, player_id = session.welcome.player_id, "conectado");

    let ClientSession {
        connection,
        control,
        ..
    } = session;
    let (_send, recv) = control.split();
    let mut messages = recv.spawn_reader::<ServerMessage>();
    let mut ticker = tokio::time::interval(Duration::from_millis(50));
    let speed = 300.0; // cm/s
    let mut angle = phase;
    let mut seq = 0u32;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                angle += speed / radius * 0.05;
                seq += 1;
                let position = Vec3::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                    center.z,
                );
                let velocity = Vec3::new(-speed * angle.sin(), speed * angle.cos(), 0.0);
                let state = PlayerState {
                    seq,
                    position,
                    rotation: Rot3::new(0.0, angle.to_degrees() + 90.0, 0.0),
                    velocity,
                    movement: MovementMode::Jog,
                    flags: 0,
                };
                hlmp_net::client::send_datagram(&connection, &hlmp_protocol::ClientDatagram::State(state))?;
            }
            msg = messages.recv() => match msg {
                Some(Ok(ServerMessage::Chat { from, text })) => info!(%nickname, from, %text, "chat"),
                Some(Ok(ServerMessage::Kicked { reason })) => anyhow::bail!("removido: {reason}"),
                Some(Ok(other)) => info!(%nickname, ?other, "evento"),
                Some(Err(e)) => anyhow::bail!("controle: {e}"),
                None => anyhow::bail!("controle encerrado"),
            },
            dg = hlmp_net::client::recv_datagram::<ServerDatagram>(&connection) => {
                if let Err(e) = dg {
                    anyhow::bail!("conexão: {e}");
                }
            }
        }
    }
}
