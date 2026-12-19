//! `arcantia-bot`: conecta N jogadores falsos que andam ao redor de um ponto.
//!
//! Movimento (`--pattern`): `circle` (círculo), `wander` (passeio com curvas suaves e mudanças de
//! ritmo), `stopgo` (corre, para, vira) ou `idle` (parado). Os estados saem a `--rate` Hz (30, como o mod) e
//! `--loss` descarta uma fração deles (perda simulada na subida). A cada `--report-every`
//! segundos, um resumo do que os bots receberam: datagramas e bytes por segundo por bot, maior
//! datagrama, intervalo entre snapshots e o jitter dele (p95/p99 do desvio), e mensagens de
//! controle por segundo por bot, com as variantes mais comuns.
//!
//! Cada bot usa o fluxo real: cadastro (se preciso) → login → criação de personagem (se
//! preciso) → jogo. As contas se chamam `Bot 1`, `Bot 2`... e usam `--password`.
//!
//! Com `--spell <id>`, cada bot lança esse feitiço (de `content/`) a cada `--cast-every`
//! segundos na criatura atacável mais perto que conhece (ou em si mesmo, se for de cura) e
//! reaparece sozinho quando é derrotado: bom para testar combate e IA sem o jogo. Com `--pvp`, o
//! alvo passa a ser o jogador mais perto. Com `--chat-every <s>`, cada bot fala no chat global.
//!
//! ```text
//! cargo run -p arcantia-bot -- --address 127.0.0.1:7777 --count 3
//! cargo run -p arcantia-bot -- --count 5 --center 8000,-15000,300 --spell rajada_explosiva
//! cargo run -p arcantia-bot -- --count 200 --pattern wander --loss 0.02 --report-every 10
//! ```

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use arcantia_net::accounts::request;
use arcantia_net::{CertVerification, ClientSession};
use arcantia_protocol::accounts::{
    AccountAction, AccountError, AccountResponse, CharacterCreation, Credentials, Registration,
};
use arcantia_protocol::{
    Actor, AvatarPreset, AvatarSlot, CharacterLook, ClientMessage, EntityId, Gender, Hello, House,
    MovementMode, PROTOCOL_VERSION, PlayerId, PlayerState, Rot3, ServerDatagram, ServerMessage,
    SpellKind, Target, Vec3,
};
use clap::Parser;
use tracing::{debug, info, warn};

#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Endereço do jogo (`host[:porta]`). O portal de contas atende em TCP na mesma porta do
    /// jogo; a porta seguinte é só a reserva (usada se a do jogo não abrir em TCP).
    #[arg(long, default_value = "127.0.0.1:7777")]
    address: String,
    /// Fingerprint do servidor. Sem ele, confia no primeiro certificado (TOFU) e o exibe.
    #[arg(long)]
    fingerprint: Option<String>,
    #[arg(long, default_value_t = 1)]
    count: u32,
    /// Centro do círculo (x,y,z em cm). Use a posição do seu personagem para vê-los no jogo.
    #[arg(long, value_delimiter = ',', default_value = "0,0,0")]
    center: Vec<f32>,
    #[arg(long, default_value_t = 500.0)]
    radius: f32,
    /// Senha das contas dos bots.
    #[arg(long, default_value = "senha-dos-bots-123")]
    password: String,
    /// Código de convite, se o servidor exigir.
    #[arg(long)]
    invite_code: Option<String>,
    /// Feitiço (id do `content/`) que os bots lançam na criatura mais perto.
    #[arg(long)]
    spell: Option<String>,
    /// Intervalo entre lançamentos (s).
    #[arg(long, default_value_t = 2.0)]
    cast_every: f32,
    /// Ataca o jogador mais perto em vez das criaturas (exige `pvp_mode` que permita).
    #[arg(long)]
    pvp: bool,
    /// Envia uma mensagem no chat global a cada N segundos (0 = calado).
    #[arg(long, default_value_t = 0.0)]
    chat_every: f32,
    /// Movimento: `circle`, `wander`, `stopgo` ou `idle` (parado no lugar onde entrou).
    #[arg(long, value_enum, default_value_t = Pattern::Circle)]
    pattern: Pattern,
    /// Estados enviados por segundo (o mod manda 30).
    #[arg(long, default_value_t = 30.0)]
    rate: f32,
    /// Fração dos estados descartada antes de sair (perda simulada, 0 a 1).
    #[arg(long, default_value_t = 0.0)]
    loss: f32,
    /// Intervalo (s) do resumo do que foi recebido (0 = sem resumo).
    #[arg(long, default_value_t = 10.0)]
    report_every: f32,
    /// Intervalo (ms) entre as entradas dos bots (não sobrecarregar o portal de contas).
    #[arg(long, default_value_t = 20)]
    join_spacing_ms: u64,
    /// Arquivo onde guardar os tokens de sessão (`nome<TAB>token` por linha) para a próxima
    /// rodada contra o mesmo servidor entrar sem login: o portal limita as tentativas por IP
    /// (100/min no loopback) e centenas de bots levariam minutos só para entrar.
    #[arg(long)]
    tokens: Option<std::path::PathBuf>,
}

