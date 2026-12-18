//! Mapa do servidor dentro do mundo: guarda o mapa publicado e atende o editor do painel.
//!
//! **Estado atual (contrato inicial):** publicar troca o mapa guardado, a visão ao vivo e o
//! teleporte de jogador funcionam, e a importação do mapa do jogo junta os pedaços que o cliente
//! manda. Ainda faltam aqui: objetos na área de interesse, portas, baús, teleportes por área,
//! viagem rápida, zonas, spawns do mapa e regras nativas para os clientes (ver `docs/map.md`).

use std::time::{Duration, Instant};

use hlmp_protocol::{EntityId, EntityKind, NativeObject, PlayerId, ServerMessage, Vec3};
use tokio::sync::oneshot;
use tracing::{info, warn};

use super::World;
use crate::map::{MapFile, validate_map};

/// Tempo máximo de uma importação do mapa do jogo.
pub const EXPORT_TIMEOUT: Duration = Duration::from_secs(60);

/// Quantas entradas de cada tipo um mapa publicado tem.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MapApplied {
    pub objects: usize,
    pub teleports: usize,
    pub waypoints: usize,
    pub zones: usize,
    pub spawns: usize,
    pub natives: usize,
    pub player_spawns: usize,
}

impl MapApplied {
    pub fn of(map: &MapFile) -> Self {
        Self {
            objects: map.object.len(),
            teleports: map.teleport.len(),
            waypoints: map.waypoint.len(),
            zones: map.zone.len(),
            spawns: map.spawn.len(),
            natives: map.native.len(),
            player_spawns: map.player_spawn.len(),
        }
    }
}

/// Jogador visto pelo editor.
#[derive(Debug, Clone, PartialEq)]
pub struct LivePlayer {
    pub player_id: PlayerId,
    pub nickname: String,
    pub position: Vec3,
    pub yaw: f32,
}

/// Criatura/NPC visto pelo editor.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveEntity {
    pub entity: EntityId,
    pub name: String,
    pub kind: EntityKind,
    pub position: Vec3,
    pub alive: bool,
}

/// Posições ao vivo (editor do mapa).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveView {
    pub players: Vec<LivePlayer>,
    pub entities: Vec<LiveEntity>,
}

/// Importação do mapa do jogo em andamento.
#[derive(Debug)]
pub(super) struct PendingExport {
    pub player_id: PlayerId,
    pub request: u32,
    pub objects: Vec<NativeObject>,
    pub reply: oneshot::Sender<Result<Vec<NativeObject>, String>>,
    pub deadline: Instant,
}

/// Estado do mapa no mundo.
#[derive(Debug, Default)]
pub struct MapWorld {
    /// O mapa publicado (todas as camadas somadas).
    pub file: MapFile,
    pub(super) export: Option<PendingExport>,
    pub(super) next_request: u32,
}

impl World {
    /// Valida e publica um mapa.
    pub(super) fn apply_map(&mut self, map: MapFile) -> Result<MapApplied, Vec<String>> {
        let errors = validate_map(&map, Some(&self.content));
        if !errors.is_empty() {
            return Err(errors);
        }
        let applied = MapApplied::of(&map);
        self.map.file = map;
        info!(?applied, "mapa do servidor publicado");
        Ok(applied)
    }

    pub(super) fn live_view(&self) -> LiveView {
        LiveView {
            players: self
                .players
                .iter()
                .filter_map(|(&player_id, p)| {
                    let state = p.state?;
                    Some(LivePlayer {
                        player_id,
                        nickname: p.info.nickname.clone(),
                        position: state.position,
                        yaw: state.rotation.yaw,
                    })
                })
                .collect(),
            entities: self
                .entities
                .iter()
                .map(|e| LiveEntity {
                    entity: e.id,
                    name: e.profile.name.clone(),
                    kind: e.profile.kind,
                    position: e.position,
                    alive: e.alive(),
                })
                .collect(),
        }
    }

    pub(super) fn teleport_player(
        &mut self,
        player_id: PlayerId,
        position: Vec3,
        yaw: f32,
        reason: &str,
    ) {
        if !self.players.contains_key(&player_id) || !position.is_finite() || !yaw.is_finite() {
            return;
        }
        info!(player_id, ?position, reason, "jogador teleportado");
        self.send(
            player_id,
            ServerMessage::Teleported {
                position,
                yaw,
                reason: reason.to_owned(),
            },
        );
    }

    pub(super) fn request_map_export(
        &mut self,
        player_id: PlayerId,
        radius: f32,
        reply: oneshot::Sender<Result<Vec<NativeObject>, String>>,
    ) {
        if !self.players.contains_key(&player_id) {
            let _ = reply.send(Err("o jogador não está online".into()));
            return;
        }
        if let Some(old) = self.map.export.take() {
            let _ = old.reply.send(Err("outra importação começou".into()));
        }
        self.map.next_request = self.map.next_request.wrapping_add(1);
        let request = self.map.next_request;
        let radius = radius.clamp(100.0, hlmp_protocol::world_map::MAP_EXPORT_RADIUS_MAX);
        self.map.export = Some(PendingExport {
            player_id,
            request,
            objects: Vec::new(),
            reply,
            deadline: Instant::now() + EXPORT_TIMEOUT,
        });
        info!(
            player_id,
            request, radius, "importação do mapa do jogo pedida"
        );
        self.send(
            player_id,
            ServerMessage::MapExportRequest { request, radius },
        );
    }

    pub(super) fn map_export_chunk(
        &mut self,
        player_id: PlayerId,
        request: u32,
        objects: Vec<NativeObject>,
        done: bool,
    ) {
        let Some(pending) = self.map.export.as_mut() else {
            return;
        };
        if pending.player_id != player_id || pending.request != request {
            warn!(player_id, request, "pedaço de importação fora de contexto");
            return;
        }
        let room = hlmp_protocol::world_map::MAP_EXPORT_MAX.saturating_sub(pending.objects.len());
        pending.objects.extend(objects.into_iter().take(room));
        if done && let Some(finished) = self.map.export.take() {
            info!(
                player_id,
                objetos = finished.objects.len(),
                "importação do mapa do jogo concluída"
            );
            let _ = finished.reply.send(Ok(finished.objects));
        }
    }

    /// Desiste da importação que passou do prazo ou cujo jogador saiu. Chamado no tick.
    pub(super) fn expire_map_export(&mut self, now: Instant) {
        let expired = self
            .map
            .export
            .as_ref()
            .is_some_and(|p| now >= p.deadline || !self.players.contains_key(&p.player_id));
        if expired && let Some(p) = self.map.export.take() {
            let _ = p.reply.send(Err(
                "o cliente não respondeu a tempo (está com o mod atualizado?)".into(),
            ));
        }
    }

    /// PROVISÓRIO: portas, baús e pontos de viagem ainda não existem no mundo.
    pub(super) fn interact_object(&mut self, player_id: PlayerId, object: u32) {
        let _ = (player_id, object);
    }

    /// PROVISÓRIO: a viagem rápida ainda não existe no mundo.
    pub(super) fn travel_to(&mut self, player_id: PlayerId, waypoint: &str) {
        let _ = waypoint;
        self.send(
            player_id,
            ServerMessage::Notice {
                text: "Viagem rápida indisponível.".into(),
            },
        );
    }
}
