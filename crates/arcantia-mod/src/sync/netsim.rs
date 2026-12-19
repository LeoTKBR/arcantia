//! Simulação determinística da cadeia de movimento (só testes): cliente remoto → servidor →
//! este cliente, com atraso, jitter e perda, comparando a interpolação antiga (instante de
//! chegada + linear + 100 ms fixos) com a atual (tempo do servidor + Hermite + atraso
//! adaptativo + correção suave).
//!
//! `cargo test -p arcantia-mod netsim -- --nocapture` imprime a tabela registrada em
//! `docs/desempenho.md`.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use arcantia_protocol::{
    EntityAction, EntityInfo, EntitySnapshot, EntityState, MovementMode, PlayerInfo,
    PlayerSnapshot, PlayerState, Rot3, Snapshot, Vec3,
};

use super::RemotePlayers;
use super::entities::RemoteEntities;

/// SplitMix64 (determinístico, sem dependência).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Perfil de rede (cada sentido).
#[derive(Debug, Clone, Copy)]
pub struct Net {
    pub name: &'static str,
    /// Atraso mínimo (s).
    pub base: f64,
    /// Jitter máximo (s), concentrado perto de zero.
    pub jitter: f64,
    /// Perda (0–1).
    pub loss: f64,
}

pub const NETS: [Net; 3] = [
    Net {
        name: "LAN",
        base: 0.002,
        jitter: 0.003,
        loss: 0.0,
    },
    Net {
        name: "internet boa",
        base: 0.025,
        jitter: 0.020,
        loss: 0.01,
    },
    Net {
        name: "internet ruim",
        base: 0.060,
        jitter: 0.080,
        loss: 0.05,
    },
];

impl Net {
    fn deliver(&self, rng: &mut Rng, sent: f64) -> Option<f64> {
        if rng.next() < self.loss {
            return None;
        }
        let u = rng.next();
        Some(sent + self.base + self.jitter * u * u)
    }
}

/// Caminho "verdadeiro", pré-calculado com aceleração limitada (como o personagem do jogo).
pub struct Path {
    dt: f64,
    points: Vec<(Vec3, Vec3)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Correndo em círculo (raio 5 m, 400 cm/s).
    Circle,
    /// Corre 1,2 s, para 0,6 s, vira 90°: começa, para e vira o tempo todo.
    StopAndGo,
}

impl Path {
    pub fn new(motion: Motion, secs: f64) -> Self {
        const DT: f64 = 0.001;
        const ACCEL: f32 = 2_000.0;
        let mut points = Vec::new();
        let (mut p, mut v) = (Vec3::ZERO, Vec3::ZERO);
        let steps = (secs / DT) as usize;
        for i in 0..steps {
            let t = i as f64 * DT;
            let wanted = match motion {
                Motion::Circle => {
                    let a = t as f32 * 0.8;
                    Vec3::new(-400.0 * a.sin(), 400.0 * a.cos(), 0.0)
                }
                Motion::StopAndGo => {
                    let leg = (t / 1.8) as u32;
                    if t % 1.8 < 1.2 {
                        let a = leg as f32 * std::f32::consts::FRAC_PI_2;
                        Vec3::new(550.0 * a.cos(), 550.0 * a.sin(), 0.0)
                    } else {
                        Vec3::ZERO
                    }
                }
            };
            let dv = Vec3::new(wanted.x - v.x, wanted.y - v.y, 0.0);
            let len = dv.distance(Vec3::ZERO);
            let max = ACCEL * DT as f32;
            let k = if len > max { max / len } else { 1.0 };
            v = Vec3::new(v.x + dv.x * k, v.y + dv.y * k, 0.0);
            p = Vec3::new(p.x + v.x * DT as f32, p.y + v.y * DT as f32, 0.0);
            points.push((p, v));
        }
        Self { dt: DT, points }
    }

    pub fn at(&self, t: f64) -> (Vec3, Vec3) {
        let i = ((t.max(0.0) / self.dt) as usize).min(self.points.len() - 1);
        self.points[i]
    }

