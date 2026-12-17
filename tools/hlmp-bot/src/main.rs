//! `hlmp-bot`: conecta N jogadores falsos que andam em círculo ao redor de um ponto.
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
//! cargo run -p hlmp-bot -- --address 127.0.0.1:7777 --count 3
//! cargo run -p hlmp-bot -- --count 5 --center 8000,-15000,300 --spell rajada_explosiva
//! ```

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, bail};
use clap::Parser;
use hlmp_net::accounts::request;
use hlmp_net::{CertVerification, ClientSession};
use hlmp_protocol::accounts::{
    AccountAction, AccountError, AccountResponse, CharacterCreation, Credentials, Registration,
};
use hlmp_protocol::{
    Actor, AvatarPreset, AvatarSlot, CharacterLook, ClientMessage, EntityId, Gender, Hello, House,
    MovementMode, PROTOCOL_VERSION, PlayerId, PlayerState, Rot3, ServerDatagram, ServerMessage,
    SpellKind, Target, Vec3,
};
use tracing::{debug, info, warn};

#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Endereço do jogo (`host[:porta]`). O portal de contas é a porta seguinte (TCP).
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

    // Descobre (TOFU) ou confere o fingerprint uma vez; todos os bots usam o mesmo.
    let first = CertVerification::pinned_or_first_use(args.fingerprint.as_deref());
    let status = request(&args.address, first, AccountAction::Status)
        .await
        .context("portal de contas inacessível")?;
    if args.fingerprint.is_none() {
        warn!(fingerprint = %status.fingerprint, "fingerprint não informado; confiando no primeiro uso");
    }
    let verification = CertVerification::Pinned(status.fingerprint.clone());

    let mut tasks = Vec::new();
    for i in 0..args.count {
        let name = format!("Bot {}", i + 1);
        let address = args.address.clone();
        let verification = verification.clone();
        let password = args.password.clone();
        let invite = args.invite_code.clone();
        let behavior = Behavior {
            center,
            radius: args.radius,
            phase: i as f32 * std::f32::consts::TAU / args.count as f32,
            spell: args.spell.clone(),
            cast_every: Duration::from_secs_f32(args.cast_every.max(0.1)),
            pvp: args.pvp,
            chat_every: (args.chat_every > 0.0)
                .then(|| Duration::from_secs_f32(args.chat_every.max(0.1))),
        };
        tasks.push(tokio::spawn(async move {
            let result = async {
                let token = account(&address, &verification, &name, &password, invite).await?;
                let hello = Hello {
                    protocol_version: PROTOCOL_VERSION,
                    client_version: format!("bot-{}", env!("CARGO_PKG_VERSION")),
                    session_token: token,
                };
                run_bot(&address, verification, hello, &name, behavior).await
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
    let accounts = |action| request(address, verification.clone(), action);
    match accounts(AccountAction::Register(Registration {
        credentials: credentials.clone(),
        invite_code,
    }))
    .await?
    .response
    {
        AccountResponse::Registered { .. } => info!(%name, "conta criada"),
        AccountResponse::Error(AccountError::UsernameTaken) => {}
        other => bail!("cadastro: {other:?}"),
    }
    let grant = match accounts(AccountAction::Login(credentials)).await?.response {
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
        .response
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

async fn run_bot(
    address: &str,
    verification: CertVerification,
    hello: Hello,
    nickname: &str,
    behavior: Behavior,
) -> anyhow::Result<()> {
    let session = ClientSession::connect(address, verification, hello).await?;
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
    let mut ticker = tokio::time::interval(Duration::from_millis(50));
    let mut caster = tokio::time::interval(behavior.cast_every);
    let speed = 300.0; // cm/s
    let mut angle = behavior.phase;
    let mut seq = 0u32;
    let mut position = behavior.center;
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
                angle += speed / behavior.radius.max(1.0) * 0.05;
                seq += 1;
                let (c, r) = (behavior.center, behavior.radius);
                position = Vec3::new(c.x + r * angle.cos(), c.y + r * angle.sin(), c.z);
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
                Some(Ok(msg)) => match msg {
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
                    other => info!(%nickname, ?other, "evento"),
                },
                Some(Err(e)) => anyhow::bail!("controle: {e}"),
                None => anyhow::bail!("controle encerrado"),
            },
            dg = hlmp_net::client::recv_datagram::<ServerDatagram>(&connection) => match dg {
                Ok(ServerDatagram::Entities(snap)) => {
                    for st in snap.entities {
                        if let Some(pos) = targets.get_mut(&st.entity) {
                            *pos = st.position;
                        }
                    }
                }
                Ok(ServerDatagram::Snapshot(snap)) => {
                    for p in snap.players {
                        players.insert(p.player_id, p.state.position);
                    }
                }
                Err(e) => anyhow::bail!("conexão: {e}"),
            }
        }
    }
}
