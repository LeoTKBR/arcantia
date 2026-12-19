//! Teleportes por área, pontos de viagem rápida e a janela de graça depois de mudar o jogador de
//! lugar. Puro e testado; o mundo (`super`) decide quando consultar e avisa os clientes.
//!
//! **Janela de graça** ([`Grace`]): quando o servidor muda o jogador de lugar (teleporte do mapa,
//! viagem rápida, painel, mod, reaparecimento), a posição dele no servidor já passa a ser o destino.
//! Os datagramas que o cliente mandou antes de obedecer ainda chegam com a posição antiga e com
//! `seq` maior: até o cliente confirmar (um estado a até [`CONFIRM_CM`] do destino) ou até
//! [`GRACE_SECS`], estados longe do destino são **ignorados** — não puxam o jogador de volta, não
//! disparam outro teleporte e não geram correção nem expulsão. Vencida a janela sem confirmação, o
//! servidor volta a aceitar o que o cliente diz (o teleporte falhou no jogo, e o servidor não tem
//! como forçar).

use std::collections::HashMap;

use arcantia_protocol::{Vec3, WaypointInfo};

use super::area::{AREA_CELL_CM, AreaIndex};
use crate::map::{TeleportDef, WaypointDef, to_vec};

/// Tempo máximo (s) em que estados longe do destino são ignorados depois de um teleporte.
pub const GRACE_SECS: f64 = 5.0;
/// Distância (cm) do destino que conta como "o cliente já chegou".
pub const CONFIRM_CM: f32 = 1_500.0;

/// O servidor acabou de mudar o jogador de lugar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grace {
    pub destination: Vec3,
    pub until: f64,
}

/// O que fazer com um estado recebido durante a janela de graça.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraceCheck {
    /// Perto do destino: o cliente chegou; a janela acaba.
    Confirmed,
    /// Longe do destino e ainda na janela: estado de antes do teleporte, ignorado.
    Stale,
    /// A janela venceu: aceita o que vier.
    Expired,
}

impl Grace {
    pub fn new(destination: Vec3, now: f64) -> Self {
        Self {
            destination,
            until: now + GRACE_SECS,
        }
    }

    pub fn check(&self, position: Vec3, now: f64) -> GraceCheck {
        if position.distance(self.destination) <= CONFIRM_CM {
            GraceCheck::Confirmed
        } else if now < self.until {
            GraceCheck::Stale
        } else {
            GraceCheck::Expired
        }
    }
}

/// Teleportes ativos do mapa publicado (`enabled = false` não existe no mundo).
#[derive(Debug, Clone, Default)]
pub struct Teleports {
    defs: Vec<TeleportDef>,
    index: AreaIndex<usize>,
}

impl Teleports {
    pub fn build(defs: &[TeleportDef]) -> Self {
        let defs: Vec<TeleportDef> = defs.iter().filter(|t| t.enabled).cloned().collect();
        let index = AreaIndex::build(
            defs.iter()
                .enumerate()
                .map(|(i, t)| (i, to_vec(t.position), t.radius)),
            AREA_CELL_CM,
        );
        Self { defs, index }
    }

    pub fn get(&self, idx: usize) -> Option<&TeleportDef> {
        self.defs.get(idx)
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// O teleporte em cuja área (esfera de `radius`) está `p`; com vários, o de centro mais perto.
    pub fn at(&self, p: Vec3) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        self.index.candidates(p, |i| {
            let t = &self.defs[i];
            let d = p.distance(to_vec(t.position));
            if d <= t.radius && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, i));
            }
        });
        best.map(|(_, i)| i)
    }
}

/// Pontos de viagem rápida do mapa publicado.
#[derive(Debug, Clone, Default)]
pub struct Waypoints {
    /// Só os ativos, na ordem do mapa.
    defs: Vec<WaypointDef>,
    by_id: HashMap<String, usize>,
    /// Áreas de descoberta (`discover_radius`).
    index: AreaIndex<usize>,
}

impl Waypoints {
    pub fn build(defs: &[WaypointDef]) -> Self {
        let defs: Vec<WaypointDef> = defs.iter().filter(|w| w.enabled).cloned().collect();
        let by_id = defs
            .iter()
            .enumerate()
            .map(|(i, w)| (w.id.clone(), i))
            .collect();
        let index = AreaIndex::build(
            defs.iter()
                .enumerate()
                .filter(|(_, w)| !w.unlocked)
                .map(|(i, w)| (i, to_vec(w.position), w.discover_radius)),
            AREA_CELL_CM,
        );
        Self { defs, by_id, index }
    }

    pub fn get(&self, id: &str) -> Option<&WaypointDef> {
        self.by_id.get(id).and_then(|&i| self.defs.get(i))
    }

    /// Pode viajar para lá: ativo e (liberado para todos ou já descoberto).
    pub fn reachable(&self, id: &str, discovered: impl Fn(&str) -> bool) -> bool {
        self.get(id).is_some_and(|w| w.unlocked || discovered(id))
    }

