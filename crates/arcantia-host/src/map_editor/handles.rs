//! Alças de edição no canvas: giro, raios, tamanho da caixa da zona, destino (teleporte e viagem
//! rápida) e ponto de renascer. Onde cada alça fica e o que arrastá-la faz com a entrada.
//!
//! Teleporte e viagem rápida seguem o modelo **origem → alcance → destino**: a origem é a própria
//! entrada (arrastar move), o alcance é a alça de raio e o destino é a alça [`Handle::Destination`]
//! (com o giro na chegada em [`Handle::DestinationYaw`]). A viagem rápida sem destino próprio chega
//! no marcador: a alça do destino fica ao lado dele, e arrastá-la cria o destino (`arrival`).

use arcantia_server::map::{MapFile, ZoneShape};

use super::doc::{self, Kind, Ref};
use super::select::{from_local, to_local};
use super::view::{self, along, snap, snap_angle, snap_point, yaw_towards};

/// Distância (px) da alça de giro até o centro.
pub const YAW_HANDLE_PX: f32 = 38.0;
/// Menor distância (px) de uma alça de raio até o centro, para dar para pegar raios pequenos.
pub const MIN_RADIUS_HANDLE_PX: f32 = 16.0;
/// Menor raio/tamanho que uma alça deixa (cm).
pub const MIN_SIZE: f32 = 10.0;
/// Distância (px) do marcador até a alça do destino de uma viagem rápida que ainda chega no próprio
/// marcador (fora do centro, para o arrasto do marcador continuar movendo a origem).
pub const ARRIVAL_HANDLE_PX: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    /// Giro da entrada (objetos, viagem, zona retangular, spawn, nascimento).
    Yaw,
    /// Raio: teleporte, zona circular, regra nativa, descoberta da viagem, espalhamento do spawn.
    Radius,
    /// Canto da zona retangular (tamanho).
    BoxCorner,
    /// Destino do teleporte ou da viagem rápida (`arrival`).
    Destination,
    /// Giro na chegada (teleporte, viagem rápida com destino próprio).
    DestinationYaw,
    /// Ponto de renascer da zona.
    Respawn,
}

impl Handle {
    pub fn label(self) -> &'static str {
        match self {
            Handle::Yaw => "girar",
            Handle::Radius => "raio",
            Handle::BoxCorner => "tamanho",
            Handle::Destination => "destino",
            Handle::DestinationYaw => "giro no destino",
            Handle::Respawn => "renascer",
        }
    }
}

/// Raio editável da entrada (cm), se ela tiver um.
pub fn radius(map: &MapFile, r: Ref) -> Option<f32> {
    let i = r.index;
    match r.kind {
        Kind::Teleport => map.teleport.get(i).map(|t| t.radius),
        Kind::Zone => map
            .zone
            .get(i)
            .filter(|z| z.shape == ZoneShape::Circle)
            .map(|z| z.radius),
        Kind::Native => map.native.get(i).map(|n| n.radius),
        Kind::Waypoint => map.waypoint.get(i).map(|w| w.discover_radius),
        Kind::Spawn => map.spawn.get(i).map(|s| s.radius),
        Kind::Object | Kind::PlayerSpawn => None,
    }
}

fn set_radius(map: &mut MapFile, r: Ref, value: f32) {
    let i = r.index;
    let slot = match r.kind {
        Kind::Teleport => map.teleport.get_mut(i).map(|t| &mut t.radius),
        Kind::Zone => map.zone.get_mut(i).map(|z| &mut z.radius),
        Kind::Native => map.native.get_mut(i).map(|n| &mut n.radius),
        Kind::Waypoint => map.waypoint.get_mut(i).map(|w| &mut w.discover_radius),
        Kind::Spawn => map.spawn.get_mut(i).map(|s| &mut s.radius),
        Kind::Object | Kind::PlayerSpawn => None,
    };
    if let Some(slot) = slot {
        *slot = value;
    }
}