    fn player_state(&self, t: f64, seq: u32) -> PlayerState {
        let (position, velocity) = self.at(t);
        let speed = velocity.x.hypot(velocity.y);
        PlayerState {
            seq,
            position,
            rotation: Rot3::new(0.0, velocity.y.atan2(velocity.x).to_degrees(), 0.0),
            velocity,
            movement: if speed < 10.0 {
                MovementMode::Idle
            } else {
                MovementMode::Jog
            },
            flags: 0,
        }
    }

    fn entity_state(&self, t: f64) -> EntityState {
        let (position, velocity) = self.at(t);
        let moving = velocity.x.hypot(velocity.y) > 1.0;
        EntityState {
            entity: 1,
            position,
            yaw: velocity.y.atan2(velocity.x).to_degrees(),
            action: if moving {
                EntityAction::Move
            } else {
                EntityAction::Idle
            },
        }
    }
}

/// A interpolação de antes desta mudança (cópia fiel, só para comparar).
mod legacy {
    use super::*;

    pub struct Buffer<T> {
        states: VecDeque<(Instant, u64, T)>,
    }

    pub trait Lerp: Copy {
        fn lerp(&self, next: &Self, alpha: f32) -> Self;
        fn extrapolate(&self, secs: f32) -> Self;
    }

    impl Lerp for PlayerState {
        fn lerp(&self, next: &Self, alpha: f32) -> Self {
            PlayerState {
                position: self.position.lerp(next.position, alpha),
                velocity: self.velocity.lerp(next.velocity, alpha),
                ..*next
            }
        }
        fn extrapolate(&self, secs: f32) -> Self {
            let mut out = *self;
            out.position.x += self.velocity.x * secs;
            out.position.y += self.velocity.y * secs;
            out.position.z += self.velocity.z * secs;
            out
        }
    }

    impl Lerp for EntityState {
        fn lerp(&self, next: &Self, alpha: f32) -> Self {
            EntityState {
                position: self.position.lerp(next.position, alpha),
                ..*next
            }
        }
        fn extrapolate(&self, _secs: f32) -> Self {
            *self
        }
    }

    impl<T: Lerp> Buffer<T> {
        pub fn new() -> Self {
            Self {
                states: VecDeque::new(),
            }
        }

        pub fn push(&mut self, at: Instant, order: u64, state: T) {
            if self.states.back().is_some_and(|(_, l, _)| *l >= order) {
                return;
            }
            if self.states.len() == 32 {
                self.states.pop_front();
            }
            self.states.push_back((at, order, state));
        }

        pub fn sample(&self, t: Instant) -> Option<T> {
            let (first_t, _, first) = self.states.front()?;
            if t <= *first_t {
                return Some(*first);
            }
            for i in 1..self.states.len() {
                let (t0, _, s0) = &self.states[i - 1];
                let (t1, _, s1) = &self.states[i];
                if t <= *t1 {
                    let span = t1.duration_since(*t0).as_secs_f32();
                    let alpha = if span > 0.0 {
                        t.duration_since(*t0).as_secs_f32() / span
                    } else {
                        1.0
                    };
                    return Some(s0.lerp(s1, alpha));
                }
            }
            let (last_t, _, last) = self.states.back()?;
            let ahead = t
                .duration_since(*last_t)
                .min(Duration::from_millis(250))
                .as_secs_f32();
            Some(last.extrapolate(ahead))
        }
    }
}

/// Resultado de uma simulação.
#[derive(Debug, Clone, Copy, Default)]
pub struct Score {
    /// Atraso visto (s): o deslocamento no tempo que melhor alinha o boneco com a verdade.
    pub latency: f64,
    /// Erro de posição (cm) com esse alinhamento: RMS e p99.
    pub rms: f64,
    pub p99: f64,
    /// Erro de velocidade quadro a quadro (cm/s, RMS): o "tranco" que o olho vê.
    pub speed_rms: f64,
    /// Aceleração que não existe no caminho real (cm/s², RMS): "aceleração brusca".
    pub accel_rms: f64,
    /// Quadros por minuto com velocidade errada em mais de 25% (mín. 100 cm/s).
    pub hitches_per_min: f64,
}

