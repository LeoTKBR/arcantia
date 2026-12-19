//! Mapa do servidor no cliente (protocolo v6): **lógica pura**, dirigida pelo runtime.
//!
//! O servidor é a fonte de verdade do mapa: ele manda os objetos que entram e saem da área de
//! interesse ([`ServerMap::spawned`] / [`ServerMap::despawned`]), o estado deles
//! ([`ServerMap::changed`]), as regras sobre o que é nativo do jogo ([`ServerMap::set_rules`]), os
//! pontos de viagem rápida, a zona atual e os pedidos de exportação do mapa do jogo. Aqui:
//!
//! - cada objeto tem um **slot** com a informação do servidor e a presença no jogo (sem ator,
//!   na fila, sendo criado, com ator ou marcador de reserva). O ator é um *handle* opaco do
//!   `GameBridge` ([`MapActor`]);
//! - criar atores roda na game thread, então a fila tem **orçamento por tick**
//!   ([`ServerMap::tick`]): `N` criações e [`DESTROYS_PER_TICK`] destruições;
//! - a regra nativa de um ator é resolvida por [`resolve_rule`] (a de menor raio vence; empate =
//!   a última da lista; raio 0 = o mapa todo);
//! - a exportação filtra com [`is_exportable`] e divide em pedaços de até
//!   [`MAP_EXPORT_CHUNK_MAX`] objetos ([`ServerMap::export_chunks`]).
//!
//! Nada aqui toca o jogo: o runtime traduz [`MapOp`] em chamadas do `GameBridge`.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::{Duration, Instant};

use arcantia_protocol::validate;
use arcantia_protocol::world_map::{
    MAP_EXPORT_CHUNK_MAX, MAP_EXPORT_MAX, MAP_EXPORT_RADIUS_MAX, NATIVE_RULES_MAX, WAYPOINTS_MAX,
};
use arcantia_protocol::{
    DoorState, MapObjectId, MapObjectInfo, MapObjectKind, MapObjectState, NativeObject, NativeRule,
    NativeRuleAction, Vec3, WaypointInfo, ZoneInfo,
};
use tracing::{debug, warn};

/// Objetos do mapa guardados ao mesmo tempo (proteção contra um servidor que não tira nada).
pub const MAP_OBJECTS_MAX: usize = 4096;
/// Destruições de atores por tick (baratas, mas ainda na game thread).
pub const DESTROYS_PER_TICK: usize = 16;
/// Pedaços de exportação enviados por tick (até 256 objetos cada).
pub const EXPORT_CHUNKS_PER_TICK: usize = 4;
/// Depois de um teleporte, as posições só voltam a ser enviadas quando o personagem chega perto
/// do destino (cm) ou depois de [`TELEPORT_HOLD`].
pub const TELEPORT_ARRIVED: f32 = 1_000.0;
pub const TELEPORT_HOLD: Duration = Duration::from_secs(10);

/// Ator do jogo criado pelo `GameBridge` para um objeto do mapa (opaco para o runtime).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapActor(pub u64);

/// Pedido de criação de um ator: o `ticket` volta em [`MapSpawnResult`].
#[derive(Debug, Clone, PartialEq)]
pub struct MapSpawnRequest {
    pub ticket: u64,
    pub info: MapObjectInfo,
}

/// Resposta do jogo a um [`MapSpawnRequest`]: `None` = a classe não existe (ou falhou).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapSpawnResult {
    pub ticket: u64,
    pub actor: Option<MapActor>,
}

/// Como o objeto existe no jogo agora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// Não precisa de ator: rótulo, teleporte ou ponto de viagem sem classe (o HUD desenha).
    Virtual,
    /// Esperando a vez na fila de criação.
    Queued,
    /// Criação pedida ao jogo (resposta pelo `ticket`).
    Spawning { ticket: u64 },
    /// Ator vivo, criado por nós.
    Spawned(MapActor),
    /// A classe não existe neste jogo: marcador de reserva desenhado pelo HUD.
    Fallback,
}

/// Um objeto do mapa visível para este jogador.
#[derive(Debug, Clone, PartialEq)]
pub struct MapSlot {
    pub info: MapObjectInfo,
    pub presence: Presence,
    /// O estado mudou enquanto o ator era criado: reaplicar quando ele chegar.
    state_dirty: bool,
}

/// O que o runtime deve pedir ao `GameBridge` neste tick.
#[derive(Debug, Clone, PartialEq)]
pub enum MapOp {
    Spawn(MapSpawnRequest),
    Destroy(MapActor),
    /// Reaplicar o estado (porta, baú) ao ator já criado.
    State(MapActor, MapObjectKind),
}

/// Texto flutuante no mundo (rótulos do mapa, nomes de pontos de viagem, marcadores de reserva).
#[derive(Debug, Clone, PartialEq)]
pub struct MapLabel {
    pub world: Vec3,
    pub text: String,
    pub color: [u8; 4],
}

/// Objeto do mapa ao alcance da tecla de interagir.
#[derive(Debug, Clone, PartialEq)]
pub struct MapInteraction {
    pub object: MapObjectId,
    pub distance: f32,
    pub text: String,
}

/// Ator nativo achado numa varredura de exportação.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeCandidate {
    pub object: NativeObject,
    /// Nome da classe e das ancestrais, da mais específica (`object.class`) à mais geral.
    pub chain: Vec<String>,
    /// Criado pelo mod (boneco, ator do mapa) ou é o personagem local.
    pub ours: bool,
}

/// Mudança de zona para o HUD.
#[derive(Debug, Clone, PartialEq)]
pub enum ZoneChange {
    Entered(ZoneInfo),
    Left(ZoneInfo),
}