/// Alças da entrada `r` e onde ficam (mundo), para o zoom `zoom` (px/cm).
pub fn handles(map: &MapFile, r: Ref, zoom: f32) -> Vec<(Handle, [f32; 2])> {
    let Some(p) = doc::position(map, r) else {
        return Vec::new();
    };
    let center = [p[0], p[1]];
    let px = |n: f32| n / zoom;
    let mut out = Vec::new();
    if let Some(yaw) = doc::yaw(map, r) {
        out.push((Handle::Yaw, along(center, yaw, px(YAW_HANDLE_PX))));
    }
    if let Some(radius) = radius(map, r) {
        let at = radius.max(px(MIN_RADIUS_HANDLE_PX));
        out.push((Handle::Radius, [center[0] + at, center[1]]));
    }
    match r.kind {
        Kind::Zone => {
            if let Some(z) = map.zone.get(r.index) {
                if z.shape == ZoneShape::Box {
                    let corner = [z.size[0] / 2.0, z.size[1] / 2.0];
                    out.push((Handle::BoxCorner, from_local(center, z.yaw, corner)));
                }
                if let Some(respawn) = z.respawn {
                    out.push((Handle::Respawn, [respawn[0], respawn[1]]));
                }
            }
        }
        Kind::Teleport => {
            if let Some(t) = map.teleport.get(r.index) {
                let dest = [t.destination[0], t.destination[1]];
                out.push((Handle::Destination, dest));
                out.push((
                    Handle::DestinationYaw,
                    along(dest, t.destination_yaw, px(YAW_HANDLE_PX)),
                ));
            }
        }
        Kind::Waypoint => {
            if let Some(w) = map.waypoint.get(r.index) {
                // Destino em cima do marcador (ou sem destino próprio): a alça fica ao lado, para
                // arrastar o marcador continuar movendo a origem.
                let beside = [center[0], center[1] - px(ARRIVAL_HANDLE_PX)];
                match w.arrival {
                    Some(a) => {
                        let dest = [a[0], a[1]];
                        let (_, yaw) = w.arrival_point();
                        let on_marker = view::distance2(dest, center) < px(ARRIVAL_HANDLE_PX / 2.0);
                        out.push((Handle::Destination, if on_marker { beside } else { dest }));
                        out.push((Handle::DestinationYaw, along(dest, yaw, px(YAW_HANDLE_PX))));
                    }
                    // Chega no marcador (o giro na chegada é o do marcador).
                    None => out.push((Handle::Destination, beside)),
                }
            }
        }
        _ => {}
    }
    out
}

/// Onde fica o destino no plano (o ponto de onde sai a alça de giro na chegada): destino do
/// teleporte, chegada da viagem rápida (o marcador, sem destino próprio) ou renascer da zona.
pub fn destination_anchor(map: &MapFile, r: Ref) -> Option<[f32; 2]> {
    doc::destination(map, r).map(|(p, _)| [p[0], p[1]])
}

/// Encaixes ao arrastar uma alça.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandleSnap {
    /// Passo da grade (cm; 0 = livre) para pontos, raios e tamanhos.
    pub grid: f32,
    /// Passo do giro (graus; 0 = livre).
    pub angle: f32,
}