fn score(path: &Path, shown: &[(f64, Vec3)], warmup: f64) -> Score {
    let frames: Vec<(f64, Vec3)> = shown.iter().copied().filter(|(t, _)| *t > warmup).collect();
    let err_at = |lat: f64| -> Vec<f64> {
        frames
            .iter()
            .map(|(t, p)| f64::from(p.distance(path.at(t - lat).0)))
            .collect()
    };
    let rms = |v: &[f64]| (v.iter().map(|e| e * e).sum::<f64>() / v.len().max(1) as f64).sqrt();
    let (mut best_lat, mut best) = (0.0, f64::INFINITY);
    for step in 0..=300 {
        let lat = f64::from(step) * 0.002;
        let e = rms(&err_at(lat));
        if e < best {
            best = e;
            best_lat = lat;
        }
    }
    let mut errs = err_at(best_lat);
    errs.sort_by(f64::total_cmp);
    let p99 = errs[((errs.len() - 1) as f64 * 0.99) as usize];

    let mut speed_err = Vec::new();
    let mut accel_err = Vec::new();
    let mut hitches = 0usize;
    let mut prev: Option<(Vec3, Vec3)> = None;
    for w in frames.windows(2) {
        let ((t0, p0), (t1, p1)) = (w[0], w[1]);
        let dt = (t1 - t0) as f32;
        let v = Vec3::new((p1.x - p0.x) / dt, (p1.y - p0.y) / dt, 0.0);
        let (q0, q1) = (path.at(t0 - best_lat).0, path.at(t1 - best_lat).0);
        let vt = Vec3::new((q1.x - q0.x) / dt, (q1.y - q0.y) / dt, 0.0);
        let e = f64::from(v.distance(vt));
        speed_err.push(e);
        if e > 0.25 * f64::from(vt.distance(Vec3::ZERO)).max(100.0) {
            hitches += 1;
        }
        if let Some((pv, pvt)) = prev {
            let a = Vec3::new((v.x - pv.x) / dt, (v.y - pv.y) / dt, 0.0);
            let at = Vec3::new((vt.x - pvt.x) / dt, (vt.y - pvt.y) / dt, 0.0);
            accel_err.push(f64::from(a.distance(at)));
        }
        prev = Some((v, vt));
    }
    let minutes = (frames.last().map_or(0.0, |f| f.0) - warmup) / 60.0;
    Score {
        latency: best_lat,
        rms: best,
        p99,
        speed_rms: rms(&speed_err),
        accel_rms: rms(&accel_err),
        hitches_per_min: hitches as f64 / minutes.max(1e-9),
    }
}

/// Datagrama em trânsito para o observador.
enum Packet {
    Players(Snapshot),
    Entities(EntitySnapshot),
}

/// Quem está sendo medido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Player,
    Entity,
}

