//! Interpolação de estados remotos (jogadores e entidades).
//!
//! Genérico sobre [`Interpolate`]: o mesmo buffer serve ao `PlayerState` (datagrama
//! `Snapshot`) e ao `EntityState` (datagrama `Entities`).
//!
//! O tempo aqui é o **tempo do servidor** em segundos (tick × período), e não o instante de
//! chegada: assim o jitter da rede e o ritmo do laço do mod (30 Hz) não viram variação de
//! velocidade do boneco. Quem converte o relógio local para o do servidor é
//! [`super::playout::Playout`].
//!
//! - Entre dois estados: curva de Hermite cúbica. A tangente é a velocidade informada pelo
//!   remetente (jogadores) ou a diferença central entre vizinhos (entidades), limitada para a
//!   curva não passar do ponto quando a velocidade não bate com o deslocamento (parada, parede).
//! - Salto maior que [`TELEPORT_SPEED`] entre dois estados é teleporte: troca direto, sem
//!   "deslizar" pelo mapa.
//! - Depois do último estado: extrapola pela velocidade com amortecimento exponencial (não
//!   congela de repente) por até [`MAX_EXTRAPOLATION`].
//! - [`Track`] esconde o "pulo" quando chega um estado que contradiz a extrapolação: a diferença
//!   vira um desvio que some em [`CORRECTION_TIME`]; acima de [`SNAP_DISTANCE`], troca na hora.

use std::collections::VecDeque;

use arcantia_protocol::validate::MAX_PLAUSIBLE_SPEED;
use arcantia_protocol::{EntityAction, EntityState, MovementMode, PlayerState, Rot3, Vec3};

/// Quantos estados manter (a 20–30 Hz, ~1 s de histórico).
const CAPACITY: usize = 32;
/// Por quanto tempo (s) extrapolar além do último estado antes de parar de vez.
pub const MAX_EXTRAPOLATION: f32 = 0.25;
/// Constante de tempo (s) do amortecimento da extrapolação: o deslocamento extra tende a
/// `velocidade × EXTRAPOLATION_FADE` em vez de crescer sem limite.
pub const EXTRAPOLATION_FADE: f32 = 0.15;
/// Velocidade entre dois estados (cm/s) acima da qual o salto é teleporte (o mesmo limite que o
/// servidor aceita de um cliente).
pub const TELEPORT_SPEED: f32 = MAX_PLAUSIBLE_SPEED;
/// Correção (cm) a partir da qual o boneco troca de lugar na hora, sem suavizar.
pub const SNAP_DISTANCE: f32 = 500.0;
/// Constante de tempo (s) com que um desvio de correção some.
pub const CORRECTION_TIME: f32 = 0.1;
/// Folga da tangente: no máximo `TANGENT_SLACK ×` a velocidade média do trecho (+ 50 cm/s).
const TANGENT_SLACK: f32 = 1.5;
/// Intervalo (s) sem estados depois do qual o histórico não vale mais (o remetente saiu da área
/// de interesse e voltou): o estado novo recomeça o buffer em vez de virar um trecho longo.
/// Parados chegam 1×/s (ver `world/replication.rs` no servidor), então 3 s aguenta perdas.
pub const STALE_SECS: f64 = 3.0;

/// Estado que pode ser interpolado entre duas amostras.
pub trait Interpolate: Copy {
    fn position(&self) -> Vec3;
    fn set_position(&mut self, position: Vec3);
    /// Rotação horizontal (graus).
    fn yaw(&self) -> f32;
    fn set_yaw(&mut self, yaw: f32);
    /// Velocidade informada pelo remetente (cm/s). `None` = estimar pelos vizinhos.
    fn velocity(&self) -> Option<Vec3> {
        None
    }
    /// Campos discretos e rotação entre `self` (alpha = 0) e `next` (alpha = 1). A posição é
    /// calculada pelo buffer.
    fn blend(&self, next: &Self, alpha: f32) -> Self;
    /// Ainda em movimento (pode ser extrapolado e tem tangente).
    fn moving(&self) -> bool;
}

impl Interpolate for PlayerState {
    fn position(&self) -> Vec3 {
        self.position
    }

    fn set_position(&mut self, position: Vec3) {
        self.position = position;
    }

