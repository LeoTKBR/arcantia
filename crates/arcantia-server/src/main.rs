//! Servidor dedicado (console). Para o painel gráfico do anfitrião, veja `arcantia-host`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use arcantia_server::ServerConfig;
use arcantia_server::host::{self, Host};
use arcantia_server::mods::ModState;
use clap::Parser;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::prelude::*;

/// Servidor dedicado do ARCANTIA (Hogwarts Legacy Multiplayer).
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Arquivo de configuração. Padrão: `server.toml` ao lado do executável (criado se não
    /// existir).
    #[arg(short, long)]
    config: Option<PathBuf>,

    /// Imprime o modelo de configuração e sai.
    #[arg(long)]
    print_default_config: bool,

    /// Registra as métricas do mundo (tick, datagramas, mensagens) a cada N segundos (0 = não
    /// registra). Útil em testes de carga; o painel mostra as mesmas na aba Desempenho.
    #[arg(long, default_value_t = 0)]
    metrics_every: u64,
}

fn default_config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("server.toml")))
        .unwrap_or_else(|| PathBuf::from("server.toml"))
}

/// Guarde o retorno até o fim: ao ser descartado, os registros pendentes são escritos.
fn init_logging(log_dir: &Path) -> Vec<tracing_appender::non_blocking::WorkerGuard> {
    let filter = || {
        EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "info,quinn=warn,sqlx=warn,igd_next=warn".into())
    };
    // Em outra thread: no Windows, selecionar texto na janela do console trava quem escreve nela, e
    // o mundo inteiro pararia junto.
    let (stdout, console_guard) = tracing_appender::non_blocking(std::io::stdout());
    let console = tracing_subscriber::fmt::layer()
        .with_writer(stdout)
        .with_filter(filter());
    let (file_layer, guard) = match std::fs::create_dir_all(log_dir) {
        Ok(()) => {
            let appender = tracing_appender::rolling::daily(log_dir, "server.log");
            let (writer, guard) = tracing_appender::non_blocking(appender);
            let layer = tracing_subscriber::fmt::layer()
                .with_writer(writer)
                .with_ansi(false)
                .with_filter(filter());
            (Some(layer), Some(guard))
        }
        Err(_) => (None, None),
    };
    tracing_subscriber::registry()
        .with(console)
        .with(file_layer)
        .init();
    [Some(console_guard), guard].into_iter().flatten().collect()
}

/// Quanto esperar a verificação da rede antes de mostrar o resumo (os jogadores já podem entrar).
const NETWORK_WAIT: Duration = Duration::from_secs(20);

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        error!("{e:#}");
        eprintln!("\nERRO: {e:#}\n");
        // Aberto com duplo clique: segura a janela para o anfitrião ler o erro.
        #[cfg(windows)]
        {
            eprintln!("Pressione Enter para fechar.");
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
        }
        std::process::exit(1);
    }
}

async fn run() -> anyhow::Result<()> {
    let args = Args::parse();
    if args.print_default_config {
        print!("{}", arcantia_server::config::TEMPLATE);
        return Ok(());
    }

    let metrics_every = args.metrics_every;
    let config_path = args.config.unwrap_or_else(default_config_path);
    let (config, created) = ServerConfig::load_or_create(&config_path)?;
    let _log_guard = init_logging(&config.data_dir.join("logs"));
    if created {
        info!(path = %config_path.display(), "configuração criada com os valores padrão");
    }
    info!(path = %config_path.display(), version = env!("CARGO_PKG_VERSION"), "iniciando");

    let host = Host::start(config).await?;
    host.reach.ready(NETWORK_WAIT).await;
    print_banner(&host);
    tokio::select! {
        _ = host::wait_for_shutdown_signal() => {}
        _ = log_metrics(&host, metrics_every) => {}
    }
    host.shutdown().await;
    Ok(())
}

/// Métricas do mundo no log a cada `every` segundos (nunca termina; com 0, não faz nada).
async fn log_metrics(host: &Host, every: u64) {
    if every == 0 {
        return std::future::pending().await;
    }
    let budget_ms = 1000.0 / f32::from(host.config.tick_rate.max(1));
    let mut ticker = tokio::time::interval(Duration::from_secs(every));
    ticker.tick().await;
    // Zera os acumuladores: a primeira medição cobre só o intervalo.
    let _ = host.server.metrics().await;
    loop {
        ticker.tick().await;
        let m = host.server.metrics().await;
        let per_sec = |n: u64| format!("{:.0}", n as f64 / every as f64);
        info!(
            jogadores = m.players,
            tick = m.tick,
            tick_medio_ms = format!("{:.2}", m.tick_avg_ms),
            tick_max_ms = format!("{:.2}", m.tick_max_ms),
            orcamento_ms = format!("{budget_ms:.0}"),
            datagramas_por_s = per_sec(m.datagrams_sent),
            mensagens_por_s = per_sec(m.messages_sent),
            entidades_vivas = m.entities_alive,
            desconectados_por_lentidao = m.slow_disconnects,
            "métricas"
        );
    }
}

