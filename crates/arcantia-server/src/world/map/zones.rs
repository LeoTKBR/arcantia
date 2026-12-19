//! Zonas do mapa: em qual o jogador está e quais regras valem lá. Puro e testado.
//!
//! - Forma no plano (a altura não conta): círculo (`radius`) ou retângulo (`size`) girado por `yaw`.
//! - Zonas sobrepostas: vence a de maior `priority`; empate = a que vem **depois** no mapa (as
//!   camadas posteriores sobrepõem as anteriores, como nas regras nativas).
//! - Zonas com `enabled = false` não existem no mundo.
//! - `pvp` troca o modo de combate do servidor dentro da zona; `safe` protege os **jogadores** de
//!   qualquer dano (de outros jogadores e de criaturas).

use arcantia_protocol::{PvpMode, Vec3, ZoneInfo};

use super::area::{AREA_CELL_CM, AreaIndex};
use crate::map::{ZoneDef, ZoneShape, to_vec};

/// `p` está dentro da zona (no plano)?
pub fn contains(z: &ZoneDef, p: Vec3) -> bool {
    let (dx, dy) = (p.x - z.center[0], p.y - z.center[1]);
    match z.shape {
        ZoneShape::Circle => dx * dx + dy * dy <= z.radius * z.radius,
        ZoneShape::Box => {
            // Leva o ponto para o sistema da caixa (gira por -yaw).
            let (sin, cos) = (-z.yaw).to_radians().sin_cos();
            let (lx, ly) = (dx * cos - dy * sin, dx * sin + dy * cos);
            lx.abs() <= z.size[0] / 2.0 && ly.abs() <= z.size[1] / 2.0
        }
    }
}

/// Raio do círculo que envolve a zona (para o índice).
pub fn bounding_radius(z: &ZoneDef) -> f32 {
    match z.shape {
        ZoneShape::Circle => z.radius,
        ZoneShape::Box => (z.size[0] / 2.0).hypot(z.size[1] / 2.0),
    }
}

pub fn info(z: &ZoneDef) -> ZoneInfo {
    ZoneInfo {
        id: z.id.clone(),
        name: z.name.clone(),
        pvp: z.pvp,
        safe: z.safe,
    }
}

/// Ordem de "quanto combate entre jogadores" um modo permite.
fn pvp_rank(mode: PvpMode) -> u8 {
    match mode {
        PvpMode::NoPvp => 0,
        PvpMode::Pvp => 1,
        PvpMode::PvpEnforced => 2,
    }
}

/// O mais restritivo de dois modos: um jogador fere outro só se os lugares dos dois permitem.
pub fn stricter(a: PvpMode, b: PvpMode) -> PvpMode {
    if pvp_rank(a) <= pvp_rank(b) { a } else { b }
}

/// Zonas ativas do mapa publicado.
#[derive(Debug, Clone, Default)]
pub struct Zones {
    defs: Vec<ZoneDef>,
    index: AreaIndex<usize>,
}

impl Zones {
    pub fn build(defs: &[ZoneDef]) -> Self {
        let defs: Vec<ZoneDef> = defs.iter().filter(|z| z.enabled).cloned().collect();
        let index = AreaIndex::build(
            defs.iter()
                .enumerate()
                .map(|(i, z)| (i, to_vec(z.center), bounding_radius(z))),
            AREA_CELL_CM,
        );
        Self { defs, index }
    }

    pub fn get(&self, idx: usize) -> Option<&ZoneDef> {
        self.defs.get(idx)
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// A zona que vale em `p` (maior prioridade; empate = a última do mapa).
    pub fn at(&self, p: Vec3) -> Option<usize> {
        let mut best: Option<usize> = None;
        self.index.candidates(p, |i| {
            let z = &self.defs[i];
            if !contains(z, p) {
                return;
            }
            let wins = best.is_none_or(|b| {
                let current = &self.defs[b];
                z.priority > current.priority || (z.priority == current.priority && i > b)
            });
            if wins {
                best = Some(i);
            }
        });
        best
    }

    /// Modo de combate e proteção em `p` (`server` = o modo do `server.toml`).
    pub fn rules_at(&self, p: Vec3, server: PvpMode) -> (PvpMode, bool) {
        match self.at(p).and_then(|i| self.get(i)) {
            Some(z) => (z.pvp.unwrap_or(server), z.safe),
            None => (server, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(id: &str, shape: ZoneShape, priority: i32) -> ZoneDef {
        ZoneDef {
            id: id.into(),
            name: id.into(),
            shape,
            center: [0.0; 3],
            radius: 1000.0,
            size: [4000.0, 1000.0],
            yaw: 0.0,
            pvp: None,
            safe: false,
            announce: true,
            respawn: None,
            priority,
            enabled: true,
        }
    }

    fn at(x: f32, y: f32) -> Vec3 {
        // A altura não conta.
        Vec3::new(x, y, 99_999.0)
    }

    #[test]
    fn box_turns_with_yaw() {
        let mut b = zone("caixa", ZoneShape::Box, 0);
        assert!(contains(&b, at(1900.0, 0.0)));
        assert!(!contains(&b, at(0.0, 1500.0)));
        b.yaw = 90.0;
        assert!(
            !contains(&b, at(1900.0, 0.0)),
            "girada, a largura fica em y"
        );
        assert!(contains(&b, at(0.0, 1900.0)));
        assert!(contains(&b, at(-400.0, -1900.0)));
        b.yaw = 45.0;
        assert!(
            contains(&b, at(1000.0, 1000.0)),
            "na diagonal do eixo comprido"
        );
        assert!(!contains(&b, at(1000.0, -1000.0)));
        assert!((bounding_radius(&b) - 2000.0f32.hypot(500.0)).abs() < 0.01);
    }

    #[test]
    fn highest_priority_wins_then_the_last_one() {
        let mut big = zone("grande", ZoneShape::Circle, 0);
        big.radius = 100_000.0;
        big.pvp = Some(PvpMode::PvpEnforced);
        let mut safe = zone("segura", ZoneShape::Circle, 5);
        safe.safe = true;
        let mut off = zone("desligada", ZoneShape::Circle, 99);
        off.enabled = false;
        let same = zone("mesma_prioridade", ZoneShape::Circle, 5);
        let zones = Zones::build(&[big.clone(), safe.clone(), off]);
        assert_eq!(zones.at(at(0.0, 0.0)), Some(1), "a segura tem prioridade");
        assert_eq!(zones.at(at(5000.0, 0.0)), Some(0));
        assert_eq!(zones.at(at(500_000.0, 0.0)), None);
        assert_eq!(
            zones.rules_at(at(0.0, 0.0), PvpMode::Pvp),
            (PvpMode::Pvp, true),
            "sem pvp próprio, vale o do servidor"
        );
        assert_eq!(
            zones.rules_at(at(5000.0, 0.0), PvpMode::NoPvp),
            (PvpMode::PvpEnforced, false)
        );

        let tie = Zones::build(&[big, safe, same]);
        assert_eq!(
            tie.get(tie.at(at(0.0, 0.0)).unwrap()).unwrap().id,
            "mesma_prioridade",
            "empate: vale a última"
        );
    }

    #[test]
    fn stricter_mode_wins() {
        assert_eq!(stricter(PvpMode::Pvp, PvpMode::NoPvp), PvpMode::NoPvp);
        assert_eq!(stricter(PvpMode::PvpEnforced, PvpMode::Pvp), PvpMode::Pvp);
    }
}