    fn yaw(&self) -> f32 {
        self.rotation.yaw
    }

    fn set_yaw(&mut self, yaw: f32) {
        self.rotation.yaw = yaw;
    }

    fn velocity(&self) -> Option<Vec3> {
        Some(if self.moving() {
            self.velocity
        } else {
            Vec3::ZERO
        })
    }

    fn blend(&self, next: &Self, alpha: f32) -> Self {
        PlayerState {
            position: self.position,
            rotation: self.rotation.lerp(next.rotation, alpha),
            velocity: self.velocity.lerp(next.velocity, alpha),
            // Estados discretos: troca na metade do intervalo.
            movement: if alpha < 0.5 {
                self.movement
            } else {
                next.movement
            },
            flags: if alpha < 0.5 { self.flags } else { next.flags },
            seq: next.seq,
        }
    }

    fn moving(&self) -> bool {
        self.movement != MovementMode::Idle
    }
}

impl Interpolate for EntityState {
    fn position(&self) -> Vec3 {
        self.position
    }

    fn set_position(&mut self, position: Vec3) {
        self.position = position;
    }

    fn yaw(&self) -> f32 {
        self.yaw
    }

    fn set_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
    }

    fn blend(&self, next: &Self, alpha: f32) -> Self {
        EntityState {
            entity: next.entity,
            position: self.position,
            yaw: lerp_angle(self.yaw, next.yaw, alpha),
            // A derrota aparece na hora (o golpe final não espera a interpolação).
            action: if alpha < 0.5 && next.action != EntityAction::Dead {
                self.action
            } else {
                next.action
            },
        }
    }

    fn moving(&self) -> bool {
        matches!(self.action, EntityAction::Move | EntityAction::Return)
    }
}

/// Diferença `b - a` pelo menor arco, em [-180, 180).
pub fn angle_delta(a: f32, b: f32) -> f32 {
    (b - a + 180.0).rem_euclid(360.0) - 180.0
}

fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    Rot3::new(0.0, a, 0.0).lerp(Rot3::new(0.0, b, 0.0), t).yaw
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn scale(a: Vec3, k: f32) -> Vec3 {
    Vec3::new(a.x * k, a.y * k, a.z * k)
}

fn length(a: Vec3) -> f32 {
    a.distance(Vec3::ZERO)
}

/// Limita o módulo de `v` a `max`.
fn clamp_length(v: Vec3, max: f32) -> Vec3 {
    let len = length(v);
    if len > max && len > 0.0 {
        scale(v, max / len)
    } else {
        v
    }
}

/// Estado amostrado e a velocidade da curva naquele ponto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample<T> {
    pub state: T,
    /// Derivada da posição (cm/s): boa para a animação de quem não informa velocidade.
    pub velocity: Vec3,
    /// O instante pedido está além do último estado recebido.
    pub extrapolated: bool,
}

/// Estados recebidos com o tempo do servidor (s) e um número de ordem (seq do cliente ou tick do
/// servidor). Estados fora de ordem são descartados.
#[derive(Debug, Clone)]
pub struct InterpBuffer<T> {
    states: VecDeque<(f64, u64, T)>,
}

impl<T> Default for InterpBuffer<T> {
    fn default() -> Self {
        Self {
            states: VecDeque::new(),
        }
    }
}

impl<T: Interpolate> InterpBuffer<T> {
    /// Adiciona um estado do instante `time` (tempo do servidor, s). Estados com ordem antiga (≤
    /// última) são descartados; um estado mais novo com tempo igual ou anterior substitui os do
    /// fim (ex.: o estado provisório de quando a entidade apareceu). Devolve se entrou.
    pub fn push(&mut self, time: f64, order: u64, state: T) -> bool {
        if !time.is_finite()
            || self
                .states
                .back()
                .is_some_and(|(_, last, _)| *last >= order)
        {
            return false;
        }
        if self
            .states
            .back()
            .is_some_and(|(t, _, _)| time - t > STALE_SECS)
        {
            self.states.clear();
        }
        while self.states.back().is_some_and(|(t, _, _)| *t >= time) {
            self.states.pop_back();
        }
        if self.states.len() == CAPACITY {
            self.states.pop_front();
        }
        self.states.push_back((time, order, state));
        true
    }

