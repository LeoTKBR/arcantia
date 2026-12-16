use std::path::PathBuf;

use clap::Parser;
use hlmp_net::ServerIdentity;
use hlmp_server::ServerConfig;
use tracing::info;
use tracing_subscriber::EnvFilter;

/// Servidor dedicado do HLMP (Hogwarts Legacy Multiplayer).
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Arquivo de configuração TOML. Sem ele, usa os valores padrão.
    #[arg(short, long)]
    config: Option<PathBuf>,

    /// Imprime a configuração padrão em TOML e sai.
    #[arg(long)]
    print_default_config: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    if args.print_default_config {
        println!("{}", toml::to_string_pretty(&ServerConfig::default())?);
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,quinn=warn".into()),
        )
        .init();

    let config = match &args.config {
        Some(path) => ServerConfig::load(path)?,
        None => ServerConfig::default(),
    };

    let identity = ServerIdentity::load_or_generate(&config.tls_dir())?;
    let name = config.name.clone();
    let max_players = config.max_players;
    let server = hlmp_server::start(config, identity).await?;

    info!(%name, addr = %server.local_addr, max_players, "servidor iniciado");
    info!(fingerprint = %server.fingerprint, "divulgue este fingerprint aos jogadores");

    tokio::signal::ctrl_c().await?;
    info!("Ctrl+C recebido, encerrando...");
    server.shutdown().await;
    Ok(())
}