#[derive(Debug, Clone, PartialEq)]
enum ExportStage {
    /// Esperando a varredura do jogo.
    Scanning,
    /// Enviando os pedaços.
    Sending {
        objects: VecDeque<NativeObject>,
        sent_any: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct ExportJob {
    request: u32,
    radius: f32,
    stage: ExportStage,
}

/// Um pedaço de exportação pronto para `ClientMessage::MapExport`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportChunk {
    pub request: u32,
    pub objects: Vec<NativeObject>,
    pub done: bool,
}

/// Estado do mapa do servidor neste cliente.
#[derive(Debug, Default)]
pub struct ServerMap {
    objects: BTreeMap<MapObjectId, MapSlot>,
    queue: VecDeque<MapObjectId>,
    destroy: VecDeque<MapActor>,
    state_ops: Vec<(MapActor, MapObjectKind)>,
    /// Criações em andamento: ticket → objeto.
    tickets: HashMap<u64, MapObjectId>,
    next_ticket: u64,
    rules: Vec<NativeRule>,
    waypoints: Vec<WaypointInfo>,
    zone: Option<ZoneInfo>,
    export: Option<ExportJob>,
}

impl ServerMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, id: MapObjectId) -> Option<&MapSlot> {
        self.objects.get(&id)
    }

    pub fn len(&self) -> usize {
        self.objects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    pub fn slots(&self) -> impl Iterator<Item = &MapSlot> {
        self.objects.values()
    }

    // ----- objetos -----

    /// Objetos que entraram na área de interesse. Um id repetido substitui o anterior (o
    /// servidor republica objetos alterados como saída + entrada). Objetos malformados são
    /// ignorados com um aviso.
    pub fn spawned(&mut self, list: Vec<MapObjectInfo>) {
        for info in list {
            if let Err(why) = check_object(&info) {
                warn!(object = info.id, why, "objeto do mapa ignorado");
                continue;
            }
            if !self.objects.contains_key(&info.id) && self.objects.len() >= MAP_OBJECTS_MAX {
                warn!(object = info.id, "limite de objetos do mapa atingido");
                continue;
            }
            self.remove(info.id);
            let presence = if info.kind.archetype().is_some() {
                self.queue.push_back(info.id);
                Presence::Queued
            } else {
                Presence::Virtual
            };
            self.objects.insert(
                info.id,
                MapSlot {
                    info,
                    presence,
                    state_dirty: false,
                },
            );
        }
    }

    /// Objetos que saíram da área de interesse (ou do mapa).
    pub fn despawned(&mut self, ids: &[MapObjectId]) {
        for id in ids {
            self.remove(*id);
        }
    }

    fn remove(&mut self, id: MapObjectId) {
        let Some(slot) = self.objects.remove(&id) else {
            return;
        };
        match slot.presence {
            Presence::Spawned(actor) => self.destroy.push_back(actor),
            // A resposta da criação ainda vem: o ator que chegar será destruído.
            Presence::Spawning { .. } | Presence::Queued => {}
            Presence::Virtual | Presence::Fallback => {}
        }
    }

    /// Estado novo de um objeto visível. `false` = o objeto não existe aqui ou o estado não
    /// combina com o tipo dele.
    pub fn changed(&mut self, id: MapObjectId, state: MapObjectState) -> bool {
        let Some(slot) = self.objects.get_mut(&id) else {
            return false;
        };
        match (&mut slot.info.kind, state) {
            (MapObjectKind::Door { state: current, .. }, MapObjectState::Door(next)) => {
                *current = next;
            }
            (MapObjectKind::Chest { opened, .. }, MapObjectState::Chest { opened: next }) => {
                *opened = next;
            }
            _ => return false,
        }
        match slot.presence {
            Presence::Spawned(actor) => self.state_ops.push((actor, slot.info.kind.clone())),
            Presence::Spawning { .. } => slot.state_dirty = true,
            _ => {}
        }
        true
    }

    /// Resposta do jogo a uma criação.
    pub fn spawn_finished(&mut self, result: MapSpawnResult) {
        let Some(id) = self.tickets.remove(&result.ticket) else {
            // Pedido de antes de uma troca de mapa/limpeza: o ator não serve mais.
            if let Some(actor) = result.actor {
                self.destroy.push_back(actor);
            }
            return;
        };
        let slot = self.objects.get_mut(&id).filter(|s| {
            s.presence
                == Presence::Spawning {
                    ticket: result.ticket,
                }
        });
        match (slot, result.actor) {
            (Some(slot), Some(actor)) => {
                slot.presence = Presence::Spawned(actor);
                if std::mem::take(&mut slot.state_dirty) {
                    self.state_ops.push((actor, slot.info.kind.clone()));
                }
            }
            (Some(slot), None) => {
                debug!(
                    object = id,
                    "objeto do mapa sem classe no jogo: marcador de reserva"
                );
                slot.presence = Presence::Fallback;
            }
            // O objeto saiu (ou foi trocado) enquanto era criado.
            (None, Some(actor)) => self.destroy.push_back(actor),
            (None, None) => {}
        }
    }

    /// O mundo do jogo foi descarregado: os atores sumiram com ele. Tudo volta para a fila.
    pub fn world_unloaded(&mut self) {
        self.tickets.clear();
        self.destroy.clear();
        self.state_ops.clear();
        self.queue.clear();
        for (id, slot) in &mut self.objects {
            if matches!(
                slot.presence,
                Presence::Spawned(_) | Presence::Spawning { .. } | Presence::Queued
            ) {
                slot.presence = Presence::Queued;
                slot.state_dirty = false;
                self.queue.push_back(*id);
            }
        }
    }

    /// Fim da sessão (ou reconexão): esquece objetos, viagem, zona e exportação. Devolve os
    /// atores a destruir. As regras nativas ficam até o servidor mandar outras (numa reconexão ele
    /// manda logo depois do `Welcome`): assim o mundo não pisca entre esconder e mostrar.
    pub fn clear(&mut self) -> Vec<MapActor> {
        let mut actors: Vec<MapActor> = self.destroy.drain(..).collect();
        actors.extend(self.objects.values().filter_map(|s| match s.presence {
            Presence::Spawned(a) => Some(a),
            _ => None,
        }));
        *self = Self {
            next_ticket: self.next_ticket,
            rules: std::mem::take(&mut self.rules),
            ..Self::default()
        };
        actors
    }

    /// Operações deste tick: até [`DESTROYS_PER_TICK`] destruições, as mudanças de estado e até
    /// `spawn_budget` criações.
    pub fn tick(&mut self, spawn_budget: usize) -> Vec<MapOp> {
        let mut ops: Vec<MapOp> = Vec::new();
        let n = self.destroy.len().min(DESTROYS_PER_TICK);
        ops.extend(self.destroy.drain(..n).map(MapOp::Destroy));
        ops.extend(
            self.state_ops
                .drain(..)
                .map(|(actor, kind)| MapOp::State(actor, kind)),
        );
        let mut spawned = 0;
        while spawned < spawn_budget {
            let Some(id) = self.queue.pop_front() else {
                break;
            };
            let Some(slot) = self
                .objects
                .get_mut(&id)
                .filter(|s| s.presence == Presence::Queued)
            else {
                continue; // saiu ou foi trocado depois de entrar na fila
            };
            self.next_ticket = self.next_ticket.wrapping_add(1);
            let ticket = self.next_ticket;
            slot.presence = Presence::Spawning { ticket };
            self.tickets.insert(ticket, id);
            ops.push(MapOp::Spawn(MapSpawnRequest {
                ticket,
                info: slot.info.clone(),
            }));
            spawned += 1;
        }
        ops
    }

    // ----- HUD -----

    /// Objeto interativo mais perto de `from`, até `max_distance` cm.
    pub fn nearest_interactive(&self, from: Vec3, max_distance: f32) -> Option<MapInteraction> {
        self.objects
            .values()
            .filter(|s| s.info.interactive)
            .filter_map(|s| Some((s, interaction_text(&s.info)?)))
            .map(|(s, text)| (s.info.transform.position.distance(from), s, text))
            .filter(|(d, _, _)| *d <= max_distance)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(distance, s, text)| MapInteraction {
                object: s.info.id,
                distance,
                text,
            })
    }

    /// Textos no mundo a até `max_distance` cm de `from`: rótulos, pontos de viagem e
    /// teleportes sem ator (com nome) e o marcador de reserva de quem não tem classe no jogo.
    pub fn labels(&self, from: Vec3, max_distance: f32) -> Vec<MapLabel> {
        /// Altura do texto acima do ponto do objeto (marcadores).
        const ABOVE: f32 = 120.0;
        const WAYPOINT: [u8; 4] = [255, 204, 92, 255];
        const TELEPORT: [u8; 4] = [140, 200, 255, 255];
        const FALLBACK: [u8; 4] = [190, 180, 160, 255];
        self.objects
            .values()
            .filter(|s| s.info.transform.position.distance(from) <= max_distance)
            .filter_map(|s| {
                let p = s.info.transform.position;
                let above = Vec3::new(p.x, p.y, p.z + ABOVE);
                let named = |fallback: &str| {
                    if s.info.name.is_empty() {
                        fallback.to_owned()
                    } else {
                        s.info.name.clone()
                    }
                };
                match (&s.info.kind, s.presence) {
                    (MapObjectKind::Label { text, color }, _) => Some(MapLabel {
                        world: p,
                        text: text.clone(),
                        color: *color,
                    }),
                    (MapObjectKind::Waypoint { .. }, Presence::Virtual | Presence::Fallback) => {
                        Some(MapLabel {
                            world: above,
                            text: named("Viagem rápida"),
                            color: WAYPOINT,
                        })
                    }
                    (MapObjectKind::Teleport { .. }, Presence::Virtual | Presence::Fallback)
                        if !s.info.name.is_empty() =>
                    {
                        Some(MapLabel {
                            world: above,
                            text: s.info.name.clone(),
                            color: TELEPORT,
                        })
                    }
                    (kind, Presence::Fallback) => Some(MapLabel {
                        world: above,
                        text: format!("[{}]", named(kind.archetype().unwrap_or("objeto"))),
                        color: FALLBACK,
                    }),
                    _ => None,
                }
            })
            .collect()
    }

    // ----- regras nativas, viagem rápida e zona -----

    /// Troca as regras nativas (lista completa). Regras malformadas são descartadas. Devolve
    /// `true` se mudaram.
    pub fn set_rules(&mut self, rules: Vec<NativeRule>) -> bool {
        let total = rules.len();
        let valid: Vec<NativeRule> = rules
            .into_iter()
            .filter(check_rule)
            .take(NATIVE_RULES_MAX)
            .collect();
        if valid.len() != total {
            warn!(
                recebidas = total,
                validas = valid.len(),
                "regras nativas malformadas ignoradas"
            );
        }
        let changed = valid != self.rules;
        self.rules = valid;
        changed
    }

    pub fn rules(&self) -> &[NativeRule] {
        &self.rules
    }

    pub fn set_waypoints(&mut self, list: Vec<WaypointInfo>) {
        self.waypoints = list
            .into_iter()
            .filter(|w| validate::content_id(&w.id) && validate::map_text(&w.name))
            .filter(|w| w.position.is_finite())
            .take(WAYPOINTS_MAX)
            .collect();
    }

    /// Pontos para onde o jogador pode viajar (já descobertos), na ordem do servidor.
    pub fn travel_destinations(&self) -> Vec<WaypointInfo> {
        self.waypoints
            .iter()
            .filter(|w| w.discovered)
            .cloned()
            .collect()
    }

    pub fn zone(&self) -> Option<&ZoneInfo> {
        self.zone.as_ref()
    }

    /// Zona nova (`None` = fora de todas). Devolve o que o HUD deve anunciar.
    pub fn set_zone(&mut self, zone: Option<ZoneInfo>) -> Option<ZoneChange> {
        let zone = zone.filter(|z| validate::map_text(&z.name));
        if zone.as_ref().map(|z| &z.id) == self.zone.as_ref().map(|z| &z.id) {
            self.zone = zone;
            return None;
        }
        let previous = std::mem::replace(&mut self.zone, zone.clone());
        match (zone, previous) {
            (Some(z), _) => Some(ZoneChange::Entered(z)),
            (None, Some(old)) => Some(ZoneChange::Left(old)),
            (None, None) => None,
        }
    }

    // ----- exportação -----

    /// O editor pediu os objetos nativos em volta do jogador. Substitui um pedido anterior.
    /// Devolve o raio (já limitado) para a varredura.
    pub fn begin_export(&mut self, request: u32, radius: f32) -> f32 {
        let radius = if radius.is_finite() {
            radius.clamp(0.0, MAP_EXPORT_RADIUS_MAX)
        } else {
            0.0
        };
        self.export = Some(ExportJob {
            request,
            radius,
            stage: ExportStage::Scanning,
        });
        radius
    }

    /// Há uma exportação esperando a varredura do jogo.
    pub fn export_scanning(&self) -> bool {
        self.export
            .as_ref()
            .is_some_and(|j| j.stage == ExportStage::Scanning)
    }

    /// Resultado da varredura: filtra com [`is_exportable`], ordena do mais perto ao mais
    /// longe de `origin` e corta em [`MAP_EXPORT_MAX`].
    pub fn export_scanned(&mut self, candidates: Vec<NativeCandidate>, origin: Option<Vec3>) {
        let Some(job) = self
            .export
            .as_mut()
            .filter(|j| j.stage == ExportStage::Scanning)
        else {
            return;
        };
        let mut objects: Vec<(f32, NativeObject)> = candidates
            .into_iter()
            .filter(is_exportable)
            .map(|c| {
                let d = origin.map_or(0.0, |o| c.object.transform.position.distance(o));
                (d, c.object)
            })
            .filter(|(d, _)| job.radius <= 0.0 || *d <= job.radius)
            .collect();
        objects.sort_by(|a, b| a.0.total_cmp(&b.0));
        objects.truncate(MAP_EXPORT_MAX);
        job.stage = ExportStage::Sending {
            objects: objects.into_iter().map(|(_, o)| o).collect(),
            sent_any: false,
        };
    }

    /// Até `max_chunks` pedaços prontos para enviar. O último sai com `done`; uma exportação
    /// vazia vira um único pedaço vazio com `done`.
    pub fn export_chunks(&mut self, max_chunks: usize) -> Vec<ExportChunk> {
        let mut out = Vec::new();
        let Some(job) = self.export.as_mut() else {
            return out;
        };
        let ExportStage::Sending { objects, sent_any } = &mut job.stage else {
            return out;
        };
        while out.len() < max_chunks {
            let n = objects.len().min(MAP_EXPORT_CHUNK_MAX);
            let chunk: Vec<NativeObject> = objects.drain(..n).collect();
            let done = objects.is_empty();
            if chunk.is_empty() && *sent_any {
                break;
            }
            *sent_any = true;
            out.push(ExportChunk {
                request: job.request,
                objects: chunk,
                done,
            });
            if done {
                break;
            }
        }
        if out.last().is_some_and(|c| c.done) {
            self.export = None;
        }
        out
    }
}