/// Tokens de sessão guardados entre rodadas (ver `--tokens`).
#[derive(Debug, Default)]
struct Tokens {
    path: Option<std::path::PathBuf>,
    known: Mutex<HashMap<String, String>>,
}

impl Tokens {
    fn load(path: Option<std::path::PathBuf>) -> Self {
        let known = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| {
                text.lines()
                    .filter_map(|line| line.split_once('\t'))
                    .map(|(name, token)| (name.to_owned(), token.to_owned()))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            path,
            known: Mutex::new(known),
        }
    }

    fn get(&self, name: &str) -> Option<String> {
        self.known.lock().ok()?.get(name).cloned()
    }

    fn save(&self, name: &str, token: &str) {
        let (Some(path), Ok(mut known)) = (&self.path, self.known.lock()) else {
            return;
        };
        known.insert(name.to_owned(), token.to_owned());
        let text: String = known.iter().map(|(n, t)| format!("{n}\t{t}\n")).collect();
        if let Err(e) = std::fs::write(path, text) {
            warn!(
                "não foi possível gravar os tokens em {}: {e}",
                path.display()
            );
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Pattern {
    Circle,
    Wander,
    Stopgo,
    Idle,
}

/// Comportamento de cada bot.
#[derive(Debug, Clone)]
struct Behavior {
    center: Vec3,
    radius: f32,
    phase: f32,
    spell: Option<String>,
    cast_every: Duration,
    pvp: bool,
    chat_every: Option<Duration>,
    pattern: Pattern,
    rate: f32,
    loss: f32,
    seed: u64,
}

/// O que os bots receberam desde o último resumo (somado entre todos).
#[derive(Debug, Default)]
struct Stats {
    datagrams: u64,
    bytes: u64,
    largest: usize,
    /// Estados de jogadores e de entidades recebidos.
    player_states: u64,
    entity_states: u64,
    /// Intervalos entre snapshots de jogadores (ms), para o jitter.
    gaps_ms: Vec<f32>,
    /// Bots conectados agora.
    online: u64,
    /// Mensagens do stream de controle, no total e por variante.
    messages: u64,
    kinds: HashMap<String, u64>,
    name: String,
}

impl Stats {
    /// Conta um datagrama recebido. `last_snapshot`: chegada do snapshot anterior deste bot
    /// (datagramas do mesmo tick, a menos de 5 ms, contam como um só).
    fn record(
        &mut self,
        len: usize,
        dg: &ServerDatagram,
        now: Instant,
        last_snapshot: &mut Option<Instant>,
    ) {
        self.datagrams += 1;
        self.bytes += len as u64;
        self.largest = self.largest.max(len);
        match dg {
            ServerDatagram::Snapshot(snap) => {
                self.player_states += snap.players.len() as u64;
                let gap = last_snapshot.map(|prev| now.duration_since(prev).as_secs_f32() * 1000.0);
                if gap.is_none_or(|g| g > 5.0) {
                    if let Some(g) = gap
                        && self.gaps_ms.len() < 200_000
                    {
                        self.gaps_ms.push(g);
                    }
                    *last_snapshot = Some(now);
                }
            }
            ServerDatagram::Entities(snap) => {
                self.entity_states += snap.entities.len() as u64;
            }
        }
    }

    /// Conta uma mensagem do stream de controle pela variante.
    fn message(&mut self, msg: &ServerMessage) {
        self.messages += 1;
        variant_name(msg, &mut self.name);
        match self.kinds.get_mut(self.name.as_str()) {
            Some(n) => *n += 1,
            None => {
                self.kinds.insert(self.name.clone(), 1);
            }
        }
    }

    fn report(&mut self, secs: f32) {
        let bots = self.online.max(1) as f32;
        let mut kinds: Vec<(&String, &u64)> = self.kinds.iter().collect();
        kinds.sort_by(|a, b| b.1.cmp(a.1));
        let common = kinds
            .iter()
            .take(4)
            .map(|(k, n)| format!("{k}={:.1}", **n as f32 / secs / bots))
            .collect::<Vec<_>>()
            .join(" ");
        let mut gaps = std::mem::take(&mut self.gaps_ms);
        let (mean, p95, p99) = if gaps.is_empty() {
            (0.0, 0.0, 0.0)
        } else {
            let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
            let mut dev: Vec<f32> = gaps.iter().map(|g| (g - mean).abs()).collect();
            dev.sort_by(f32::total_cmp);
            gaps.clear();
            let pick = |q: f32| dev[((dev.len() - 1) as f32 * q) as usize];
            (mean, pick(0.95), pick(0.99))
        };
        info!(
            bots = self.online,
            datagramas_por_s_por_bot = format!("{:.1}", self.datagrams as f32 / secs / bots),
            kb_por_s_por_bot = format!("{:.2}", self.bytes as f32 / 1024.0 / secs / bots),
            maior_datagrama = self.largest,
            estados_de_jogadores_por_s_por_bot =
                format!("{:.0}", self.player_states as f32 / secs / bots),
            estados_de_entidades_por_s_por_bot =
                format!("{:.0}", self.entity_states as f32 / secs / bots),
            intervalo_medio_ms = format!("{mean:.1}"),
            jitter_p95_ms = format!("{p95:.1}"),
            jitter_p99_ms = format!("{p99:.1}"),
            mensagens_por_s_por_bot = format!("{:.1}", self.messages as f32 / secs / bots),
            mensagens_mais_comuns = %common,
            "recebido"
        );
        let online = self.online;
        *self = Stats {
            online,
            gaps_ms: gaps,
            ..Stats::default()
        };
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // `RUST_LOG` muda o filtro (ex.: `debug` mostra cada evento recebido).
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,quinn=warn".into()),
        )
        .init();
    let args = Args::parse();
    let center = match args.center.as_slice() {
        [x, y, z] => Vec3::new(*x, *y, *z),
        _ => anyhow::bail!("--center precisa de 3 valores: x,y,z"),
    };

    // Descobre (TOFU) ou confere o fingerprint uma vez; todos os bots usam o mesmo.
    let first = CertVerification::pinned_or_first_use(args.fingerprint.as_deref());
    let status = request(&args.address, first, AccountAction::Status)
        .await
        .context("portal de contas inacessível")?;
    if args.fingerprint.is_none() {
        warn!(fingerprint = %status.fingerprint, "fingerprint não informado; confiando no primeiro uso");
    }
    let verification = CertVerification::Pinned(status.fingerprint.clone());

    let stats = Arc::new(Mutex::new(Stats::default()));
    if args.report_every > 0.0 {
        let stats = stats.clone();
        let every = Duration::from_secs_f32(args.report_every.max(1.0));
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(every);
            ticker.tick().await;
            loop {
                ticker.tick().await;
                if let Ok(mut s) = stats.lock() {
                    s.report(every.as_secs_f32());
                }
            }
        });
    }

    let tokens = Arc::new(Tokens::load(args.tokens.clone()));
    let mut tasks = Vec::new();
    for i in 0..args.count {
        if i > 0 && args.join_spacing_ms > 0 {
            tokio::time::sleep(Duration::from_millis(args.join_spacing_ms)).await;
        }
        let stats = stats.clone();
        let name = format!("Bot {}", i + 1);
        let address = args.address.clone();
        let verification = verification.clone();
        let password = args.password.clone();
        let invite = args.invite_code.clone();
        let tokens = tokens.clone();
        let behavior = Behavior {
            center,
            radius: args.radius,
            phase: i as f32 * std::f32::consts::TAU / args.count as f32,
            spell: args.spell.clone(),
            cast_every: Duration::from_secs_f32(args.cast_every.max(0.1)),
            pvp: args.pvp,
            chat_every: (args.chat_every > 0.0)
                .then(|| Duration::from_secs_f32(args.chat_every.max(0.1))),
            pattern: args.pattern,
            rate: args.rate.clamp(1.0, 120.0),
            loss: args.loss.clamp(0.0, 1.0),
            seed: u64::from(i) + 1,
        };
        tasks.push(tokio::spawn(async move {
            let result = async {
                let hello = |session_token| Hello {
                    protocol_version: PROTOCOL_VERSION,
                    client_version: format!("bot-{}", env!("CARGO_PKG_VERSION")),
                    session_token,
                };
                // Token da rodada anterior; se o servidor não o aceitar mais, login de novo.
                let cached = match tokens.get(&name) {
                    Some(token) => {
                        ClientSession::connect(&address, verification.clone(), hello(token))
                            .await
                            .inspect_err(|e| debug!(%name, "token guardado recusado: {e}"))
                            .ok()
                    }
                    None => None,
                };
                let session = match cached {
                    Some(session) => session,
                    None => {
                        let token =
                            account(&address, &verification, &name, &password, invite).await?;
                        tokens.save(&name, &token);
                        ClientSession::connect(&address, verification, hello(token)).await?
                    }
                };
                run_bot(session, &name, behavior, stats).await
            }
            .await;
            if let Err(e) = result {
                warn!("{name}: {e:#}");
            }
        }));
    }
    tokio::select! {
        _ = futures_join(tasks) => {}
        _ = tokio::signal::ctrl_c() => info!("encerrando bots"),
    }
    Ok(())
}

/// Cadastra (se preciso), faz login e cria o personagem (se preciso). Retorna o token.
async fn account(
    address: &str,
    verification: &CertVerification,
    name: &str,
    password: &str,
    invite_code: Option<String>,
) -> anyhow::Result<String> {
    let credentials = Credentials {
        username: name.into(),
        password: password.into(),
    };
    // O portal limita as tentativas por IP: espera a vez e tenta de novo.
    let accounts = async |action: AccountAction| -> anyhow::Result<AccountResponse> {
        loop {
            match request(address, verification.clone(), action.clone())
                .await?
                .response
            {
                AccountResponse::Error(AccountError::TooManyAttempts { retry_after_secs }) => {
                    debug!(%name, retry_after_secs, "portal de contas pediu para esperar");
                    tokio::time::sleep(Duration::from_secs(u64::from(retry_after_secs.max(1))))
                        .await;
                }
                other => return Ok(other),
            }
        }
    };
    match accounts(AccountAction::Register(Registration {
        credentials: credentials.clone(),
        invite_code,
    }))
    .await?
    {
        AccountResponse::Registered { .. } => info!(%name, "conta criada"),
        AccountResponse::Error(AccountError::UsernameTaken) => {}
        other => bail!("cadastro: {other:?}"),
    }
    let grant = match accounts(AccountAction::Login(credentials)).await? {
        AccountResponse::LoggedIn(g) => g,
        AccountResponse::Error(e) => bail!("login: {e}"),
        other => bail!("login: {other:?}"),
    };
    if grant.character.is_none() {
        let houses = [
            House::Gryffindor,
            House::Hufflepuff,
            House::Ravenclaw,
            House::Slytherin,
        ];
        let house = houses[name.len() % houses.len()];
        match accounts(AccountAction::CreateCharacter(CharacterCreation {
            session_token: grant.session_token.clone(),
            house,
            gender: body_of(name),
        }))
        .await?
        {
            AccountResponse::CharacterCreated(_) => info!(%name, ?house, "personagem criado"),
            other => bail!("criação de personagem: {other:?}"),
        }
    }
    Ok(grant.session_token)
}

async fn futures_join(tasks: Vec<tokio::task::JoinHandle<()>>) {
    for t in tasks {
        let _ = t.await;
    }
}

/// Metade dos bots usa cada corpo.
fn body_of(name: &str) -> Gender {
    match name.bytes().last() {
        Some(b) if b % 2 == 0 => Gender::Female,
        _ => Gender::Male,
    }
}

/// Visual como o criador do jogo devolve (nomes conferidos no jogo).
fn look_of(gender: Gender) -> CharacterLook {
    let presets: &[(AvatarSlot, &str)] = match gender {
        Gender::Female => &[
            (AvatarSlot::EyebrowColor, "EyebrowColorFemale001"),
            (AvatarSlot::EyebrowShape, "EyebrowFemale001"),
            (AvatarSlot::EyeColor, "EyeColorFemale009"),
            (AvatarSlot::HairColor, "HairColorFemale001"),
            (AvatarSlot::HairStyle, "HairFemale036"),
            (AvatarSlot::HeadStyle, "FaceFemale014"),
            (AvatarSlot::SkinColor, "SkinColorFemale013"),
        ],
        _ => &[
            (AvatarSlot::EyebrowColor, "EyebrowColorMale006"),
            (AvatarSlot::EyebrowShape, "EyebrowMale001"),
            (AvatarSlot::EyeColor, "EyeColorMale005"),
            (AvatarSlot::HairColor, "HairColorMale006"),
            (AvatarSlot::HairStyle, "HairMale010"),
            (AvatarSlot::HeadStyle, "FaceMale010"),
            (AvatarSlot::SkinColor, "SkinColorMale008"),
        ],
    };
    CharacterLook {
        presets: presets
            .iter()
            .map(|&(slot, name)| AvatarPreset {
                slot,
                name: name.into(),
            })
            .collect(),
    }
}

/// O mais perto de `from`.
fn nearest(positions: &HashMap<u32, Vec3>, from: Vec3) -> Option<u32> {
    positions
        .iter()
        .min_by(|a, b| a.1.distance(from).total_cmp(&b.1.distance(from)))
        .map(|(&id, _)| id)
}

/// Nome da variante (`Damaged`, `EntitiesSpawned`...) sem formatar o conteúdo: o `Debug` para
/// no primeiro caractere que não faz parte do nome.
fn variant_name(msg: &impl std::fmt::Debug, out: &mut String) {
    struct Name<'a>(&'a mut String);
    impl std::fmt::Write for Name<'_> {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            for c in s.chars() {
                if !(c.is_ascii_alphanumeric() || c == '_') {
                    return Err(std::fmt::Error);
                }
                self.0.push(c);
            }
            Ok(())
        }
    }
    out.clear();
    // O erro é o corte proposital depois do nome.
    let _ = std::fmt::write(&mut Name(out), format_args!("{msg:?}"));
}