    /// O último estado, se parado, ainda valia em `time`: o servidor manda parados 1×/s e quem
    /// volta a andar chega depois de um intervalo longo. Sem isto, a curva até o primeiro estado
    /// em movimento duraria o intervalo inteiro (o boneco "desliza" antes de sair). Só vale para
    /// `time`/`order` entre o último estado e o que vai chegar; devolve se acrescentou.
    pub fn hold_rest(&mut self, time: f64, order: u64) -> bool {
        match self.states.back() {
            Some(&(t, o, last))
                if !last.moving() && time > t && time - t <= STALE_SECS && order > o =>
            {
                self.push(time, order, last)
            }
            _ => false,
        }
    }

    /// Esquece o histórico e passa a valer só `state` (teleporte, reconexão).
    pub fn reset_to(&mut self, time: f64, order: u64, state: T) {
        self.states.clear();
        self.states.push_back((time, order, state));
    }

    pub fn latest(&self) -> Option<&T> {
        self.states.back().map(|(_, _, s)| s)
    }

    /// Tempo e ordem do estado mais novo.
    pub fn latest_time(&self) -> Option<(f64, u64)> {
        self.states.back().map(|(t, o, _)| (*t, *o))
    }

    pub fn len(&self) -> usize {
        self.states.len()
    }

    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    /// `state` em `time` não continua o histórico: teleporte (velocidade impossível desde o
    /// último estado) ou intervalo maior que [`STALE_SECS`]. Quem mostra deve trocar na hora.
    pub fn breaks_continuity(&self, time: f64, state: &T) -> bool {
        let Some((t, _, last)) = self.states.back() else {
            return false;
        };
        let span = time - t;
        if span > STALE_SECS {
            return true;
        }
        span > 0.0
            && f64::from(last.position().distance(state.position())) / span
                > f64::from(TELEPORT_SPEED)
    }

    /// Tangente (cm/s) no estado `i`.
    fn tangent(&self, i: usize) -> Vec3 {
        let here = &self.states[i];
        if !here.2.moving() {
            return Vec3::ZERO;
        }
        let prev = i.checked_sub(1).map(|j| &self.states[j]);
        let next = self.states.get(i + 1);
        let chord = |(ta, _, a): &(f64, u64, T), (tb, _, b): &(f64, u64, T)| {
            let dt = (tb - ta) as f32;
            (dt > 0.0).then(|| scale(sub(b.position(), a.position()), 1.0 / dt))
        };
        let around = match (prev, next) {
            (Some(p), Some(n)) => chord(p, n),
            (Some(p), None) => chord(p, here),
            (None, Some(n)) => chord(here, n),
            (None, None) => None,
        };
        // Maior velocidade média dos trechos vizinhos: limite da tangente.
        let max = [
            prev.and_then(|p| chord(p, here)),
            next.and_then(|n| chord(here, n)),
        ]
        .into_iter()
        .flatten()
        .map(length)
        .reduce(f32::max);
        let raw = here.2.velocity().or(around).unwrap_or(Vec3::ZERO);
        match max {
            Some(max) => clamp_length(raw, max * TANGENT_SLACK + 50.0),
            None => raw,
        }
    }

    /// Estado em `t` (tempo do servidor): Hermite entre os vizinhos; antes do primeiro, o
    /// primeiro; depois do último, extrapolado.
    pub fn sample(&self, t: f64) -> Option<Sample<T>> {
        let (first_t, _, first) = self.states.front()?;
        if t <= *first_t {
            return Some(Sample {
                state: *first,
                velocity: Vec3::ZERO,
                extrapolated: false,
            });
        }
        // Os estados estão em ordem de tempo: busca binária pelo primeiro com tempo ≥ t.
        let i = self.states.partition_point(|(ts, _, _)| *ts < t);
        if i < self.states.len() {
            return Some(self.hermite(i - 1, i, t));
        }
        let last = self.states.len() - 1;
        let (last_t, _, state) = &self.states[last];
        let ahead = ((t - last_t) as f32).min(MAX_EXTRAPOLATION);
        let velocity = if state.moving() {
            self.tangent(last)
        } else {
            Vec3::ZERO
        };
        // ∫ v·e^(−s/τ) ds de 0 a `ahead`: anda menos a cada instante e para sozinho.
        let travel = EXTRAPOLATION_FADE * (1.0 - (-ahead / EXTRAPOLATION_FADE).exp());
        let mut out = *state;
        out.set_position(add(state.position(), scale(velocity, travel)));
        Some(Sample {
            state: out,
            velocity: scale(velocity, (-ahead / EXTRAPOLATION_FADE).exp()),
            extrapolated: true,
        })
    }