/// O objeto do servidor é usável: classe válida, textos sem controle e transformação finita.
fn check_object(info: &MapObjectInfo) -> Result<(), &'static str> {
    if let Some(class) = info.kind.archetype()
        && !validate::class_name(class)
    {
        return Err("classe inválida");
    }
    if !validate::map_text(&info.name) {
        return Err("nome inválido");
    }
    if let MapObjectKind::Label { text, .. } = &info.kind
        && !validate::map_text(text)
    {
        return Err("texto inválido");
    }
    if !info.transform.is_finite() {
        return Err("posição inválida");
    }
    Ok(())
}

fn check_rule(rule: &NativeRule) -> bool {
    validate::class_pattern(&rule.class)
        && rule.center.is_finite()
        && rule.radius.is_finite()
        && rule.radius >= 0.0
}

/// Texto da dica de interação (`None` = não há o que fazer: baú já saqueado, teleporte).
pub fn interaction_text(info: &MapObjectInfo) -> Option<String> {
    let base = match &info.kind {
        MapObjectKind::Door { state, .. } => match state {
            DoorState::Closed => "Abrir porta",
            DoorState::Open => "Fechar porta",
            DoorState::Locked => "Destrancar porta",
        },
        MapObjectKind::Chest { opened: false, .. } => "Abrir baú",
        MapObjectKind::Chest { opened: true, .. } => return None,
        MapObjectKind::Waypoint { .. } => "Viajar",
        MapObjectKind::Prop { .. } | MapObjectKind::Label { .. } => "Usar",
        MapObjectKind::Teleport { .. } => return None,
    };
    Some(if info.name.is_empty() {
        base.to_owned()
    } else {
        format!("{base}: {}", info.name)
    })
}