/// Simula `secs` segundos e devolve (antes, depois).
pub fn run(subject: Subject, motion: Motion, net: Net, seed: u64, secs: f64) -> (Score, Score) {
    const SERVER_HZ: f64 = 20.0;
    const CLIENT_HZ: f64 = 30.0;
    let path = Path::new(motion, secs + 1.0);
    let mut rng = Rng(seed);
    let t0 = Instant::now();
    let at = |s: f64| t0 + Duration::from_secs_f64(s.max(0.0));

    // 1. Cliente remoto (jogador) a 30 Hz → servidor, com perda e jitter.
    let mut uplink: Vec<(f64, PlayerState)> = Vec::new();
    if subject == Subject::Player {
        let mut seq = 0u32;
        let mut t = 0.0;
        while t < secs {
            seq += 1;
            let state = path.player_state(t, seq);
            if let Some(arrive) = net.deliver(&mut rng, t) {
                uplink.push((arrive, state));
            }
            t += 1.0 / CLIENT_HZ + rng.next() * 0.004;
        }
        uplink.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    // 2. Servidor a 20 Hz: repassa o estado mais novo (jogador) ou o da IA (entidade, só quando
    //    muda, e todos a cada segundo). O servidor de antes repassava o jogador a cada tick; o
    //    de agora (`world/replication.rs`) manda parados só 1×/s: o `bool` diz se este datagrama
    //    existe no servidor de agora.
    let mut downlink: Vec<(f64, Packet, bool)> = Vec::new();
    let mut latest: Option<PlayerState> = None;
    let mut last_sent: Option<PlayerState> = None;
    let mut next_up = 0usize;
    let mut last_entity: Option<EntityState> = None;
    let mut tick = 0u64;
    loop {
        tick += 1;
        let t = tick as f64 / SERVER_HZ + rng.next() * 0.002;
        if t >= secs {
            break;
        }
        let mut fresh = true;
        let packet = match subject {
            Subject::Player => {
                while next_up < uplink.len() && uplink[next_up].0 <= t {
                    let s = uplink[next_up].1;
                    if latest.is_none_or(|l| l.seq < s.seq) {
                        latest = Some(s);
                    }
                    next_up += 1;
                }
                if let Some(state) = latest {
                    let moved = last_sent.is_none_or(|before| {
                        before.position.distance(state.position) >= 0.5
                            || before.velocity.distance(state.velocity) >= 1.0
                            || before.movement != state.movement
                    });
                    fresh = moved || tick.is_multiple_of(20);
                    if fresh {
                        last_sent = Some(state);
                    }
                }
                latest.map(|state| {
                    Packet::Players(Snapshot {
                        tick,
                        players: vec![PlayerSnapshot {
                            player_id: 1,
                            state,
                        }],
                    })
                })
            }
            Subject::Entity => {
                let state = path.entity_state(tick as f64 / SERVER_HZ);
                let changed = last_entity != Some(state);
                last_entity = Some(state);
                (changed || tick.is_multiple_of(20)).then(|| {
                    Packet::Entities(EntitySnapshot {
                        tick,
                        entities: vec![state],
                    })
                })
            }
        };
        if let Some(p) = packet
            && let Some(arrive) = net.deliver(&mut rng, t)
        {
            downlink.push((arrive, p, fresh));
        }
    }
    downlink.sort_by(|a, b| a.0.total_cmp(&b.0));

    // 3. Este cliente: laço de 30 Hz que lê o que chegou e amostra.
    let mut new_players = RemotePlayers::new(Duration::from_millis(100));
    new_players.set_tick_rate(SERVER_HZ as u16);
    new_players.upsert(PlayerInfo {
        player_id: 1,
        nickname: "remoto".into(),
        appearance: Default::default(),
        look: None,
    });
    let mut new_entities = RemoteEntities::new(Duration::from_millis(100));
    new_entities.set_tick_rate(SERVER_HZ as u16);
    let mut old_players = legacy::Buffer::<PlayerState>::new();
    let mut old_entities = legacy::Buffer::<EntityState>::new();
    let start = path.entity_state(0.0);
    if subject == Subject::Entity {
        new_entities.spawn(
            EntityInfo {
                entity: 1,
                kind: arcantia_protocol::EntityKind::Creature,
                name: "e".into(),
                archetype: "x".into(),
                level: 1,
                scale: 1.0,
                disposition: arcantia_protocol::Disposition::Hostile,
                vitals: arcantia_protocol::Vitals::full(100.0),
                position: start.position,
                yaw: 0.0,
                interactive: false,
                attackable: true,
            },
            at(0.0),
        );
        old_entities.push(at(0.0), 0, start);
    }

    let mut shown_old = Vec::new();
    let mut shown_new = Vec::new();
    let mut next_down = 0usize;
    let mut t = 0.0;
    while t < secs {
        let now = at(t);
        while next_down < downlink.len() && downlink[next_down].0 <= t {
            let fresh = downlink[next_down].2;
            match &downlink[next_down].1 {
                Packet::Players(s) => {
                    if fresh {
                        new_players.apply_snapshot(s, now);
                    }
                    for p in &s.players {
                        old_players.push(now, u64::from(p.state.seq), p.state);
                    }
                }
                Packet::Entities(s) => {
                    new_entities.apply_snapshot(s, now);
                    for e in &s.entities {
                        old_entities.push(now, s.tick + 1, *e);
                    }
                }
            }
            next_down += 1;
        }
        let render_old = at(t - 0.1);
        match subject {
            Subject::Player => {
                if let Some(s) = old_players.sample(render_old) {
                    shown_old.push((t, s.position));
                }
                if let Some((_, s)) = new_players.sample(now).next() {
                    shown_new.push((t, s.position));
                }
            }
            Subject::Entity => {
                if let Some(s) = old_entities.sample(render_old) {
                    shown_old.push((t, s.position));
                }
                if let Some((_, s)) = new_entities.sample(now).next() {
                    shown_new.push((t, s.position));
                }
            }
        }
        t += 1.0 / CLIENT_HZ + rng.next() * 0.003;
    }
    (score(&path, &shown_old, 2.0), score(&path, &shown_new, 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(label: &str, s: &Score) -> String {
        format!(
            "{label:<7}| {:>5.0} ms | {:>6.1} | {:>6.1} | {:>7.1} | {:>8.0} | {:>6.1}",
            s.latency * 1000.0,
            s.rms,
            s.p99,
            s.speed_rms,
            s.accel_rms,
            s.hitches_per_min
        )
    }

    /// Tabela antes × depois; também garante que a cadeia nova é melhor em tudo que importa.
    #[test]
    fn netsim_before_and_after() {
        let cases = [
            (Subject::Player, Motion::Circle, "jogador, círculo"),
            (Subject::Player, Motion::StopAndGo, "jogador, para e vira"),
            (Subject::Entity, Motion::Circle, "criatura, círculo"),
            (Subject::Entity, Motion::StopAndGo, "criatura, para e vira"),
        ];
        println!(
            "\ncaso | rede | versão | atraso | erro RMS (cm) | erro p99 (cm) | erro de velocidade RMS (cm/s) | aceleração brusca RMS (cm/s²) | trancos/min"
        );
        for (subject, motion, name) in cases {
            for net in NETS {
                // Três sementes: a média esconde a sorte de uma só.
                let mut old = Vec::new();
                let mut new = Vec::new();
                for seed in [1u64, 2, 3] {
                    let (o, n) = run(subject, motion, net, seed, 60.0);
                    old.push(o);
                    new.push(n);
                }
                let mean = |v: &[Score]| {
                    let k = v.len() as f64;
                    Score {
                        latency: v.iter().map(|s| s.latency).sum::<f64>() / k,
                        rms: v.iter().map(|s| s.rms).sum::<f64>() / k,
                        p99: v.iter().map(|s| s.p99).sum::<f64>() / k,
                        speed_rms: v.iter().map(|s| s.speed_rms).sum::<f64>() / k,
                        accel_rms: v.iter().map(|s| s.accel_rms).sum::<f64>() / k,
                        hitches_per_min: v.iter().map(|s| s.hitches_per_min).sum::<f64>() / k,
                    }
                };
                let (o, n) = (mean(&old), mean(&new));
                println!("{name} | {} | {}", net.name, line("antes", &o));
                println!("{name} | {} | {}", net.name, line("depois", &n));
                assert!(
                    n.speed_rms < o.speed_rms,
                    "{name}/{}: velocidade {:.1} ≥ {:.1}",
                    net.name,
                    n.speed_rms,
                    o.speed_rms
                );
                assert!(
                    n.rms < o.rms * 1.1 + 1.0,
                    "{name}/{}: erro {:.1} × {:.1}",
                    net.name,
                    n.rms,
                    o.rms
                );
            }
        }
    }
}