    fn hermite(&self, i0: usize, i1: usize, t: f64) -> Sample<T> {
        let (t0, _, s0) = &self.states[i0];
        let (t1, _, s1) = &self.states[i1];
        let span = (t1 - t0) as f32;
        let alpha = if span > 0.0 {
            (((t - t0) as f32) / span).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (p0, p1) = (s0.position(), s1.position());
        let mut out = s0.blend(s1, alpha);
        if span <= 0.0 || p0.distance(p1) / span > TELEPORT_SPEED {
            // Teleporte: o boneco aparece no destino assim que o trecho começa.
            let mut jumped = s1.blend(s1, 1.0);
            jumped.set_position(p1);
            return Sample {
                state: jumped,
                velocity: Vec3::ZERO,
                extrapolated: false,
            };
        }
        let (m0, m1) = (self.tangent(i0), self.tangent(i1));
        let (a, a2) = (alpha, alpha * alpha);
        let a3 = a2 * a;
        let h00 = 2.0 * a3 - 3.0 * a2 + 1.0;
        let h10 = a3 - 2.0 * a2 + a;
        let h01 = -2.0 * a3 + 3.0 * a2;
        let h11 = a3 - a2;
        let position = add(
            add(scale(p0, h00), scale(m0, h10 * span)),
            add(scale(p1, h01), scale(m1, h11 * span)),
        );
        // Derivada em relação ao tempo.
        let d00 = 6.0 * a2 - 6.0 * a;
        let d10 = 3.0 * a2 - 4.0 * a + 1.0;
        let d01 = -6.0 * a2 + 6.0 * a;
        let d11 = 3.0 * a2 - 2.0 * a;
        let velocity = add(
            add(scale(p0, d00 / span), scale(m0, d10)),
            add(scale(p1, d01 / span), scale(m1, d11)),
        );
        out.set_position(position);
        Sample {
            state: out,
            velocity,
            extrapolated: false,
        }
    }
}

/// Buffer + correção suave: o que o boneco mostra não pula quando chega um estado que contradiz
/// o que estava sendo extrapolado.
#[derive(Debug, Clone)]
pub struct Track<T> {
    buffer: InterpBuffer<T>,
    /// Desvio somado à posição amostrada (some com [`CORRECTION_TIME`]).
    offset: Vec3,
    yaw_offset: f32,
    /// Último instante amostrado (tempo do servidor), para o desvio sumir no ritmo certo.
    last: Option<f64>,
}

impl<T> Default for Track<T> {
    fn default() -> Self {
        Self {
            buffer: InterpBuffer::default(),
            offset: Vec3::ZERO,
            yaw_offset: 0.0,
            last: None,
        }
    }
}

impl<T: Interpolate> Track<T> {
    pub fn buffer(&self) -> &InterpBuffer<T> {
        &self.buffer
    }

    pub fn latest(&self) -> Option<&T> {
        self.buffer.latest()
    }

    /// Adiciona um estado. `render` = instante que está na tela agora (se já houver): a mudança
    /// que o estado novo causa nesse instante vira desvio suave (ou troca na hora, se grande).
    pub fn push(&mut self, time: f64, order: u64, state: T, render: Option<f64>) -> bool {
        // Teleporte ou volta depois de sumir: troca na hora (suavizar seria deslizar pelo mapa).
        let jump = self.buffer.breaks_continuity(time, &state);
        let before = render
            .filter(|_| !jump)
            .and_then(|r| self.buffer.sample(r).map(|s| (r, s.state)));
        if !self.buffer.push(time, order, state) {
            return false;
        }
        if jump {
            self.offset = Vec3::ZERO;
            self.yaw_offset = 0.0;
        }
        if let Some((r, before)) = before
            && let Some(after) = self.buffer.sample(r)
        {
            let shown = add(before.position(), self.offset);
            let offset = sub(shown, after.state.position());
            let yaw_offset = angle_delta(after.state.yaw(), before.yaw() + self.yaw_offset);
            if length(offset) > SNAP_DISTANCE {
                self.offset = Vec3::ZERO;
                self.yaw_offset = 0.0;
            } else {
                self.offset = offset;
                self.yaw_offset = yaw_offset;
            }
        }
        true
    }