/// `name` casa com o padrão de classe (`*` = qualquer trecho), sem diferença de maiúsculas
/// (como os nomes da engine).
pub fn class_matches(pattern: &str, name: &str) -> bool {
    validate::unlock_matches(&pattern.to_ascii_lowercase(), &name.to_ascii_lowercase())
}

/// Alguma regra casa com este nome de classe (filtro da varredura).
pub fn any_rule_matches(rules: &[NativeRule], class_name: &str) -> bool {
    rules.iter().any(|r| class_matches(&r.class, class_name))
}

/// Regra do servidor para um ator nativo com a cadeia de classes `chain` (a dele e as
/// ancestrais) em `position`. Vale a de menor raio (a mais específica); raio 0 = o mapa todo
/// (a menos específica); empate = a última da lista. A área é medida no plano.
pub fn resolve_rule<S: AsRef<str>>(
    rules: &[NativeRule],
    chain: &[S],
    position: Vec3,
) -> Option<NativeRuleAction> {
    let mut best: Option<(f32, NativeRuleAction)> = None;
    for rule in rules {
        let inside = rule.radius <= 0.0 || {
            let (dx, dy) = (rule.center.x - position.x, rule.center.y - position.y);
            (dx * dx + dy * dy).sqrt() <= rule.radius
        };
        if !inside || !chain.iter().any(|c| class_matches(&rule.class, c.as_ref())) {
            continue;
        }
        let size = if rule.radius <= 0.0 {
            f32::INFINITY
        } else {
            rule.radius
        };
        if best.is_none_or(|(b, _)| size <= b) {
            best = Some((size, rule.action));
        }
    }
    best.map(|(_, action)| action)
}