    /// Pontos ainda não descobertos cuja área de descoberta contém `p`. A área é um círculo **no
    /// plano** (a altura não conta: quem passa voando por cima também descobre), e o índice já faz
    /// esse teste exato.
    pub fn discovered_at(&self, p: Vec3, known: impl Fn(&str) -> bool) -> Vec<&WaypointDef> {
        let mut out = Vec::new();
        self.index.candidates(p, |i| {
            let w = &self.defs[i];
            if !known(&w.id) {
                out.push(w);
            }
        });
        out
    }

    /// A lista que o jogador recebe ([`arcantia_protocol::ServerMessage::Waypoints`]).
    pub fn infos(&self, discovered: impl Fn(&str) -> bool) -> Vec<WaypointInfo> {
        self.defs
            .iter()
            .map(|w| WaypointInfo {
                id: w.id.clone(),
                name: w.name.clone(),
                position: to_vec(w.position),
                discovered: w.unlocked || discovered(&w.id),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teleport(id: &str, x: f32, radius: f32) -> TeleportDef {
        TeleportDef {
            id: id.into(),
            name: id.into(),
            position: [x, 0.0, 0.0],
            radius,
            destination: [0.0, 50_000.0, 0.0],
            destination_yaw: 0.0,
            level_required: 0,
            archetype: None,
            cooldown_secs: 3,
            enabled: true,
        }
    }

    fn waypoint(id: &str, x: f32, unlocked: bool) -> WaypointDef {
        WaypointDef {
            unlocked,
            ..WaypointDef::new(id, id, [x, 0.0, 0.0])
        }
    }

    #[test]
    fn grace_ignores_old_states_until_confirmed_or_expired() {
        let g = Grace::new(Vec3::new(10_000.0, 0.0, 0.0), 100.0);
        let old = Vec3::ZERO;
        assert_eq!(g.check(old, 101.0), GraceCheck::Stale);
        assert_eq!(
            g.check(Vec3::new(10_500.0, 0.0, 100.0), 101.0),
            GraceCheck::Confirmed
        );
        assert_eq!(g.check(old, 100.0 + GRACE_SECS), GraceCheck::Expired);
    }

    #[test]
    fn teleport_area_is_a_sphere_and_the_nearest_wins() {
        let mut off = teleport("desligado", 0.0, 500.0);
        off.enabled = false;
        let t = Teleports::build(&[teleport("a", 0.0, 150.0), teleport("b", 200.0, 150.0), off]);
        assert_eq!(t.at(Vec3::new(50.0, 0.0, 0.0)), Some(0));
        assert_eq!(t.at(Vec3::new(120.0, 0.0, 0.0)), Some(1), "mais perto de b");
        assert_eq!(t.at(Vec3::new(0.0, 0.0, 400.0)), None, "acima da área");
        assert_eq!(
            t.at(Vec3::new(-400.0, 0.0, 0.0)),
            None,
            "desligado não conta"
        );
    }

    #[test]
    fn waypoints_discover_by_distance_and_list_per_player() {
        let mut off = waypoint("desligado", 0.0, false);
        off.enabled = false;
        let w = Waypoints::build(&[
            waypoint("vila", 0.0, false),
            waypoint("torre", 10_000.0, true),
            off,
        ]);
        let none = |_: &str| false;
        let found: Vec<_> = w
            .discovered_at(Vec3::new(500.0, 0.0, 0.0), none)
            .iter()
            .map(|w| w.id.as_str())
            .collect();
        assert_eq!(found, ["vila"]);
        assert_eq!(
            w.discovered_at(Vec3::new(500.0, 0.0, 5_000.0), none).len(),
            1,
            "no plano: a altura não conta"
        );
        assert!(w.discovered_at(Vec3::new(900.0, 0.0, 0.0), none).is_empty());
        assert!(
            w.discovered_at(Vec3::new(500.0, 0.0, 0.0), |id| id == "vila")
                .is_empty()
        );
        assert!(
            w.discovered_at(Vec3::new(10_000.0, 0.0, 0.0), none)
                .is_empty(),
            "liberado não precisa descobrir"
        );
        assert!(w.reachable("torre", none));
        assert!(!w.reachable("vila", none));
        assert!(w.reachable("vila", |id| id == "vila"));
        assert!(!w.reachable("desligado", |_| true));
        let list = w.infos(|id| id == "vila");
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|i| i.discovered));
    }

    /// Origem (marcador e descoberta) e destino (chegada) são separados: descobrir continua no
    /// marcador, e a lista do jogador mostra o marcador, não a chegada.
    #[test]
    fn waypoint_arrival_is_separate_from_the_marker() {
        let mut vila = waypoint("vila", 0.0, false);
        vila.yaw = 10.0;
        vila.arrival = Some([0.0, 2_000.0, 50.0]);
        let w = Waypoints::build(&[vila]);
        let none = |_: &str| false;
        assert_eq!(w.discovered_at(Vec3::new(500.0, 0.0, 0.0), none).len(), 1);
        assert!(
            w.discovered_at(Vec3::new(0.0, 2_000.0, 0.0), none)
                .is_empty(),
            "a chegada não descobre"
        );
        let def = w.get("vila").unwrap();
        assert_eq!(def.arrival_point(), ([0.0, 2_000.0, 50.0], 10.0));
        assert_eq!(w.infos(none)[0].position, Vec3::ZERO);
    }
}