    /// Ver [`InterpBuffer::hold_rest`]: chame antes de `push` quando o estado novo vem em
    /// movimento depois de um intervalo.
    pub fn hold_rest(&mut self, time: f64, order: u64) -> bool {
        self.buffer.hold_rest(time, order)
    }

    /// Troca na hora, sem suavizar nem lembrar o histórico (teleporte confirmado pelo servidor,
    /// reaparecimento). `time` = instante do servidor que está na tela (ou o do estado); os
    /// estados seguintes precisam de `order` maior.
    pub fn reset_to(&mut self, time: f64, order: u64, state: T) {
        self.buffer.reset_to(time, order, state);
        self.offset = Vec3::ZERO;
        self.yaw_offset = 0.0;
    }

    /// Estado a mostrar em `t` (tempo do servidor).
    pub fn sample(&mut self, t: f64) -> Option<Sample<T>> {
        let dt = self.last.map_or(0.0, |last| (t - last).max(0.0) as f32);
        self.last = Some(t);
        let decay = (-dt / CORRECTION_TIME).exp();
        self.offset = scale(self.offset, decay);
        self.yaw_offset *= decay;
        if length(self.offset) < 0.05 {
            self.offset = Vec3::ZERO;
        }
        let mut sample = self.buffer.sample(t)?;
        let p = sample.state.position();
        sample.state.set_position(add(p, self.offset));
        let yaw = sample.state.yaw();
        sample.state.set_yaw(yaw + self.yaw_offset);
        Some(sample)
    }
}

/// Converte o `seq` de um cliente remoto em tempo do servidor.
///
/// O servidor repassa, a cada tick, o estado mais novo de cada jogador: o tick de chegada atrasa
/// de 0 a 1 período do cliente em relação a quando o estado foi lido no jogo, e esse atraso
/// varia (os relógios de 30 Hz do cliente e 20 Hz do servidor "batem"). Um filtro alfa-beta em
/// `seq` → tempo devolve instantes regulares, que é o que o remetente de fato produziu.
#[derive(Debug, Clone, Default)]
pub struct SendClock {
    last: Option<(u32, f64)>,
    /// Período estimado entre dois `seq` (s).
    period: f64,
}

impl SendClock {
    /// Peso da medição na posição.
    const ALPHA: f64 = 0.1;
    /// Peso da medição no período.
    const BETA: f64 = 0.005;
    /// Erro (s) a partir do qual o filtro recomeça (cliente travou, servidor reiniciou...).
    const RESET: f64 = 0.25;
    /// Período inicial: o padrão do mod (30 Hz).
    const DEFAULT_PERIOD: f64 = 1.0 / 30.0;

    /// Período estimado entre dois envios do remetente (s).
    pub fn period(&self) -> f64 {
        if self.period > 0.0 {
            self.period
        } else {
            Self::DEFAULT_PERIOD
        }
    }