/// Classes de infraestrutura da engine (não são objetos do mapa): regras do jogo, controle,
/// câmera, HUD e o personagem do jogador.
const NOT_EXPORTED: [&str; 6] = [
    "Info",
    "Controller",
    "HUD",
    "PlayerCameraManager",
    "Biped_Player",
    "Brush",
];

/// O ator entra numa exportação: não é nosso (boneco, ator do mapa, personagem local), não é
/// infraestrutura da engine e passa na mesma validação que o servidor faz
/// ([`validate::native_object`]): um objeto inválido derrubaria a sessão.
pub fn is_exportable(candidate: &NativeCandidate) -> bool {
    !candidate.ours
        && !candidate
            .chain
            .iter()
            .any(|c| NOT_EXPORTED.iter().any(|n| c.eq_ignore_ascii_case(n)))
        && validate::native_object(&candidate.object).is_ok()
}

/// Rotação do UE (`FRotator`, graus) para quatérnio `[x, y, z, w]` (`FRotator::Quaternion`).
pub fn rotator_quat(pitch: f32, yaw: f32, roll: f32) -> [f32; 4] {
    let half = std::f32::consts::PI / 360.0;
    let (sp, cp) = (pitch * half).sin_cos();
    let (sy, cy) = (yaw * half).sin_cos();
    let (sr, cr) = (roll * half).sin_cos();
    [
        cr * sp * sy - sr * cp * cy,
        -cr * sp * cy - sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
        cr * cp * cy + sr * sp * sy,
    ]
}

/// Escala usável no jogo: cada eixo finito e entre 0,01 e 100 (fora disso, 1).
pub fn safe_scale(scale: Vec3) -> Vec3 {
    let fix = |v: f32| {
        if v.is_finite() && (0.01..=100.0).contains(&v.abs()) {
            v
        } else {
            1.0
        }
    };
    Vec3::new(fix(scale.x), fix(scale.y), fix(scale.z))
}

