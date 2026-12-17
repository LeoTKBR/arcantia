//! HUD do HLMP dentro do jogo (#21, #26): **modelo puro**.
//!
//! Guarda o que o jogador precisa ver (estado da conexão, chat, jogadores, notificações,
//! vida/nível/XP, inventário, diálogo/loja, dica de interação, relógio) e transforma teclas em
//! comandos ([`HudCommand`]). A cada tick o runtime gera um [`draw::HudFrame`] e o entrega ao
//! `GameBridge::render_hud`; a camada gráfica (no jogo: `ue::overlay`, desenhando no canvas do
//! próprio `AHUD` do jogo) só executa os comandos. Nada aqui toca o jogo.

pub mod draw;
pub mod keys;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use hlmp_protocol::validate::CHAT_MAX;
use hlmp_protocol::{Dialogue, EntityId, Inventory, Vec3, Vitals, Weather};

use self::draw::{HudFrame, LINE_HEIGHT, Rgba, VIRTUAL_HEIGHT, VIRTUAL_WIDTH, palette};
use self::keys::{Key, KeyBindings};

/// Linhas de chat guardadas.
pub const CHAT_HISTORY: usize = 50;
/// Linhas de chat visíveis com o chat fechado / aberto.
pub const CHAT_VISIBLE_CLOSED: usize = 6;
pub const CHAT_VISIBLE_OPEN: usize = 12;
/// Com o chat fechado, só aparecem mensagens mais novas que isto.
pub const CHAT_FADE: Duration = Duration::from_secs(30);
/// Notificações simultâneas e tempo na tela.
pub const NOTIFICATIONS_MAX: usize = 5;
pub const NOTIFICATION_TTL: Duration = Duration::from_secs(6);

/// Entrada de teclado já traduzida pela camada de plataforma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// Tecla pressionada (sem repetição automática).
    KeyDown(Key),
    /// Caractere digitado (só chega com a captura de texto ligada).
    Char(char),
}

/// O que o HUD pede ao runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HudCommand {
    SendChat(String),
    Interact(EntityId),
    Buy { npc: EntityId, item: String },
    Respawn,
}

/// Estado da conexão exibido no canto da tela.
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectionState {
    Connecting,
    Connected,
    Reconnecting { attempt: u32, retry_at: Instant },
    Disconnected(String),
}

/// Tipo de notificação (define a cor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Good,
    Bad,
    Warn,
}