fn print_banner(host: &Host) {
    let reach = host.reach.current();
    let c = &host.config;
    let line = "═".repeat(74);
    println!("\n╔{line}╗");
    println!("  ✦  {}  —  até {} bruxos", c.name, c.max_players);
    println!("╚{line}╝");
    println!(
        "  Portas      : UDP {} (jogo, QUIC) e TCP {} (contas, TLS 1.3); chaves pós-quânticas",
        host.game_port(),
        reach.ports.accounts
    );
    if let Some((address, scope)) = reach.share() {
        println!("  Divulgue    : {address}   ({scope})");
    }
    for (who, address) in reach.alternatives() {
        println!("                {address}   ({})", who.to_lowercase());
    }
    println!("  Rede        : {}", reach.headline());
    for step in reach.steps() {
        println!("                - {step}");
    }
    let g = &c.gameplay;
    println!(
        "  Combate     : {} — {}",
        g.pvp_mode.label(),
        g.pvp_mode.description()
    );
    let rules = c.rules();
    if g.pvp_mode.rewards_kills() {
        println!("                {}", rules.kill_xp_label());
    }
    println!(
        "  Rates       : {} · nível máximo {} (nível 1 = 0 a {} XP)",
        rules.rates_label(),
        g.max_level,
        g.level_xp_base
    );
    let chat = &c.chat;
    println!(
        "  Chat        : global · {} mensagens ao entrar · até {} a cada {} s por jogador · guardado {}",
        chat.history_on_join,
        chat.flood_max_messages,
        chat.flood_window_secs,
        match chat.retention_days {
            0 => "para sempre".to_owned(),
            d => format!("por {d} dias"),
        }
    );
    println!(
        "  Mundo       : visão de {:.0} m · até {} jogadores e {} criaturas/NPCs visíveis por pessoa",
        g.view_distance / 100.0,
        g.max_visible_players,
        g.max_visible_entities
    );
    println!(
        "  Vida        : {:.0} (+{:.0}/nível) · regenera {:.0}/s fora de combate · reaparece em {} s{} · proteção {} s",
        g.player_base_health,
        g.player_health_per_level,
        g.player_regen_per_sec,
        g.respawn_secs,
        match g.respawn_point {
            Some([x, y, z]) => format!(" em ({x:.0}, {y:.0}, {z:.0})"),
            None => " onde caiu".into(),
        },
        g.respawn_protection_secs
    );
    let w = &c.world;
    let clock = if w.day_length_minutes > 0.0 {
        format!(
            "dia de {} min, começa às {}",
            w.day_length_minutes,
            human_hour(w.start_hour)
        )
    } else {
        format!("parado às {}", human_hour(w.start_hour))
    };
    let weather = if w.dynamic_weather {
        format!(
            "{} (sorteio a cada {} min)",
            w.start_weather.label(),
            w.weather_change_minutes
        )
    } else {
        format!("{} (fixo)", w.start_weather.label())
    };
    println!("  Relógio     : {clock} · clima {weather}");
    let p = &c.persistence;
    println!(
        "  Saves       : login {} · logout {} · a cada {} · histórico {} dias",
        yes_no(p.save_on_login),
        yes_no(p.save_on_logout),
        human_interval(p.autosave_interval_secs),
        p.history_retention_days
    );
    let content = &host.content;
    println!(
        "  Conteúdo    : {} criaturas · {} NPCs · {} spawns ({} no mundo) · {} itens · {} feitiços",
        content.creatures.len(),
        content.npcs.len(),
        content.spawns.len(),
        content.spawned_entities(),
        content.items.len(),
        content.spells.len(),
    );
    println!(
        "                ({}){}",
        c.content_dir.display(),
        if g.simulate_creatures {
            ""
        } else {
            " · IA das criaturas desligada"
        }
    );
    println!("  Mods        : {}", mods_summary(host));
    println!("  Ouro inicial: {}", g.starting_gold);
    println!("  Fingerprint : {}", host.server.fingerprint);
    println!("                (o launcher grava no primeiro acesso; confira com seus jogadores)");
    println!("{}", "─".repeat(76));
    println!("  Ctrl+C para encerrar (salva todos os jogadores e desliga o MySQL).\n");
}

fn mods_summary(host: &Host) -> String {
    let Some(mods) = host.server.mods() else {
        return "desligados".into();
    };
    let dir = host.config.mods.dir.display();
    let list = mods.list();
    if list.is_empty() {
        return format!("nenhum ({dir})");
    }
    let names: Vec<String> = list
        .iter()
        .map(|m| match m.state {
            ModState::Running => m.id.clone(),
            _ => format!("{} ({})", m.id, m.state.label()),
        })
        .collect();
    format!("{} ({dir})", names.join(" · "))
}

/// `9.5` → `09:30`.
fn human_hour(hour: f32) -> String {
    let minutes = (hour.rem_euclid(24.0) * 60.0).round() as u32 % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

fn yes_no(v: bool) -> &'static str {
    if v { "sim" } else { "não" }
}

fn human_interval(secs: u64) -> String {
    match secs {
        s if s % 3600 == 0 => format!("{} h", s / 3600),
        s if s % 60 == 0 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}