/// Espera depois de um teleporte do servidor: o personagem já chegou (ou cansou de esperar) e
/// as posições podem voltar a ser enviadas.
pub fn teleport_settled(target: Vec3, current: Option<Vec3>, since: Instant, now: Instant) -> bool {
    now.saturating_duration_since(since) >= TELEPORT_HOLD
        || current.is_some_and(|p| p.distance(target) <= TELEPORT_ARRIVED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::world_map::Transform;
    use arcantia_protocol::{PvpMode, Rot3};

    fn prop(id: MapObjectId, archetype: &str) -> MapObjectInfo {
        MapObjectInfo {
            id,
            name: String::new(),
            kind: MapObjectKind::Prop {
                archetype: archetype.into(),
                collision: true,
            },
            transform: Transform::at(Vec3::new(id as f32 * 100.0, 0.0, 0.0), 0.0),
            interactive: false,
        }
    }

    fn door(id: MapObjectId, state: DoorState) -> MapObjectInfo {
        MapObjectInfo {
            kind: MapObjectKind::Door {
                archetype: "BP_Door_Template_C".into(),
                state,
            },
            interactive: true,
            name: "Torre".into(),
            ..prop(id, "x")
        }
    }

    fn spawn_ops(ops: &[MapOp]) -> Vec<&MapSpawnRequest> {
        ops.iter()
            .filter_map(|o| match o {
                MapOp::Spawn(r) => Some(r),
                _ => None,
            })
            .collect()
    }

    fn rule(class: &str, center: Vec3, radius: f32, action: NativeRuleAction) -> NativeRule {
        NativeRule {
            class: class.into(),
            center,
            radius,
            action,
        }
    }

    #[test]
    fn spawn_queue_respects_budget_and_order() {
        let mut map = ServerMap::new();
        map.spawned((1..=5).map(|i| prop(i, "BP_Crate_C")).collect());
        let first = map.tick(2);
        let ids: Vec<_> = spawn_ops(&first).iter().map(|r| r.info.id).collect();
        assert_eq!(ids, [1, 2]);
        let second = map.tick(2);
        assert_eq!(spawn_ops(&second).len(), 2);
        assert_eq!(spawn_ops(&map.tick(10)).len(), 1);
        assert!(map.tick(10).is_empty());
        assert!(matches!(
            map.get(1).unwrap().presence,
            Presence::Spawning { .. }
        ));
    }

    #[test]
    fn labels_and_markers_need_no_actor() {
        let mut map = ServerMap::new();
        let label = MapObjectInfo {
            kind: MapObjectKind::Label {
                text: "Bem-vindo".into(),
                color: [255, 0, 0, 255],
            },
            ..prop(1, "x")
        };
        let waypoint = MapObjectInfo {
            name: "Praça".into(),
            kind: MapObjectKind::Waypoint {
                waypoint: "praca".into(),
                archetype: None,
            },
            ..prop(2, "x")
        };
        map.spawned(vec![label, waypoint]);
        assert!(map.tick(10).is_empty());
        let labels = map.labels(Vec3::ZERO, 10_000.0);
        assert_eq!(labels.len(), 2);
        assert_eq!(labels[0].text, "Bem-vindo");
        assert_eq!(labels[0].color, [255, 0, 0, 255]);
        assert_eq!(labels[1].text, "Praça");
        assert!(map.labels(Vec3::new(1e6, 0.0, 0.0), 500.0).is_empty());
    }

    #[test]
    fn spawn_result_attaches_actor_or_falls_back() {
        let mut map = ServerMap::new();
        map.spawned(vec![prop(1, "BP_Crate_C"), prop(2, "BP_Missing_C")]);
        let ops = map.tick(10);
        let reqs = spawn_ops(&ops);
        map.spawn_finished(MapSpawnResult {
            ticket: reqs[0].ticket,
            actor: Some(MapActor(0xA)),
        });
        map.spawn_finished(MapSpawnResult {
            ticket: reqs[1].ticket,
            actor: None,
        });
        assert_eq!(
            map.get(1).unwrap().presence,
            Presence::Spawned(MapActor(0xA))
        );
        assert_eq!(map.get(2).unwrap().presence, Presence::Fallback);
        let labels = map.labels(Vec3::ZERO, 10_000.0);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].text, "[BP_Missing_C]");
    }

    #[test]
    fn despawn_destroys_actor_and_late_spawn_is_destroyed() {
        let mut map = ServerMap::new();
        map.spawned(vec![prop(1, "BP_Crate_C"), prop(2, "BP_Crate_C")]);
        let ops = map.tick(10);
        let reqs: Vec<MapSpawnRequest> = spawn_ops(&ops).into_iter().cloned().collect();
        map.spawn_finished(MapSpawnResult {
            ticket: reqs[0].ticket,
            actor: Some(MapActor(1)),
        });
        // O 2 sai antes de o jogo responder; o 1 sai já criado.
        map.despawned(&[1, 2]);
        map.spawn_finished(MapSpawnResult {
            ticket: reqs[1].ticket,
            actor: Some(MapActor(2)),
        });
        let destroyed: Vec<_> = map
            .tick(10)
            .into_iter()
            .filter_map(|o| match o {
                MapOp::Destroy(a) => Some(a),
                _ => None,
            })
            .collect();
        assert_eq!(destroyed, [MapActor(1), MapActor(2)]);
        assert!(map.is_empty());
    }

    #[test]
    fn republished_object_replaces_the_old_actor() {
        let mut map = ServerMap::new();
        map.spawned(vec![prop(1, "BP_Crate_C")]);
        let ticket = spawn_ops(&map.tick(1))[0].ticket;
        map.spawn_finished(MapSpawnResult {
            ticket,
            actor: Some(MapActor(7)),
        });
        // Despawn + spawn do mesmo id, como o servidor faz ao republicar.
        map.despawned(&[1]);
        map.spawned(vec![prop(1, "BP_Barrel_C")]);
        let ops = map.tick(1);
        assert_eq!(ops[0], MapOp::Destroy(MapActor(7)));
        let MapOp::Spawn(req) = &ops[1] else {
            panic!("{ops:?}")
        };
        assert_eq!(req.info.kind.archetype(), Some("BP_Barrel_C"));
    }

    #[test]
    fn door_state_reaches_actor_even_while_spawning() {
        let mut map = ServerMap::new();
        map.spawned(vec![door(1, DoorState::Closed)]);
        let ticket = spawn_ops(&map.tick(1))[0].ticket;
        assert!(map.changed(1, MapObjectState::Door(DoorState::Open)));
        assert!(
            !map.changed(1, MapObjectState::Chest { opened: true }),
            "estado de baú numa porta"
        );
        assert!(!map.changed(99, MapObjectState::Door(DoorState::Open)));
        map.spawn_finished(MapSpawnResult {
            ticket,
            actor: Some(MapActor(3)),
        });
        let ops = map.tick(1);
        assert!(matches!(
            &ops[..],
            [MapOp::State(
                MapActor(3),
                MapObjectKind::Door {
                    state: DoorState::Open,
                    ..
                }
            )]
        ));
        assert!(map.changed(1, MapObjectState::Door(DoorState::Locked)));
        assert!(matches!(
            &map.tick(1)[..],
            [MapOp::State(
                _,
                MapObjectKind::Door {
                    state: DoorState::Locked,
                    ..
                }
            )]
        ));
    }

    #[test]
    fn world_unload_requeues_and_ignores_old_tickets() {
        let mut map = ServerMap::new();
        map.spawned(vec![prop(1, "BP_Crate_C"), prop(2, "BP_Crate_C")]);
        let reqs: Vec<MapSpawnRequest> = spawn_ops(&map.tick(10)).into_iter().cloned().collect();
        map.spawn_finished(MapSpawnResult {
            ticket: reqs[0].ticket,
            actor: Some(MapActor(1)),
        });
        map.world_unloaded();
        // A resposta antiga chega depois da troca de mapa: o ator não é adotado.
        map.spawn_finished(MapSpawnResult {
            ticket: reqs[1].ticket,
            actor: Some(MapActor(2)),
        });
        let ops = map.tick(10);
        assert_eq!(spawn_ops(&ops).len(), 2, "os dois voltam a ser criados");
        assert!(ops.contains(&MapOp::Destroy(MapActor(2))));
        assert!(
            !ops.contains(&MapOp::Destroy(MapActor(1))),
            "morreu com o mapa"
        );
    }

    #[test]
    fn invalid_objects_are_ignored() {
        let mut map = ServerMap::new();
        let mut nan = prop(1, "BP_Crate_C");
        nan.transform.scale.x = f32::NAN;
        let mut bad_text = prop(3, "BP_Crate_C");
        bad_text.name = "linha\nnova".into();
        map.spawned(vec![
            nan,
            prop(2, "BP Crate"),
            bad_text,
            prop(4, "BP_Crate_C"),
        ]);
        assert_eq!(map.len(), 1);
        assert!(map.get(4).is_some());
    }

    #[test]
    fn clear_returns_every_actor() {
        let mut map = ServerMap::new();
        map.spawned(vec![prop(1, "BP_Crate_C"), prop(2, "BP_Crate_C")]);
        let ticket = spawn_ops(&map.tick(1))[0].ticket;
        map.spawn_finished(MapSpawnResult {
            ticket,
            actor: Some(MapActor(5)),
        });
        assert_eq!(map.clear(), [MapActor(5)]);
        assert!(map.is_empty());
        assert!(map.tick(10).is_empty());
    }

    #[test]
    fn nearest_interactive_picks_closest_usable() {
        let mut map = ServerMap::new();
        let mut chest = MapObjectInfo {
            kind: MapObjectKind::Chest {
                archetype: "BP_OL_Chest_C".into(),
                opened: false,
            },
            interactive: true,
            ..prop(1, "x")
        };
        chest.transform.position = Vec3::new(100.0, 0.0, 0.0);
        let mut far_door = door(2, DoorState::Closed);
        far_door.transform.position = Vec3::new(300.0, 0.0, 0.0);
        map.spawned(vec![chest, far_door, prop(3, "BP_Crate_C")]);
        let near = map.nearest_interactive(Vec3::ZERO, 400.0).unwrap();
        assert_eq!((near.object, near.text.as_str()), (1, "Abrir baú"));
        map.changed(1, MapObjectState::Chest { opened: true });
        let next = map.nearest_interactive(Vec3::ZERO, 400.0).unwrap();
        assert_eq!(next.object, 2, "baú saqueado não oferece interação");
        assert_eq!(next.text, "Abrir porta: Torre");
        assert!(map.nearest_interactive(Vec3::ZERO, 50.0).is_none());
    }

    #[test]
    fn smallest_radius_wins_and_ties_go_to_the_last() {
        let at = |x: f32| Vec3::new(x, 0.0, 0.0);
        let rules = vec![
            rule("*Guard*", Vec3::ZERO, 0.0, NativeRuleAction::Keep),
            rule("BP_Guard_C", at(0.0), 5_000.0, NativeRuleAction::Hide),
            rule("bp_guard*", at(0.0), 1_000.0, NativeRuleAction::Passable),
            rule("BP_Guard*", at(0.0), 1_000.0, NativeRuleAction::Hide),
        ];
        let chain = ["BP_Guard_C", "NPC_Character", "Character"];
        // Dentro dos raios de 1000: empate, vale a última.
        assert_eq!(
            resolve_rule(&rules, &chain, at(500.0)),
            Some(NativeRuleAction::Hide)
        );
        // Só dentro da de 5000.
        assert_eq!(
            resolve_rule(&rules, &chain, at(3_000.0)),
            Some(NativeRuleAction::Hide)
        );
        // Fora de todas as áreas: a do mapa todo.
        assert_eq!(
            resolve_rule(&rules, &chain, at(9_000.0)),
            Some(NativeRuleAction::Keep)
        );
        // A altura não conta (raio no plano).
        assert_eq!(
            resolve_rule(&rules, &chain, Vec3::new(500.0, 0.0, 9_000.0)),
            Some(NativeRuleAction::Hide)
        );
        assert_eq!(resolve_rule(&rules, &["BP_Door_C"], at(0.0)), None);
        // Casa por uma ancestral.
        let by_parent = [rule(
            "NPC_Character",
            Vec3::ZERO,
            0.0,
            NativeRuleAction::Passable,
        )];
        assert_eq!(
            resolve_rule(&by_parent, &chain, at(0.0)),
            Some(NativeRuleAction::Passable)
        );
        assert!(any_rule_matches(&rules, "BP_Guard_Captain_C"));
        assert!(!any_rule_matches(&rules, "BP_Door_C"));
    }

    #[test]
    fn rules_are_validated_and_replace_the_old_ones() {
        let mut map = ServerMap::new();
        let good = rule("BP_Door*", Vec3::ZERO, 0.0, NativeRuleAction::Hide);
        assert!(map.set_rules(vec![
            good.clone(),
            rule("**", Vec3::ZERO, 0.0, NativeRuleAction::Hide),
            rule("BP_X", Vec3::ZERO, -1.0, NativeRuleAction::Hide),
            rule(
                "BP_Y",
                Vec3::new(f32::NAN, 0.0, 0.0),
                1.0,
                NativeRuleAction::Hide
            ),
        ]));
        assert_eq!(map.rules(), std::slice::from_ref(&good));
        assert!(!map.set_rules(vec![good]), "mesma lista: nada muda");
        assert!(map.set_rules(Vec::new()));
        assert!(map.rules().is_empty());
    }

    #[test]
    fn zone_changes_are_announced_once() {
        let mut map = ServerMap::new();
        let zone = ZoneInfo {
            id: "vila".into(),
            name: "Vila".into(),
            pvp: Some(PvpMode::Pvp),
            safe: false,
        };
        assert_eq!(
            map.set_zone(Some(zone.clone())),
            Some(ZoneChange::Entered(zone.clone()))
        );
        assert_eq!(map.set_zone(Some(zone.clone())), None);
        assert_eq!(map.set_zone(None), Some(ZoneChange::Left(zone)));
        assert_eq!(map.set_zone(None), None);
    }

    #[test]
    fn travel_lists_only_discovered_waypoints() {
        let mut map = ServerMap::new();
        let wp = |id: &str, discovered| WaypointInfo {
            id: id.into(),
            name: id.to_uppercase(),
            position: Vec3::ZERO,
            discovered,
        };
        map.set_waypoints(vec![
            wp("praca", true),
            wp("torre", false),
            wp("Mal Id", true),
        ]);
        let ids: Vec<String> = map
            .travel_destinations()
            .into_iter()
            .map(|w| w.id)
            .collect();
        assert_eq!(ids, ["praca"]);
    }

    fn candidate(class: &str, name: &str, x: f32) -> NativeCandidate {
        NativeCandidate {
            object: NativeObject {
                class: class.into(),
                name: name.into(),
                transform: Transform {
                    position: Vec3::new(x, 0.0, 0.0),
                    rotation: Rot3::default(),
                    scale: Vec3::new(1.0, 1.0, 1.0),
                },
            },
            chain: vec![class.into(), "Actor".into(), "Object".into()],
            ours: false,
        }
    }

    #[test]
    fn exportable_filters_ours_infrastructure_and_invalid() {
        assert!(is_exportable(&candidate(
            "BP_FastTravel_C",
            "BP_FastTravel_Hogsmeade_2",
            0.0
        )));
        let mut ours = candidate("BP_Student_C", "BP_Student_C_3", 0.0);
        ours.ours = true;
        assert!(!is_exportable(&ours));
        let mut player = candidate("BP_Biped_Player_C", "BP_Biped_Player_C_0", 0.0);
        player.chain.insert(1, "Biped_Player".into());
        assert!(!is_exportable(&player));
        let mut settings = candidate("WorldSettings", "WorldSettings", 0.0);
        settings.chain.insert(1, "Info".into());
        assert!(!is_exportable(&settings));
        assert!(!is_exportable(&candidate("BP Bad", "x", 0.0)));
        assert!(!is_exportable(&candidate("BP_X_C", "nome com espaço", 0.0)));
        assert!(!is_exportable(&candidate("BP_X_C", "x", f32::NAN)));
    }

    #[test]
    fn export_sorts_limits_and_chunks() {
        let mut map = ServerMap::new();
        assert_eq!(map.begin_export(9, 1e9), MAP_EXPORT_RADIUS_MAX);
        assert!(map.export_scanning());
        let n = MAP_EXPORT_CHUNK_MAX * 2 + 10;
        let mut list: Vec<NativeCandidate> = (0..n)
            .map(|i| candidate("BP_Lamp_C", &format!("BP_Lamp_{i}"), (n - i) as f32))
            .collect();
        list.push(candidate("BP Bad", "x", 0.0));
        map.export_scanned(list, Some(Vec3::ZERO));
        assert!(!map.export_scanning());
        let first = map.export_chunks(2);
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].objects.len(), MAP_EXPORT_CHUNK_MAX);
        assert!(!first[1].done);
        // Do mais perto ao mais longe.
        assert_eq!(first[0].objects[0].transform.position.x, 1.0);
        let last = map.export_chunks(2);
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].objects.len(), 10);
        assert!(last[0].done);
        assert_eq!(last[0].request, 9);
        assert!(map.export_chunks(2).is_empty());
        let total: usize = first.iter().chain(&last).map(|c| c.objects.len()).sum();
        assert_eq!(total, n, "o inválido ficou de fora");
    }

    #[test]
    fn empty_export_still_answers_done_and_radius_filters() {
        let mut map = ServerMap::new();
        map.begin_export(1, 500.0);
        map.export_scanned(
            vec![candidate("BP_Lamp_C", "Longe", 900.0)],
            Some(Vec3::ZERO),
        );
        let chunks = map.export_chunks(4);
        assert_eq!(
            chunks,
            [ExportChunk {
                request: 1,
                objects: Vec::new(),
                done: true
            }]
        );
        // Resultado sem pedido em andamento: ignorado.
        map.export_scanned(Vec::new(), None);
        assert!(map.export_chunks(4).is_empty());
    }

    #[test]
    fn rotator_quaternion_matches_unreal() {
        let q = rotator_quat(0.0, 90.0, 0.0);
        let s = std::f32::consts::FRAC_1_SQRT_2;
        for (a, b) in q.iter().zip([0.0, 0.0, s, s]) {
            assert!((a - b).abs() < 1e-6, "{q:?}");
        }
        // Só pitch: gira em volta de Y (sinal do UE: -sin).
        let p = rotator_quat(90.0, 0.0, 0.0);
        assert!((p[1] + s).abs() < 1e-6 && (p[3] - s).abs() < 1e-6, "{p:?}");
        // Só roll: em volta de X (sinal do UE: -sin).
        let r = rotator_quat(0.0, 0.0, 90.0);
        assert!((r[0] + s).abs() < 1e-6 && (r[3] - s).abs() < 1e-6, "{r:?}");
    }

    #[test]
    fn scale_and_teleport_helpers() {
        assert_eq!(
            safe_scale(Vec3::new(2.0, f32::NAN, 1e6)),
            Vec3::new(2.0, 1.0, 1.0)
        );
        let t0 = Instant::now();
        let target = Vec3::new(10_000.0, 0.0, 0.0);
        assert!(!teleport_settled(target, Some(Vec3::ZERO), t0, t0));
        assert!(!teleport_settled(target, None, t0, t0));
        assert!(teleport_settled(
            target,
            Some(Vec3::new(9_500.0, 0.0, 0.0)),
            t0,
            t0
        ));
        assert!(teleport_settled(target, None, t0, t0 + TELEPORT_HOLD));
    }
}