async fn run_bot(
    session: ClientSession,
    nickname: &str,
    behavior: Behavior,
    stats: Arc<Mutex<Stats>>,
) -> anyhow::Result<()> {
    if let Ok(mut s) = stats.lock() {
        s.online += 1;
    }
    let result = play(session, nickname, behavior, &stats).await;
    if let Ok(mut s) = stats.lock() {
        s.online = s.online.saturating_sub(1);
    }
    result
}

/// Caminho de um bot: posição, velocidade (cm/s), yaw (graus) e modo de movimento.
#[derive(Debug, Clone)]
struct Walker {
    pattern: Pattern,
    center: Vec3,
    radius: f32,
    angle: f32,
    position: Vec3,
    heading: f32,
    turn: f32,
    speed: f32,
    elapsed: f32,
    rng: u64,
}

impl Walker {
    fn new(b: &Behavior) -> Self {
        let position = Vec3::new(
            b.center.x + b.radius * b.phase.cos(),
            b.center.y + b.radius * b.phase.sin(),
            b.center.z,
        );
        Self {
            pattern: b.pattern,
            center: b.center,
            radius: b.radius.max(1.0),
            angle: b.phase,
            position,
            heading: b.phase + std::f32::consts::FRAC_PI_2,
            turn: 0.0,
            speed: 300.0,
            elapsed: 0.0,
            rng: b.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        }
    }