/// Arrasta a alça `handle` da entrada `r` até o ponto `to` (mundo).
pub fn drag(map: &mut MapFile, r: Ref, handle: Handle, to: [f32; 2], snapping: HandleSnap) {
    let Some(p) = doc::position(map, r) else {
        return;
    };
    let center = [p[0], p[1]];
    let angle = |a: f32| {
        if snapping.angle > 0.0 {
            snap_angle(a, snapping.angle)
        } else {
            a
        }
    };
    match handle {
        Handle::Yaw => doc::set_yaw(map, r, angle(yaw_towards(center, to))),
        Handle::Radius => {
            let d = snap(view::distance2(center, to), snapping.grid).max(MIN_SIZE);
            set_radius(map, r, d);
        }
        Handle::BoxCorner => {
            if let Some(z) = map.zone.get_mut(r.index) {
                let local = to_local(center, z.yaw, to);
                z.size = [
                    snap(local[0].abs() * 2.0, snapping.grid).max(MIN_SIZE),
                    snap(local[1].abs() * 2.0, snapping.grid).max(MIN_SIZE),
                ];
            }
        }
        Handle::Destination => {
            // A altura fica a do destino (ou a do marcador, ao criar o destino da viagem rápida).
            if let Some((dest, _)) = doc::destination(map, r) {
                let p = snap_point([to[0], to[1], dest[2]], snapping.grid);
                doc::set_destination(map, r, p, None);
            }
        }
        Handle::DestinationYaw => {
            if let Some((dest, _)) = doc::destination(map, r) {
                let yaw = angle(yaw_towards([dest[0], dest[1]], to));
                doc::set_destination(map, r, dest, Some(yaw));
            }
        }
        Handle::Respawn => {
            if let Some(z) = map.zone.get_mut(r.index)
                && let Some(respawn) = &mut z.respawn
            {
                *respawn = snap_point([to[0], to[1], respawn[2]], snapping.grid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_editor::history::Document;
    use arcantia_server::map::{TeleportDef, WaypointDef, ZoneDef};

    #[test]
    fn dragging_handles_edits_the_right_fields() {
        let mut map = MapFile {
            teleport: vec![TeleportDef {
                id: "t".into(),
                name: String::new(),
                position: [0.0, 0.0, 0.0],
                radius: 150.0,
                destination: [1000.0, 0.0, 50.0],
                destination_yaw: 0.0,
                level_required: 0,
                archetype: None,
                cooldown_secs: 3,
                enabled: true,
            }],
            zone: vec![ZoneDef {
                id: "z".into(),
                name: "Z".into(),
                shape: ZoneShape::Box,
                center: [0.0; 3],
                radius: 0.0,
                size: [100.0, 100.0],
                yaw: 90.0,
                pvp: None,
                safe: false,
                announce: true,
                respawn: None,
                priority: 0,
                enabled: true,
            }],
            ..MapFile::default()
        };
        let t = Ref::new(Kind::Teleport, 0);
        let free = HandleSnap {
            grid: 0.0,
            angle: 0.0,
        };
        drag(&mut map, t, Handle::Radius, [0.0, 300.0], free);
        assert_eq!(map.teleport[0].radius, 300.0);
        drag(
            &mut map,
            t,
            Handle::Destination,
            [2049.0, -12.0],
            HandleSnap {
                grid: 100.0,
                angle: 15.0,
            },
        );
        assert_eq!(map.teleport[0].destination, [2000.0, 0.0, 50.0]);
        drag(
            &mut map,
            t,
            Handle::DestinationYaw,
            [2000.0, 500.0],
            HandleSnap {
                grid: 0.0,
                angle: 15.0,
            },
        );
        assert_eq!(map.teleport[0].destination_yaw, 90.0);

        // Caixa girada 90°: arrastar o canto para (x=200, y=600) dá 1200 × 400.
        let z = Ref::new(Kind::Zone, 0);
        drag(&mut map, z, Handle::BoxCorner, [200.0, 600.0], free);
        let size = map.zone[0].size;
        assert!(
            (size[0] - 1200.0).abs() < 0.1 && (size[1] - 400.0).abs() < 0.1,
            "{size:?}"
        );
        drag(&mut map, z, Handle::Yaw, [-10.0, 0.0], free);
        assert_eq!(map.zone[0].yaw, 180.0);
        let names: Vec<Handle> = handles(&map, z, 1.0).into_iter().map(|h| h.0).collect();
        assert_eq!(names, [Handle::Yaw, Handle::BoxCorner]);
    }

    /// A viagem rápida sem destino próprio mostra a alça do destino ao lado do marcador; arrastar
    /// cria o destino (`arrival`), o giro na chegada ganha alça e desfazer volta ao marcador.
    #[test]
    fn waypoint_destination_handle_creates_the_arrival_and_undo_removes_it() {
        let mut w = WaypointDef::new("fonte", "Fonte", [1_000.0, 2_000.0, 300.0]);
        w.yaw = 90.0;
        let map = MapFile {
            waypoint: vec![w],
            ..MapFile::default()
        };
        let mut doc = Document::new(map.clone(), "mundo.toml".into());
        let r = Ref::new(Kind::Waypoint, 0);
        let zoom = 0.5; // 1 px = 2 cm
        let found = handles(&doc.map, r, zoom);
        let dest = found
            .iter()
            .find(|h| h.0 == Handle::Destination)
            .map(|h| h.1)
            .unwrap();
        // Ao lado do marcador (não em cima: arrastar o marcador continua movendo a origem).
        assert_eq!(dest, [1_000.0, 2_000.0 - ARRIVAL_HANDLE_PX / zoom]);
        assert!(!found.iter().any(|h| h.0 == Handle::DestinationYaw));

        let free = HandleSnap {
            grid: 0.0,
            angle: 0.0,
        };
        drag(
            &mut doc.map,
            r,
            Handle::Destination,
            [1_500.0, 2_600.0],
            free,
        );
        let wp = &doc.map.waypoint[0];
        assert_eq!(
            wp.arrival,
            Some([1_500.0, 2_600.0, 300.0]),
            "altura do marcador"
        );
        assert_eq!(wp.position, [1_000.0, 2_000.0, 300.0], "a origem não muda");
        assert_eq!(
            wp.arrival_point().1,
            90.0,
            "giro do marcador até escolher outro"
        );
        assert!(doc.commit("alterar destino", None, 0.0));

        let names: Vec<Handle> = handles(&doc.map, r, zoom)
            .into_iter()
            .map(|h| h.0)
            .collect();
        assert_eq!(
            names,
            [
                Handle::Yaw,
                Handle::Radius,
                Handle::Destination,
                Handle::DestinationYaw
            ]
        );
        drag(
            &mut doc.map,
            r,
            Handle::DestinationYaw,
            [1_500.0, 1_000.0],
            free,
        );
        assert_eq!(doc.map.waypoint[0].arrival_yaw, Some(-90.0));
        assert_eq!(doc.map.waypoint[0].arrival, Some([1_500.0, 2_600.0, 300.0]));
        assert!(doc.commit("alterar giro no destino", None, 1.0));

        assert!(doc.undo() && doc.undo());
        assert_eq!(doc.map, map, "desfazer volta à chegada no marcador");
        assert!(doc.redo());
        assert_eq!(doc.map.waypoint[0].arrival, Some([1_500.0, 2_600.0, 300.0]));
        assert_eq!(doc.map.waypoint[0].arrival_yaw, None);
    }
}