    /// Tempo do estado `seq`, visto pela primeira vez no tick de tempo `measured`.
    pub fn stamp(&mut self, seq: u32, measured: f64) -> f64 {
        if self.period <= 0.0 {
            self.period = Self::DEFAULT_PERIOD;
        }
        let Some((last_seq, last_t)) = self.last else {
            self.last = Some((seq, measured));
            return measured;
        };
        let steps = f64::from(seq.wrapping_sub(last_seq).max(1));
        let predicted = last_t + self.period * steps;
        let error = measured - predicted;
        let t = if error.abs() > Self::RESET {
            measured
        } else {
            self.period += Self::BETA * error.clamp(-0.05, 0.05) / steps;
            self.period = self.period.clamp(1.0 / 125.0, 1.0 / 5.0);
            predicted + Self::ALPHA * error
        };
        // Nunca volta no tempo (o buffer descartaria).
        let t = t.max(last_t + 0.001);
        self.last = Some((seq, t));
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(seq: u32, x: f32, vx: f32) -> PlayerState {
        PlayerState {
            seq,
            position: Vec3::new(x, 0.0, 0.0),
            velocity: Vec3::new(vx, 0.0, 0.0),
            movement: if vx == 0.0 {
                MovementMode::Idle
            } else {
                MovementMode::Jog
            },
            ..Default::default()
        }
    }

    fn push(b: &mut InterpBuffer<PlayerState>, t: f64, s: PlayerState) {
        b.push(t, u64::from(s.seq), s);
    }

    #[test]
    fn interpolates_between_states_along_the_velocity() {
        let mut b = InterpBuffer::default();
        push(&mut b, 0.0, state(1, 0.0, 1000.0));
        push(&mut b, 0.1, state(2, 100.0, 1000.0));
        let mid = b.sample(0.05).unwrap();
        assert!((mid.state.position.x - 50.0).abs() < 0.01);
        assert!((mid.velocity.x - 1000.0).abs() < 1.0, "{:?}", mid.velocity);
    }

    #[test]
    fn a_stop_does_not_overshoot() {
        let mut b = InterpBuffer::default();
        // A velocidade informada diz 400 cm/s, mas o boneco quase não andou (parede).
        push(&mut b, 0.0, state(1, 0.0, 400.0));
        push(&mut b, 0.1, state(2, 2.0, 400.0));
        for i in 0..=10 {
            let x = b.sample(f64::from(i) * 0.01).unwrap().state.position.x;
            assert!((-0.5..=2.5 + 50.0 * 0.1).contains(&x), "x = {x}");
        }
    }

    #[test]
    fn ignores_out_of_order() {
        let mut b = InterpBuffer::default();
        push(&mut b, 0.0, state(5, 0.0, 0.0));
        push(&mut b, 0.0, state(4, 999.0, 0.0));
        assert_eq!(b.latest().unwrap().seq, 5);
        assert_eq!(b.len(), 1);
    }

    #[test]
    fn extrapolation_fades_and_is_capped() {
        let mut b = InterpBuffer::default();
        push(&mut b, 0.0, state(1, 0.0, 100.0)); // 100 cm/s
        let near = b.sample(0.05).unwrap().state.position.x;
        let far = b.sample(10.0).unwrap().state.position.x;
        let cap =
            100.0 * EXTRAPOLATION_FADE * (1.0 - (-MAX_EXTRAPOLATION / EXTRAPOLATION_FADE).exp());
        assert!(near > 3.0 && near < 5.0, "x = {near}");
        assert!((far - cap).abs() < 0.01, "x = {far}");
    }

    #[test]
    fn empty_buffer_has_no_sample() {
        assert!(InterpBuffer::<PlayerState>::default().sample(0.0).is_none());
    }

    #[test]
    fn capacity_is_bounded() {
        let mut b = InterpBuffer::default();
        for i in 0..100 {
            push(&mut b, f64::from(i) * 0.01, state(i + 1, 0.0, 0.0));
        }
        assert_eq!(b.len(), CAPACITY);
    }

    #[test]
    fn teleport_jumps_instead_of_sliding() {
        let mut b = InterpBuffer::default();
        push(&mut b, 0.0, state(1, 0.0, 0.0));
        push(&mut b, 0.05, state(2, 50_000.0, 0.0));
        assert_eq!(b.sample(0.01).unwrap().state.position.x, 50_000.0);
    }

    #[test]
    fn entity_yaw_takes_shortest_arc_and_idle_does_not_extrapolate() {
        let mut b = InterpBuffer::default();
        let e = |yaw: f32, x: f32, action| EntityState {
            entity: 7,
            position: Vec3::new(x, 0.0, 0.0),
            yaw,
            action,
        };
        b.push(0.0, 1, e(350.0, 0.0, EntityAction::Move));
        b.push(0.1, 2, e(10.0, 100.0, EntityAction::Idle));
        let mid = b.sample(0.05).unwrap();
        assert!(
            (mid.state.yaw - 360.0).abs() < 0.01 || mid.state.yaw.abs() < 0.01,
            "{}",
            mid.state.yaw
        );
        let after = b.sample(5.0).unwrap();
        assert!((after.state.position.x - 100.0).abs() < 0.01);
    }

    #[test]
    fn moving_entity_extrapolates_with_its_estimated_speed() {
        let mut b = InterpBuffer::default();
        let e = |x: f32| EntityState {
            entity: 1,
            position: Vec3::new(x, 0.0, 0.0),
            yaw: 0.0,
            action: EntityAction::Move,
        };
        b.push(0.0, 1, e(0.0));
        b.push(0.05, 2, e(20.0)); // 400 cm/s
        let s = b.sample(0.1).unwrap();
        assert!(s.extrapolated);
        assert!(s.state.position.x > 30.0 && s.state.position.x < 40.0);
    }

    #[test]
    fn death_is_applied_immediately() {
        let mut b = InterpBuffer::default();
        let e = |action| EntityState {
            entity: 1,
            position: Vec3::ZERO,
            yaw: 0.0,
            action,
        };
        b.push(0.0, 1, e(EntityAction::Attack));
        b.push(0.1, 2, e(EntityAction::Dead));
        let s = b.sample(0.01).unwrap();
        assert_eq!(s.state.action, EntityAction::Dead);
    }

    #[test]
    fn late_state_is_blended_in_and_a_far_one_snaps() {
        let mut track = Track::default();
        track.push(0.0, 1, state(1, 0.0, 400.0), None);
        // Extrapolando: em 0,1 s o boneco está ~34 cm à frente.
        let shown = track.sample(0.1).unwrap().state.position.x;
        // Chega a verdade: ele tinha parado em 0.
        track.push(0.05, 2, state(2, 0.0, 0.0), Some(0.1));
        let right_after = track.sample(0.1).unwrap().state.position.x;
        assert!(
            (right_after - shown).abs() < 0.01,
            "sem pulo: {right_after} × {shown}"
        );
        let later = track.sample(0.6).unwrap().state.position.x;
        assert!(later.abs() < 0.5, "o desvio some: {later}");

        // Correção enorme (servidor reposicionou): troca na hora.
        track.push(0.7, 3, state(3, 10_000.0, 0.0), Some(0.7));
        assert_eq!(track.sample(0.7).unwrap().state.position.x, 10_000.0);
        track.reset_to(1.0, 4, state(4, -5.0, 0.0));
        assert_eq!(track.sample(1.0).unwrap().state.position.x, -5.0);
    }

    #[test]
    fn short_teleport_and_return_after_absence_snap() {
        let mut track = Track::default();
        track.push(0.0, 1, state(1, 0.0, 0.0), None);
        track.push(0.05, 2, state(2, 0.0, 0.0), None);
        track.sample(0.06);
        // 4 m em 50 ms: menos que `SNAP_DISTANCE`, mas é teleporte (porta, viagem curta).
        track.push(0.1, 3, state(3, 400.0, 0.0), Some(0.06));
        assert_eq!(track.sample(0.07).unwrap().state.position.x, 400.0);
        // Sumiu da área de interesse por 10 s e voltou 2 m adiante: aparece lá, sem deslizar.
        track.push(10.1, 4, state(4, 600.0, 0.0), Some(10.0));
        assert_eq!(track.sample(10.0).unwrap().state.position.x, 600.0);
        assert_eq!(track.buffer().len(), 1, "o histórico antigo não vale mais");
    }

    #[test]
    fn send_clock_regularizes_beating_ticks() {
        // Cliente a 30 Hz, servidor a 20 Hz: o tick em que cada seq aparece é irregular.
        let mut clock = SendClock::default();
        let mut worst = 0.0f64;
        for seq in 1..600u32 {
            let sent = f64::from(seq) / 30.0;
            let tick = (sent / 0.05).ceil() * 0.05; // primeiro tick depois do envio
            let t = clock.stamp(seq, tick);
            if seq > 60 {
                // Depois de acomodar, o erro em relação ao ritmo real é pequeno e constante.
                worst = worst.max((t - sent - 0.025).abs());
            }
        }
        assert!(worst < 0.012, "erro {worst}");
    }
}