    fn random(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Avança `dt` segundos e devolve (posição, velocidade, yaw em graus, modo).
    fn step(&mut self, dt: f32) -> (Vec3, Vec3, f32, MovementMode) {
        self.elapsed += dt;
        match self.pattern {
            Pattern::Circle => {
                let speed = 300.0;
                self.angle += speed / self.radius * dt;
                let (c, r, a) = (self.center, self.radius, self.angle);
                self.position = Vec3::new(c.x + r * a.cos(), c.y + r * a.sin(), c.z);
                let v = Vec3::new(-speed * a.sin(), speed * a.cos(), 0.0);
                (self.position, v, a.to_degrees() + 90.0, MovementMode::Jog)
            }
            Pattern::Wander => {
                // A cada ~2 s sorteia curva e ritmo; longe demais do centro, volta.
                if self.random() < dt / 2.0 {
                    self.turn = (self.random() - 0.5) * 2.0;
                    self.speed = 150.0 + self.random() * 500.0;
                }
                let (dx, dy) = (
                    self.center.x - self.position.x,
                    self.center.y - self.position.y,
                );
                if dx.hypot(dy) > self.radius {
                    let home = dy.atan2(dx);
                    let delta = (home - self.heading + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI;
                    self.turn = delta.clamp(-1.5, 1.5);
                }
                self.heading += self.turn * dt;
                self.walk(dt)
            }
            Pattern::Idle => (
                self.position,
                Vec3::ZERO,
                self.heading.to_degrees(),
                MovementMode::Idle,
            ),
            Pattern::Stopgo => {
                // Corre 1,2 s, para 0,6 s e vira 90°.
                let phase = self.elapsed % 1.8;
                if phase < 1.2 {
                    self.speed = 550.0;
                    let v = self.walk(dt);
                    if self.elapsed % 1.8 + dt >= 1.2 {
                        self.heading += std::f32::consts::FRAC_PI_2;
                    }
                    v
                } else {
                    (
                        self.position,
                        Vec3::ZERO,
                        self.heading.to_degrees(),
                        MovementMode::Idle,
                    )
                }
            }
        }
    }

    fn walk(&mut self, dt: f32) -> (Vec3, Vec3, f32, MovementMode) {
        let v = Vec3::new(
            self.speed * self.heading.cos(),
            self.speed * self.heading.sin(),
            0.0,
        );
        self.position = Vec3::new(
            self.position.x + v.x * dt,
            self.position.y + v.y * dt,
            self.position.z,
        );
        let mode = if self.speed > 450.0 {
            MovementMode::Sprint
        } else if self.speed > 250.0 {
            MovementMode::Jog
        } else {
            MovementMode::Walk
        };
        (self.position, v, self.heading.to_degrees(), mode)
    }
}

async fn play(
    session: ClientSession,
    nickname: &str,
    behavior: Behavior,
    stats: &Mutex<Stats>,
) -> anyhow::Result<()> {
    let me = session.welcome.player_id;
    info!(
        %nickname,
        player_id = me,
        level = session.welcome.level,
        experiencia = session.welcome.experience,
        rates = %session.welcome.rules.rates_label(),
        vitals = ?session.welcome.vitals,
        hora = session.welcome.world_time.hour,
        clima = session.welcome.world_time.weather.label(),
        "conectado"
    );
    if let Some(spell) = &behavior.spell
        && !session.welcome.spells.iter().any(|s| &s.id == spell)
    {
        warn!(%nickname, %spell, "o servidor não tem este feitiço; os lançamentos serão recusados");
    }
    let heal = behavior.spell.as_ref().is_some_and(|id| {
        session
            .welcome
            .spells
            .iter()
            .any(|s| &s.id == id && s.kind == SpellKind::Heal)
    });

    let ClientSession {
        connection,
        control,
        ..
    } = session;
    let (mut send, recv) = control.split();
    let gender = body_of(nickname);
    let look = look_of(gender);
    send.send(&ClientMessage::SubmitLook { gender, look })
        .await?;
    let mut messages = recv.spawn_reader::<ServerMessage>();
    let period = Duration::from_secs_f32(1.0 / behavior.rate);
    let mut ticker = tokio::time::interval(period);
    let mut caster = tokio::time::interval(behavior.cast_every);
    let mut walker = Walker::new(&behavior);
    let mut seq = 0u32;
    let mut position = walker.position;
    let mut last_snapshot: Option<Instant> = None;
    // Criaturas atacáveis conhecidas (id → posição).
    let mut targets: HashMap<EntityId, Vec3> = HashMap::new();
    // Outros jogadores por perto (posição do último snapshot).
    let mut players: HashMap<PlayerId, Vec3> = HashMap::new();
    let mut dead = false;
    let mut talker =
        tokio::time::interval(behavior.chat_every.unwrap_or(Duration::from_secs(3600)));
    let mut said = 0u32;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if dead {
                    continue;
                }
                let (pos, velocity, yaw, movement) = walker.step(period.as_secs_f32());
                position = pos;
                seq += 1;
                if behavior.loss > 0.0 && walker.random() < behavior.loss {
                    continue;
                }
                let state = PlayerState {
                    seq,
                    position,
                    rotation: Rot3::new(0.0, yaw, 0.0),
                    velocity,
                    movement,
                    flags: 0,
                };
                arcantia_net::client::send_datagram(&connection, &arcantia_protocol::ClientDatagram::State(state))?;
            }
            _ = talker.tick(), if behavior.chat_every.is_some() => {
                said += 1;
                let text = format!("mensagem {said} de {nickname}");
                send.send(&ClientMessage::Chat { text }).await?;
            }
            _ = caster.tick(), if behavior.spell.is_some() && !dead => {
                let target = if heal {
                    Some(Target::Caster)
                } else if behavior.pvp {
                    nearest(&players, position).map(Target::Player)
                } else {
                    nearest(&targets, position).map(Target::Entity)
                };
                if let (Some(spell), Some(target)) = (behavior.spell.clone(), target) {
                    send.send(&ClientMessage::CastSpell { spell, target }).await?;
                }
            }
            msg = messages.recv() => match msg {
                Some(Ok(msg)) => {
                if let Ok(mut s) = stats.lock() {
                    s.message(&msg);
                }
                match msg {
                    ServerMessage::Chat { from, text } => info!(%nickname, from, %text, "chat"),
                    ServerMessage::ChatHistory(list) => {
                        info!(%nickname, mensagens = list.len(), ultima = ?list.last(), "histórico do chat");
                    }
                    ServerMessage::PlayerLeft { player_id } => {
                        players.remove(&player_id);
                    }
                    ServerMessage::Kicked { reason } => anyhow::bail!("removido: {reason}"),
                    ServerMessage::EntitiesSpawned(list) => {
                        for e in list.into_iter().filter(|e| e.attackable) {
                            targets.insert(e.entity, e.position);
                        }
                    }
                    ServerMessage::EntitiesDespawned(ids) => {
                        for id in ids {
                            targets.remove(&id);
                        }
                    }
                    ServerMessage::Died { actor, killer } => {
                        match actor {
                            Actor::Player(p) if p == me => {
                                info!(%nickname, ?killer, "derrotado; pedindo para reaparecer");
                                dead = true;
                                send.send(&ClientMessage::Respawn).await?;
                            }
                            Actor::Entity(id) => {
                                targets.remove(&id);
                            }
                            Actor::Player(_) => {}
                        }
                    }
                    ServerMessage::Respawned { player_id, vitals, .. } if player_id == me => {
                        info!(%nickname, ?vitals, "reapareceu");
                        dead = false;
                    }
                    ServerMessage::SpellRejected { spell, reason } => {
                        debug!(%nickname, %spell, %reason, "feitiço recusado");
                    }
                    ServerMessage::ExperienceGained { amount, total, level, reason } => {
                        info!(%nickname, amount, total, level, %reason, "experiência");
                    }
                    ServerMessage::ItemsReceived { items, gold, reason } => {
                        info!(%nickname, ?items, gold, %reason, "itens recebidos");
                    }
                    ServerMessage::Damaged(_)
                    | ServerMessage::VitalsChanged { .. }
                    | ServerMessage::SpellCast { .. }
                    | ServerMessage::Respawned { .. }
                    | ServerMessage::Inventory(_) => debug!(%nickname, ?msg, "evento"),
                    // Mapa, hora do dia, listas: muitas por bot; só no nível debug (com 500 bots o
                    // log em info viraria o gargalo do teste).
                    other => debug!(%nickname, ?other, "evento"),
                }
                }
                Some(Err(e)) => anyhow::bail!("controle: {e}"),
                None => anyhow::bail!("controle encerrado"),
            },
            dg = connection.read_datagram() => {
                let bytes = dg.context("conexão")?;
                let now = Instant::now();
                let dg = arcantia_protocol::codec::decode::<ServerDatagram>(&bytes)?;
                if let Ok(mut s) = stats.lock() {
                    s.record(bytes.len(), &dg, now, &mut last_snapshot);
                }
                match dg {
                    ServerDatagram::Entities(snap) => {
                        for st in snap.entities {
                            if let Some(pos) = targets.get_mut(&st.entity) {
                                *pos = st.position;
                            }
                        }
                    }
                    ServerDatagram::Snapshot(snap) => {
                        for p in snap.players {
                            players.insert(p.player_id, p.state.position);
                        }
                    }
                }
            }
        }
    }
}