impl NoticeKind {
    fn color(self) -> Rgba {
        match self {
            Self::Info => palette::TEXT,
            Self::Good => palette::GOOD,
            Self::Bad => palette::BAD,
            Self::Warn => palette::WARN,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Notification {
    text: String,
    kind: NoticeKind,
    until: Instant,
}

#[derive(Debug, Clone, PartialEq)]
struct ChatLine {
    at: Instant,
    text: String,
    color: Rgba,
}

/// Nome sobre a cabeça de um boneco.
#[derive(Debug, Clone, PartialEq)]
pub struct Nameplate {
    /// Ponto do mundo onde o nome aparece (acima da cabeça).
    pub world: Vec3,
    pub text: String,
    pub hostile: bool,
}

#[derive(Debug)]
pub struct Hud {
    bindings: KeyBindings,
    connection: ConnectionState,
    server_name: String,
    pvp: String,
    chat: VecDeque<ChatLine>,
    input: Option<String>,
    notifications: VecDeque<Notification>,
    players: Vec<String>,
    show_players: bool,
    show_inventory: bool,
    vitals: Option<Vitals>,
    level: u32,
    experience: u64,
    inventory: Inventory,
    /// Catálogo do servidor (id → nome), recebido no `Welcome`.
    item_names: std::collections::HashMap<String, String>,
    dialogue: Option<Dialogue>,
    interact_target: Option<(EntityId, String)>,
    dead: bool,
    clock: Option<(f32, Weather)>,
    nameplates: Vec<Nameplate>,
}

impl Hud {
    pub fn new(bindings: KeyBindings) -> Self {
        Self {
            bindings,
            connection: ConnectionState::Connecting,
            server_name: String::new(),
            pvp: String::new(),
            chat: VecDeque::new(),
            input: None,
            notifications: VecDeque::new(),
            players: Vec::new(),
            show_players: false,
            show_inventory: false,
            vitals: None,
            level: 0,
            experience: 0,
            inventory: Inventory::default(),
            item_names: std::collections::HashMap::new(),
            dialogue: None,
            interact_target: None,
            dead: false,
            clock: None,
            nameplates: Vec::new(),
        }
    }

    pub fn bindings(&self) -> KeyBindings {
        self.bindings
    }

    // ----- estado vindo do runtime -----

    pub fn set_connection(&mut self, state: ConnectionState) {
        if matches!(
            state,
            ConnectionState::Disconnected(_) | ConnectionState::Reconnecting { .. }
        ) {
            // Sem conexão: janelas que dependem do servidor fecham.
            self.dialogue = None;
            self.interact_target = None;
        }
        self.connection = state;
    }

    pub fn connection(&self) -> &ConnectionState {
        &self.connection
    }

    pub fn set_server(&mut self, name: &str, pvp: &str) {
        self.server_name = name.to_owned();
        self.pvp = pvp.to_owned();
    }

    /// Mensagem de chat de um jogador.
    pub fn chat(&mut self, from: &str, text: &str, now: Instant) {
        self.push_line(format!("{from}: {text}"), palette::TEXT, now);
    }

    /// Mensagens antigas, recebidas ao entrar. Numa reconexão, as que já estão na tela são puladas.
    pub fn chat_history(&mut self, entries: &[hlmp_protocol::ChatEntry], now: Instant) {
        // Só as mais novas: o resto da tela (boas-vindas, regras) precisa continuar visível.
        let skip = entries.len().saturating_sub(CHAT_HISTORY / 2);
        for e in &entries[skip..] {
            let line = format!("{}: {}", e.nickname, e.text);
            if !self.chat.iter().any(|l| l.text == line) {
                self.push_line(line, palette::TEXT, now);
            }
        }
    }

    /// Linha de sistema no chat (avisos do servidor, entradas/saídas).
    pub fn system(&mut self, text: &str, now: Instant) {
        self.push_line(text.to_owned(), palette::GOLD, now);
    }

    fn push_line(&mut self, text: String, color: Rgba, now: Instant) {
        if self.chat.len() == CHAT_HISTORY {
            self.chat.pop_front();
        }
        self.chat.push_back(ChatLine {
            at: now,
            text,
            color,
        });
    }

    /// Notificação temporária no topo da tela.
    pub fn notify(&mut self, text: impl Into<String>, kind: NoticeKind, now: Instant) {
        if self.notifications.len() == NOTIFICATIONS_MAX {
            self.notifications.pop_front();
        }
        self.notifications.push_back(Notification {
            text: text.into(),
            kind,
            until: now + NOTIFICATION_TTL,
        });
    }

    pub fn set_players(&mut self, mut names: Vec<String>) {
        names.sort_by_key(|n| n.to_lowercase());
        self.players = names;
    }

    pub fn set_vitals(&mut self, vitals: Vitals) {
        self.vitals = Some(vitals);
        self.dead = vitals.is_dead();
    }

    pub fn set_progress(&mut self, level: u32, experience: u64) {
        self.level = level;
        self.experience = experience;
    }

    /// Troca o catálogo de itens (nomes exibidos).
    pub fn set_item_names(&mut self, items: &[hlmp_protocol::ItemInfo]) {
        self.item_names = items
            .iter()
            .map(|i| (i.id.clone(), i.name.clone()))
            .collect();
    }

    /// Nome exibido de um item (o id, se o servidor não informou o nome).
    pub fn item_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.item_names.get(id).map_or(id, String::as_str)
    }

    pub fn set_inventory(&mut self, inventory: Inventory) {
        self.inventory = inventory;
    }

    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    pub fn set_dead(&mut self, dead: bool) {
        self.dead = dead;
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    pub fn open_dialogue(&mut self, dialogue: Dialogue) {
        self.dialogue = Some(dialogue);
    }

    pub fn close_dialogue(&mut self) {
        self.dialogue = None;
    }

    pub fn dialogue(&self) -> Option<&Dialogue> {
        self.dialogue.as_ref()
    }

    /// NPC interativo ao alcance (mostra a dica de tecla).
    pub fn set_interact_target(&mut self, target: Option<(EntityId, String)>) {
        self.interact_target = target;
    }

    pub fn set_clock(&mut self, clock: Option<(f32, Weather)>) {
        self.clock = clock;
    }

    pub fn set_nameplates(&mut self, plates: Vec<Nameplate>) {
        self.nameplates = plates;
    }

    /// O HUD quer receber o teclado (chat ou loja aberta): a camada de plataforma deve
    /// segurar as teclas para o jogo não reagir a elas.
    pub fn wants_capture(&self) -> bool {
        self.input.is_some() || self.dialogue.is_some()
    }

    pub fn chat_input(&self) -> Option<&str> {
        self.input.as_deref()
    }

    // ----- teclado -----

    pub fn on_input(&mut self, event: InputEvent, now: Instant) -> Vec<HudCommand> {
        if self.input.is_some() {
            return self.on_chat_input(event, now);
        }
        let InputEvent::KeyDown(key) = event else {
            return Vec::new();
        };
        if self.dialogue.is_some() {
            return self.on_dialogue_key(key);
        }
        let b = self.bindings;
        if key == b.chat {
            if matches!(self.connection, ConnectionState::Connected) {
                self.input = Some(String::new());
            } else {
                self.notify("Sem conexão com o servidor", NoticeKind::Warn, now);
            }
        } else if key == b.players {
            self.show_players = !self.show_players;
        } else if key == b.inventory {
            self.show_inventory = !self.show_inventory;
        } else if key == b.interact {
            if let Some((entity, _)) = &self.interact_target {
                return vec![HudCommand::Interact(*entity)];
            }
        } else if key == b.respawn && self.dead {
            return vec![HudCommand::Respawn];
        }
        Vec::new()
    }

    fn on_chat_input(&mut self, event: InputEvent, now: Instant) -> Vec<HudCommand> {
        let Some(buffer) = self.input.as_mut() else {
            return Vec::new();
        };
        match event {
            InputEvent::Char(c) if !c.is_control() => {
                if buffer.chars().count() < CHAT_MAX {
                    buffer.push(c);
                }
            }
            InputEvent::Char(_) => {}
            InputEvent::KeyDown(Key::BACKSPACE) => {
                buffer.pop();
            }
            InputEvent::KeyDown(Key::ESCAPE) => self.input = None,
            InputEvent::KeyDown(Key::ENTER) => {
                let text = self.input.take().unwrap_or_default();
                if text.trim().is_empty() {
                    return Vec::new();
                }
                match hlmp_protocol::validate::chat(&text) {
                    Ok(clean) => return vec![HudCommand::SendChat(clean)],
                    Err(why) => {
                        self.notify(format!("Mensagem não enviada: {why}"), NoticeKind::Bad, now)
                    }
                }
            }
            InputEvent::KeyDown(_) => {}
        }
        Vec::new()
    }

    fn on_dialogue_key(&mut self, key: Key) -> Vec<HudCommand> {
        let Some(dialogue) = &self.dialogue else {
            return Vec::new();
        };
        if key == Key::ESCAPE || key == self.bindings.interact {
            self.dialogue = None;
            return Vec::new();
        }
        if let Some(n) = key.digit()
            && let Some(offer) = dialogue.shop.get(n - 1)
        {
            return vec![HudCommand::Buy {
                npc: dialogue.entity,
                item: offer.item.clone(),
            }];
        }
        Vec::new()
    }

    // ----- desenho -----

    /// Remove o que expirou.
    pub fn prune(&mut self, now: Instant) {
        self.notifications.retain(|n| n.until > now);
    }

    /// Gera os comandos de desenho deste quadro.
    pub fn frame(&self, now: Instant) -> HudFrame {
        let mut f = HudFrame::default();
        self.draw_status(&mut f, now);
        self.draw_notifications(&mut f, now);
        self.draw_chat(&mut f, now);
        self.draw_side_panels(&mut f);
        self.draw_center(&mut f);
        for plate in &self.nameplates {
            let color = if plate.hostile {
                palette::BAD
            } else {
                palette::TEXT
            };
            f.world_text(plate.world, plate.text.clone(), color);
        }
        f
    }

    fn draw_status(&self, f: &mut HudFrame, now: Instant) {
        let (text, color) = match &self.connection {
            ConnectionState::Connecting => ("Conectando ao servidor...".to_owned(), palette::WARN),
            ConnectionState::Connected => {
                let pvp = if self.pvp.is_empty() {
                    String::new()
                } else {
                    format!(" — PvP: {}", self.pvp)
                };
                (format!("● {}{pvp}", self.server_name), palette::GOOD)
            }
            ConnectionState::Reconnecting { attempt, retry_at } => {
                let secs = retry_at.saturating_duration_since(now).as_secs();
                (
                    format!("Conexão perdida — reconectando (tentativa {attempt}) em {secs} s"),
                    palette::WARN,
                )
            }
            ConnectionState::Disconnected(reason) => {
                (format!("Desconectado: {reason}"), palette::BAD)
            }
        };
        f.rect(12.0, 12.0, 520.0, LINE_HEIGHT * 3.0 + 16.0, palette::PANEL);
        f.text(20.0, 16.0, text, color);
        // Vida, nível e XP: fonte de verdade é o servidor.
        let bar_y = 16.0 + LINE_HEIGHT + 4.0;
        if let Some(v) = self.vitals {
            let frac = if v.max_health > 0.0 {
                (v.health / v.max_health).clamp(0.0, 1.0)
            } else {
                0.0
            };
            f.rect(20.0, bar_y, 240.0, 14.0, palette::HEALTH_BACK);
            f.rect(20.0, bar_y, 240.0 * frac, 14.0, palette::HEALTH);
            f.text(
                270.0,
                bar_y - 3.0,
                format!("{:.0}/{:.0}", v.health.max(0.0), v.max_health),
                palette::TEXT,
            );
        }
        let mut line = format!(
            "Nível {} — {} XP — {} ouro",
            self.level, self.experience, self.inventory.gold
        );
        if let Some((hour, weather)) = self.clock {
            let (h, m) = crate::sync::clock::hours_minutes(hour);
            line.push_str(&format!(" — {h:02}:{m:02} {}", weather.label()));
        }
        f.text(20.0, bar_y + LINE_HEIGHT, line, palette::MUTED);
    }

    fn draw_notifications(&self, f: &mut HudFrame, now: Instant) {
        let width = 520.0;
        let x = (VIRTUAL_WIDTH - width) / 2.0;
        let mut y = 90.0;
        for n in self.notifications.iter().filter(|n| n.until > now) {
            f.rect(x, y, width, LINE_HEIGHT + 8.0, palette::PANEL);
            f.text(x + 10.0, y + 4.0, n.text.clone(), n.kind.color());
            y += LINE_HEIGHT + 12.0;
        }
    }

    fn draw_chat(&self, f: &mut HudFrame, now: Instant) {
        let open = self.input.is_some();
        let lines: Vec<&ChatLine> = if open {
            self.chat.iter().rev().take(CHAT_VISIBLE_OPEN).collect()
        } else {
            self.chat
                .iter()
                .rev()
                .take(CHAT_VISIBLE_CLOSED)
                .filter(|l| now.saturating_duration_since(l.at) < CHAT_FADE)
                .collect()
        };
        let x = 20.0;
        // Acima do minimapa do jogo, que ocupa o canto inferior esquerdo.
        let bottom = VIRTUAL_HEIGHT - 290.0;
        let width = 640.0;
        let rows = lines.len() + usize::from(open);
        if rows == 0 {
            return;
        }
        let height = LINE_HEIGHT * rows as f32 + 10.0;
        let top = bottom - height;
        f.rect(x - 8.0, top, width, height, palette::PANEL);
        for (i, line) in lines.iter().rev().enumerate() {
            f.text(
                x,
                top + 4.0 + LINE_HEIGHT * i as f32,
                line.text.clone(),
                line.color,
            );
        }
        if let Some(input) = &self.input {
            let y = top + 4.0 + LINE_HEIGHT * lines.len() as f32;
            f.text(x, y, format!("> {input}_"), palette::GOLD);
        }
    }

    fn draw_side_panels(&self, f: &mut HudFrame) {
        let x = VIRTUAL_WIDTH - 300.0;
        let mut y = 120.0;
        if self.show_players {
            let mut lines: Vec<(String, Rgba)> = self
                .players
                .iter()
                .take(30)
                .map(|n| (n.clone(), palette::TEXT))
                .collect();
            if self.players.len() > 30 {
                lines.push((
                    format!("... e mais {}", self.players.len() - 30),
                    palette::MUTED,
                ));
            }
            if lines.is_empty() {
                lines.push(("Só você por aqui".into(), palette::MUTED));
            }
            let title = format!("Jogadores ({})", self.players.len() + 1);
            y += f.panel(x, y, 280.0, &title, &lines) + 10.0;
        }
        if self.show_inventory {
            let mut lines: Vec<(String, Rgba)> =
                vec![(format!("{} ouro", self.inventory.gold), palette::GOLD)];
            lines.extend(self.inventory.items.iter().take(30).map(|s| {
                (
                    format!("{} ×{}", self.item_name(&s.item), s.quantity),
                    palette::TEXT,
                )
            }));
            f.panel(x, y, 280.0, "Inventário", &lines);
        }
    }

    fn draw_center(&self, f: &mut HudFrame) {
        let b = self.bindings;
        if let Some(d) = &self.dialogue {
            let mut lines: Vec<(String, Rgba)> =
                d.lines.iter().map(|l| (l.clone(), palette::TEXT)).collect();
            if !d.shop.is_empty() {
                lines.push((String::new(), palette::TEXT));
                for (i, offer) in d.shop.iter().take(9).enumerate() {
                    let stock = offer
                        .stock
                        .map(|s| format!(" (estoque {s})"))
                        .unwrap_or_default();
                    lines.push((
                        format!("{}. {} — {} ouro{stock}", i + 1, offer.name, offer.price),
                        palette::GOLD,
                    ));
                }
            }
            let hint = if d.shop.is_empty() {
                "Esc fecha".to_owned()
            } else {
                format!(
                    "1–9 compra · Esc fecha · você tem {} ouro",
                    self.inventory.gold
                )
            };
            lines.push((hint, palette::MUTED));
            f.panel(560.0, 300.0, 800.0, &d.name, &lines);
            return;
        }
        if self.dead {
            let text = format!("Você foi derrotado — [{}] reaparecer", b.respawn.label());
            f.rect(660.0, 480.0, 600.0, LINE_HEIGHT + 16.0, palette::PANEL);
            f.text(680.0, 488.0, text, palette::BAD);
            return;
        }
        if let Some((_, name)) = &self.interact_target {
            let text = format!("[{}] Falar com {name}", b.interact.label());
            f.rect(760.0, 760.0, 400.0, LINE_HEIGHT + 10.0, palette::PANEL);
            f.text(775.0, 765.0, text, palette::GOLD);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::draw::DrawCmd;
    use hlmp_protocol::{ItemStack, ShopOffer};

    fn hud() -> Hud {
        let mut h = Hud::new(KeyBindings::default());
        h.set_connection(ConnectionState::Connected);
        h
    }

    fn texts(f: &HudFrame) -> Vec<String> {
        f.commands
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { text, .. } | DrawCmd::WorldText { text, .. } => Some(text.clone()),
                DrawCmd::Rect { .. } => None,
            })
            .collect()
    }

    fn type_text(h: &mut Hud, s: &str, now: Instant) {
        for c in s.chars() {
            assert!(h.on_input(InputEvent::Char(c), now).is_empty());
        }
    }

    #[test]
    fn chat_open_type_send() {
        let now = Instant::now();
        let mut h = hud();
        let b = h.bindings();
        assert!(!h.wants_capture());
        h.on_input(InputEvent::KeyDown(b.chat), now);
        assert!(h.wants_capture());
        type_text(&mut h, "olá!x", now);
        h.on_input(InputEvent::KeyDown(Key::BACKSPACE), now);
        assert_eq!(h.chat_input(), Some("olá!"));
        let cmds = h.on_input(InputEvent::KeyDown(Key::ENTER), now);
        assert_eq!(cmds, vec![HudCommand::SendChat("olá!".into())]);
        assert!(!h.wants_capture());
    }

    #[test]
    fn chat_escape_and_empty_send_nothing() {
        let now = Instant::now();
        let mut h = hud();
        let b = h.bindings();
        h.on_input(InputEvent::KeyDown(b.chat), now);
        type_text(&mut h, "rascunho", now);
        assert!(h.on_input(InputEvent::KeyDown(Key::ESCAPE), now).is_empty());
        assert!(h.chat_input().is_none());
        h.on_input(InputEvent::KeyDown(b.chat), now);
        type_text(&mut h, "   ", now);
        assert!(h.on_input(InputEvent::KeyDown(Key::ENTER), now).is_empty());
    }

    #[test]
    fn chat_respects_max_length_and_needs_connection() {
        let now = Instant::now();
        let mut h = hud();
        let b = h.bindings();
        h.on_input(InputEvent::KeyDown(b.chat), now);
        for _ in 0..CHAT_MAX + 50 {
            h.on_input(InputEvent::Char('a'), now);
        }
        assert_eq!(h.chat_input().unwrap().chars().count(), CHAT_MAX);
        h.on_input(InputEvent::KeyDown(Key::ESCAPE), now);

        h.set_connection(ConnectionState::Disconnected("x".into()));
        h.on_input(InputEvent::KeyDown(b.chat), now);
        assert!(h.chat_input().is_none());
    }

    #[test]
    fn toggles_interact_and_respawn() {
        let now = Instant::now();
        let mut h = hud();
        let b = h.bindings();
        assert!(h.on_input(InputEvent::KeyDown(b.interact), now).is_empty());
        h.set_interact_target(Some((7, "Lojista".into())));
        assert_eq!(
            h.on_input(InputEvent::KeyDown(b.interact), now),
            vec![HudCommand::Interact(7)]
        );
        assert!(texts(&h.frame(now)).iter().any(|t| t.contains("Lojista")));
        assert!(h.on_input(InputEvent::KeyDown(b.respawn), now).is_empty());
        h.set_vitals(Vitals {
            health: 0.0,
            max_health: 100.0,
        });
        assert!(h.is_dead());
        assert_eq!(
            h.on_input(InputEvent::KeyDown(b.respawn), now),
            vec![HudCommand::Respawn]
        );
        h.on_input(InputEvent::KeyDown(b.players), now);
        h.set_players(vec!["Zé".into(), "ana".into()]);
        let t = texts(&h.frame(now));
        assert!(t.iter().any(|t| t == "Jogadores (3)"));
        assert!(t.iter().any(|t| t.contains("derrotado")));
    }

    #[test]
    fn dialogue_shop_buys_by_number_and_closes() {
        let now = Instant::now();
        let mut h = hud();
        h.open_dialogue(Dialogue {
            entity: 3,
            name: "Lojista".into(),
            lines: vec!["Bem-vindo!".into()],
            shop: vec![ShopOffer {
                item: "pocao".into(),
                name: "Poção".into(),
                price: 10,
                stock: Some(2),
            }],
        });
        assert!(h.wants_capture());
        let t = texts(&h.frame(now));
        assert!(
            t.iter()
                .any(|t| t.contains("1. Poção — 10 ouro (estoque 2)"))
        );
        assert_eq!(
            h.on_input(InputEvent::KeyDown(Key(0x31)), now),
            vec![HudCommand::Buy {
                npc: 3,
                item: "pocao".into()
            }]
        );
        assert!(
            h.on_input(InputEvent::KeyDown(Key(0x35)), now).is_empty(),
            "oferta 5 não existe"
        );
        h.on_input(InputEvent::KeyDown(Key::ESCAPE), now);
        assert!(h.dialogue().is_none());
    }

    #[test]
    fn notifications_expire_and_are_bounded() {
        let now = Instant::now();
        let mut h = hud();
        for i in 0..10 {
            h.notify(format!("n{i}"), NoticeKind::Info, now);
        }
        let t = texts(&h.frame(now));
        assert!(!t.iter().any(|t| t == "n0"));
        assert!(t.iter().any(|t| t == "n9"));
        let later = now + NOTIFICATION_TTL + Duration::from_millis(1);
        h.prune(later);
        assert!(!texts(&h.frame(later)).iter().any(|t| t.starts_with('n')));
    }

    #[test]
    fn closed_chat_fades_old_lines() {
        let now = Instant::now();
        let mut h = hud();
        h.chat("Ana", "oi", now);
        assert!(texts(&h.frame(now)).iter().any(|t| t == "Ana: oi"));
        let later = now + CHAT_FADE + Duration::from_secs(1);
        assert!(!texts(&h.frame(later)).iter().any(|t| t == "Ana: oi"));
        let b = h.bindings();
        h.on_input(InputEvent::KeyDown(b.chat), later);
        assert!(
            texts(&h.frame(later)).iter().any(|t| t == "Ana: oi"),
            "aberto mostra histórico"
        );
    }

    #[test]
    fn status_shows_reconnection_and_inventory() {
        let now = Instant::now();
        let mut h = hud();
        h.set_connection(ConnectionState::Reconnecting {
            attempt: 2,
            retry_at: now + Duration::from_secs(4),
        });
        assert!(
            texts(&h.frame(now))
                .iter()
                .any(|t| t.contains("tentativa 2"))
        );
        h.set_inventory(Inventory {
            gold: 42,
            items: vec![ItemStack {
                item: "varinha".into(),
                quantity: 1,
            }],
        });
        let b = h.bindings();
        h.on_input(InputEvent::KeyDown(b.inventory), now);
        let t = texts(&h.frame(now));
        assert!(t.iter().any(|t| t == "varinha ×1"));
        assert!(t.iter().any(|t| t.contains("42 ouro")));
    }

    #[test]
    fn inventory_uses_item_names_from_server() {
        let now = Instant::now();
        let mut h = hud();
        h.set_item_names(&[hlmp_protocol::ItemInfo {
            id: "seda_de_aranha".into(),
            name: "Seda de aranha".into(),
        }]);
        assert_eq!(h.item_name("seda_de_aranha"), "Seda de aranha");
        assert_eq!(h.item_name("desconhecido"), "desconhecido");
        h.set_inventory(Inventory {
            gold: 0,
            items: vec![ItemStack {
                item: "seda_de_aranha".into(),
                quantity: 3,
            }],
        });
        let b = h.bindings();
        h.on_input(InputEvent::KeyDown(b.inventory), now);
        assert!(
            texts(&h.frame(now))
                .iter()
                .any(|t| t == "Seda de aranha ×3")
        );
    }

    #[test]
    fn nameplates_become_world_text() {
        let now = Instant::now();
        let mut h = hud();
        h.set_nameplates(vec![Nameplate {
            world: Vec3::new(1.0, 2.0, 3.0),
            text: "Ana".into(),
            hostile: false,
        }]);
        assert!(
            h.frame(now)
                .commands
                .iter()
                .any(|c| matches!(c, DrawCmd::WorldText { text, .. } if text == "Ana"))
        );
    }
}
