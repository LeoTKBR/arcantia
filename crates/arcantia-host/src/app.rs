//! Interface do painel do servidor (tema bruxo).
//!
//! Abas: **Painel** (iniciar/parar, endereço para divulgar, rede, saves, conteúdo),
//! **Jogadores** (lista virtualizada com busca, ordenação, expulsar e banir), **Moderação**
//! (aviso global, banimentos, convites), **Chat** (registro do chat global), **Mods** (estado,
//! ligar/desligar, recarregar), **Mapa** (editor do mapa do servidor, `map_editor`),
//! **Desempenho** (métricas locais com histórico curto), **Configurações** (server.toml) e
//! **Registro** (log).
//! Fechar a janela com o servidor ligado salva todos e desliga com segurança antes de sair.

use std::path::PathBuf;
use std::sync::mpsc as std_mpsc;

use arcantia_protocol::{PvpMode, ServerStatus};
use arcantia_server::net::reach::{Outlook, Reachability, Scope};
use arcantia_ui::art::{App, Art};
use arcantia_ui::widgets::{self, Status};
use arcantia_ui::{Icon, theme};
use eframe::egui::{self, RichText};
use tokio::sync::mpsc;

use crate::chat::ChatTab;
use crate::controller::{self, Command, Event, RunInfo};
use crate::logbuf::LogBuffer;
use crate::map_editor::MapTab;
use crate::metrics::History;
use crate::moderation::{BanForm, ModerationTab};
use crate::mods::ModsTab;
use crate::players::{PlayerList, RowAction};
use crate::settings::{self, SettingsForm};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Dashboard,
    Players,
    Moderation,
    Chat,
    Mods,
    Map,
    Performance,
    Settings,
    Log,
}

#[derive(Debug)]
enum Phase {
    Stopped,
    Starting,
    Running(Box<RunInfo>),
    Stopping,
    Failed(String),
}

pub struct HostApp {
    _runtime: tokio::runtime::Runtime,
    commands: mpsc::UnboundedSender<Command>,
    events: std_mpsc::Receiver<Event>,
    art: Art,
    log: LogBuffer,
    config_path: PathBuf,
    tab: Tab,
    phase: Phase,
    status: Option<ServerStatus>,
    network: Option<Reachability>,
    players: PlayerList,
    history: History,
    moderation: ModerationTab,
    chat: ChatTab,
    mods: ModsTab,
    map: MapTab,
    /// Janela de banimento aberta pela lista de jogadores.
    ban_dialog: Option<BanForm>,
    /// Resultado da última ação de administração (aparece no rodapé).
    admin_message: Option<(bool, String)>,
    form: Option<SettingsForm>,
    form_message: Option<(bool, String)>,
    notice: Option<String>,
    quitting: bool,
}

impl HostApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        runtime: tokio::runtime::Runtime,
        config_path: PathBuf,
        log: LogBuffer,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        let (commands, events) =
            controller::spawn(&runtime, config_path.clone(), cc.egui_ctx.clone());
        let mut app = Self {
            _runtime: runtime,
            commands,
            events,
            art: Art::load(&cc.egui_ctx, App::Server),
            log,
            config_path,
            tab: Tab::Dashboard,
            phase: Phase::Stopped,
            status: None,
            network: None,
            players: PlayerList::default(),
            history: History::default(),
            moderation: ModerationTab::default(),
            chat: ChatTab::default(),
            mods: ModsTab::default(),
            map: MapTab::default(),
            ban_dialog: None,
            admin_message: None,
            form: None,
            form_message: None,
            notice: None,
            quitting: false,
        };
        app.reload_form();
        app
    }

    fn reload_form(&mut self) {
        match arcantia_server::ServerConfig::load_or_create(&self.config_path) {
            Ok((c, _)) => {
                let mut form = SettingsForm::from_config(&c);
                form.relative_to(&arcantia_server::config::base_dir(&self.config_path));
                self.form = Some(form);
                self.form_message = None;
            }
            Err(e) => self.form_message = Some((true, format!("{e:#}"))),
        }
    }

    fn send(&self, cmd: Command) {
        let _ = self.commands.send(cmd);
    }

    fn drain(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.events.try_recv() {
            match ev {
                Event::Starting => self.phase = Phase::Starting,
                Event::Started(info) => {
                    self.phase = Phase::Running(info);
                    self.notice = None;
                    self.history.clear();
                    self.map.server_started();
                }
                Event::Map(event) => self.map.receive(event),
                Event::Network(now) => self.network = Some(*now),
                Event::Failed(e) => self.phase = Phase::Failed(e),
                Event::Live {
                    status,
                    players,
                    sample,
                } => {
                    self.status = Some(status);
                    self.players.set_players(players);
                    self.history.push(sample);
                }
                Event::Moderation { bans, invites } => {
                    self.moderation.bans = bans;
                    self.moderation.invites = invites;
                    self.moderation.loaded = true;
                }
                Event::Chat { result, older } => self.chat.receive(result, older),
                Event::Mods(view) => self.mods.view = Some(*view),
                Event::ModsDone(result) => {
                    self.mods.waiting = false;
                    self.mods.message = Some(match result {
                        Ok(m) => (false, m),
                        Err(e) => (true, e),
                    });
                }
                Event::InviteCreated(invite) => self.moderation.new_invite = Some(invite),
                Event::Admin(result) => {
                    let message = match result {
                        Ok(m) => (false, m),
                        Err(e) => (true, e),
                    };
                    self.moderation.message = Some(message.clone());
                    self.admin_message = Some(message);
                }
                Event::Saved(n) => {
                    self.notice = Some(format!("Save manual concluído ({n} jogadores)."))
                }
                Event::Stopped => {
                    self.phase = Phase::Stopped;
                    self.status = None;
                    self.network = None;
                    self.players.clear();
                    self.moderation.clear();
                    self.chat.clear();
                    self.ban_dialog = None;
                    if self.quitting {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
    }

    fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running(_))
    }

    fn tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (tab, icon, label) in [
                (Tab::Dashboard, Icon::Crystal, "Painel"),
                (Tab::Players, Icon::Hat, "Jogadores"),
                (Tab::Moderation, Icon::Shield, "Moderação"),
                (Tab::Chat, Icon::Scroll, "Chat"),
                (Tab::Mods, Icon::Potion, "Mods"),
                (Tab::Map, Icon::Scroll, "Mapa"),
                (Tab::Performance, Icon::Wand, "Desempenho"),
                (Tab::Settings, Icon::Potion, "Configurações"),
                (Tab::Log, Icon::Scroll, "Registro"),
            ] {
                let selected = self.tab == tab;
                let text = RichText::new(label).color(if selected {
                    theme::GOLD
                } else {
                    theme::PARCHMENT
                });
                let button = match self.art.icon(icon) {
                    Some(t) => egui::Button::image_and_text(
                        egui::Image::from_texture((t.id(), egui::Vec2::splat(18.0))),
                        text,
                    ),
                    None => egui::Button::new(text),
                }
                .selected(selected);
                if ui.add(button).clicked() {
                    self.tab = tab;
                }
            }
        });
    }

    fn dashboard(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Estado + botão principal
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                match &self.phase {
                    Phase::Stopped => widgets::status_line(ui, Status::Off, "Servidor parado"),
                    Phase::Starting => {
                        widgets::status_line(
                            ui,
                            Status::Pending,
                            "Iniciando (conteúdo, MySQL, mundo)...",
                        );
                        ui.spinner();
                    }
                    Phase::Running(_) => widgets::status_line(ui, Status::Ok, "Servidor no ar"),
                    Phase::Stopping => {
                        widgets::status_line(ui, Status::Pending, "Salvando e desligando...");
                        ui.spinner();
                    }
                    Phase::Failed(_) => widgets::status_line(ui, Status::Error, "Falha ao iniciar"),
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let running = self.is_running();
                    let idle = matches!(self.phase, Phase::Stopped | Phase::Failed(_));
                    if running {
                        if widgets::primary_button(
                            ui,
                            &self.art,
                            Icon::Shield,
                            "PARAR SERVIDOR",
                            true,
                        )
                        .clicked()
                        {
                            self.phase = Phase::Stopping;
                            self.send(Command::Stop);
                        }
                    } else if widgets::primary_button(
                        ui,
                        &self.art,
                        Icon::Wand,
                        "INICIAR SERVIDOR",
                        idle,
                    )
                    .clicked()
                    {
                        self.send(Command::Start);
                    }
                });
            });
            if let Phase::Failed(e) = &self.phase {
                ui.colored_label(theme::CURSE, e);
                widgets::hint(ui, "Veja a aba Registro para detalhes.");
            }
        });

        let Phase::Running(info) = &self.phase else {
            ui.add_space(8.0);
            widgets::hint(ui, format!("Configuração: {}", self.config_path.display()));
            return;
        };
        let info = info.clone();

        ui.add_space(6.0);
        ui.columns(2, |cols| {
            // Como os jogadores entram
            widgets::section(&mut cols[0], &self.art, Icon::Crystal, "Como entrar");
            widgets::card(&mut cols[0], |ui| {
                match &self.network {
                    Some(network) => {
                        if network_card(ui, network) {
                            self.send(Command::CheckNetwork);
                        }
                    }
                    None => widgets::status_line(ui, Status::Pending, "Verificando a rede..."),
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Certificado:");
                    ui.monospace(short(&info.fingerprint));
                    if ui.small_button("Copiar").clicked() {
                        ctx.copy_text(info.fingerprint.clone());
                    }
                });
            });

            // Mundo
            widgets::section(&mut cols[1], &self.art, Icon::Hat, "Mundo");
            widgets::card(&mut cols[1], |ui| {
                match &self.status {
                    Some(s) => {
                        ui.label(
                            RichText::new(format!(
                                "{} / {} bruxos online",
                                s.players_online, s.max_players
                            ))
                            .size(20.0)
                            .color(theme::GOLD),
                        );
                        let pvp = s.rules.pvp;
                        let pvp_status = match pvp {
                            PvpMode::NoPvp => Status::Ok,
                            PvpMode::Pvp => Status::Warn,
                            PvpMode::PvpEnforced => Status::Error,
                        };
                        widgets::status_line(
                            ui,
                            pvp_status,
                            format!("{} — {}", pvp.label(), pvp.description()),
                        );
                        if pvp.rewards_kills() {
                            widgets::hint(ui, s.rules.kill_xp_label());
                        }
                        widgets::hint(ui, format!("Rates: {}", s.rules.rates_label()));
                        widgets::status_line(
                            ui,
                            if s.registration_open {
                                Status::Ok
                            } else {
                                Status::Off
                            },
                            if s.registration_open {
                                if s.invite_required {
                                    "Cadastro com código de convite"
                                } else {
                                    "Cadastro aberto"
                                }
                            } else {
                                "Cadastro fechado"
                            },
                        );
                    }
                    None => {
                        ui.spinner();
                    }
                }
                ui.add_space(4.0);
                ui.label(format!(
                    "Conteúdo: {} criaturas · {} NPCs · {} spawns",
                    info.creatures, info.npcs, info.spawns
                ));
            });

            widgets::section(&mut cols[1], &self.art, Icon::Potion, "Saves");
            widgets::card(&mut cols[1], |ui| {
                let p = &info.persistence;
                ui.label(format!(
                    "Automático a cada {}  ·  login {}  ·  logout {}  ·  desligar {}",
                    interval(p.autosave_interval_secs),
                    yes(p.save_on_login),
                    yes(p.save_on_logout),
                    yes(p.save_on_shutdown)
                ));
                if ui.button("💾 Salvar todos agora").clicked() {
                    self.send(Command::SaveNow);
                }
                if let Some(n) = &self.notice {
                    ui.colored_label(theme::POTION, n);
                }
            });
        });
    }

    fn players_tab(&mut self, ui: &mut egui::Ui) {
        widgets::section(ui, &self.art, Icon::Hat, "Jogadores online");
        if !self.is_running() {
            widgets::hint(ui, "Inicie o servidor para ver os jogadores.");
            return;
        }
        if let Some((err, m)) = &self.admin_message {
            ui.colored_label(if *err { theme::CURSE } else { theme::POTION }, m);
        }
        match self.players.show(ui) {
            Some(RowAction::Kick(id)) => self.send(Command::Kick(id)),
            Some(RowAction::Ban {
                account_id,
                nickname,
            }) => self.ban_dialog = Some(BanForm::for_player(account_id, nickname)),
            None => {}
        }
    }

    /// Janela modal de banimento aberta por uma linha da lista de jogadores.
    fn ban_dialog(&mut self, ctx: &egui::Context) {
        let Some(form) = &mut self.ban_dialog else {
            return;
        };
        let mut close = false;
        let mut command = None;
        let modal = egui::Modal::new(egui::Id::unique("ban_dialog")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(RichText::new("Banir jogador").heading().color(theme::GOLD));
            ui.add_space(4.0);
            form.fields(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let ready = form.command();
                if ui
                    .add_enabled(
                        ready.is_ok(),
                        egui::Button::new(RichText::new("Banir").color(theme::CURSE)),
                    )
                    .clicked()
                {
                    command = ready.ok();
                }
                if ui.button("Cancelar").clicked() {
                    close = true;
                }
            });
            widgets::hint(
                ui,
                "O jogador é removido do mundo e não consegue entrar de novo.",
            );
        });
        if modal.should_close() {
            close = true;
        }
        if let Some(cmd) = command {
            self.send(cmd);
            close = true;
        }
        if close {
            self.ban_dialog = None;
        }
    }

    fn moderation_tab(&mut self, ui: &mut egui::Ui) {
        let invite_required = match &self.phase {
            Phase::Running(info) => info.invite_required,
            _ => false,
        };
        let commands = self.moderation.show(
            ui,
            &self.art,
            self.is_running(),
            invite_required,
            arcantia_server::now_unix(),
        );
        for cmd in commands {
            self.send(cmd);
        }
    }

    fn performance_tab(&mut self, ui: &mut egui::Ui) {
        widgets::section(ui, &self.art, Icon::Wand, "Desempenho");
        let Phase::Running(info) = &self.phase else {
            widgets::hint(ui, "Inicie o servidor para ver as métricas.");
            return;
        };
        widgets::hint(
            ui,
            "Medições locais dos últimos minutos (atualiza a cada 2 s). Nada sai desta máquina.",
        );
        let Some(latest) = self.history.latest() else {
            ui.spinner();
            return;
        };
        let m = &latest.metrics;
        let budget_ms = 1000.0 / f32::from(info.tick_rate.max(1));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    widgets::stat_tile(ui, m.players.to_string(), "jogadores online");
                    widgets::stat_tile(
                        ui,
                        format!("{} / {}", m.entities_alive, m.entities_total),
                        "criaturas e NPCs vivos",
                    );
                    widgets::stat_tile(ui, format!("{:.2} ms", m.tick_avg_ms), "tick médio");
                    widgets::stat_tile(ui, format!("{:.2} ms", m.tick_max_ms), "tick máximo");
                    widgets::stat_tile(
                        ui,
                        format!("{:.0}/s", latest.datagrams_per_sec()),
                        "datagramas enviados",
                    );
                    widgets::stat_tile(
                        ui,
                        format!("{:.0}/s", latest.messages_per_sec()),
                        "mensagens enviadas",
                    );
                    widgets::stat_tile(
                        ui,
                        m.slow_disconnects.to_string(),
                        "desconexões por lentidão",
                    );
                    widgets::stat_tile(ui, interval(m.uptime_secs.max(1)), "no ar há");
                    widgets::stat_tile(ui, m.tick.to_string(), "tick atual");
                });
                ui.add_space(6.0);
                let step = self.history.step_secs();
                let players = self.history.series(|s| s.metrics.players as f32);
                let tick_avg = self.history.series(|s| s.metrics.tick_avg_ms);
                let tick_max = self.history.series(|s| s.metrics.tick_max_ms);
                let datagrams = self.history.series(|s| s.datagrams_per_sec());
                let messages = self.history.series(|s| s.messages_per_sec());
                ui.columns(2, |cols| {
                    widgets::Sparkline {
                        title: "Jogadores online",
                        unit: "",
                        values: &players,
                        step_secs: step,
                        reference: None,
                        decimals: 0,
                    }
                    .show(&mut cols[0]);
                    widgets::Sparkline {
                        title: "Tick médio",
                        unit: "ms",
                        values: &tick_avg,
                        step_secs: step,
                        reference: Some((budget_ms, "orçamento")),
                        decimals: 2,
                    }
                    .show(&mut cols[1]);
                    widgets::Sparkline {
                        title: "Tick máximo",
                        unit: "ms",
                        values: &tick_max,
                        step_secs: step,
                        reference: Some((budget_ms, "orçamento")),
                        decimals: 2,
                    }
                    .show(&mut cols[0]);
                    widgets::Sparkline {
                        title: "Datagramas enviados",
                        unit: "/s",
                        values: &datagrams,
                        step_secs: step,
                        reference: None,
                        decimals: 0,
                    }
                    .show(&mut cols[1]);
                    widgets::Sparkline {
                        title: "Mensagens de controle enviadas",
                        unit: "/s",
                        values: &messages,
                        step_secs: step,
                        reference: None,
                        decimals: 0,
                    }
                    .show(&mut cols[0]);
                });
                widgets::hint(
                    ui,
                    format!(
                        "Orçamento do tick: {budget_ms:.1} ms ({} ticks/s). Tick acima disso \
                         atrasa o mundo para todos.",
                        info.tick_rate
                    ),
                );
            });
    }

    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        widgets::section(ui, &self.art, Icon::Potion, "Configurações do servidor");
        widgets::hint(
            ui,
            format!(
                "Arquivo: {}  ·  as mudanças valem ao reiniciar o servidor.",
                self.config_path.display()
            ),
        );
        let Some(form) = &mut self.form else {
            if let Some((_, m)) = &self.form_message {
                ui.colored_label(theme::CURSE, m);
            }
            return;
        };
        let mut save = false;
        let mut reload = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Geral").color(theme::GOLD));
                egui::Grid::new("geral").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label("Nome");
                    ui.text_edit_singleline(&mut form.name);
                    ui.end_row();
                    ui.label("Mensagem de boas-vindas");
                    ui.text_edit_singleline(&mut form.motd);
                    ui.end_row();
                    ui.label("Máximo de jogadores");
                    ui.add(egui::DragValue::new(&mut form.max_players).range(1..=u16::MAX).speed(10));
                    ui.end_row();
                    ui.label("Cadastro aberto");
                    ui.checkbox(&mut form.registration_open, "");
                    ui.end_row();
                    ui.label("Código de convite");
                    ui.add(egui::TextEdit::singleline(&mut form.invite_code).hint_text("vazio = sem código fixo"));
                    ui.end_row();
                    ui.label("Só com convite");
                    ui.checkbox(&mut form.invite_only, "")
                        .on_hover_text("Exige um convite de uso único (aba Moderação) ou o código fixo acima.");
                    ui.end_row();
                    ui.label("Assinatura do certificado");
                    egui::ComboBox::from_id_salt("tls_signature")
                        .selected_text(form.tls_signature.to_string())
                        .show_ui(ui, |ui| {
                            for alg in [
                                arcantia_server::config::CertAlgorithm::EcdsaP256,
                                arcantia_server::config::CertAlgorithm::MlDsa65,
                            ] {
                                ui.selectable_value(&mut form.tls_signature, alg, alg.to_string());
                            }
                        })
                        .response
                        .on_hover_text("Vale só para um certificado novo: apague data\\tls para trocar (a impressão digital muda).");
                    ui.end_row();
                    ui.label("Abrir portas no roteador");
                    ui.checkbox(&mut form.upnp, "automaticamente (UPnP, NAT-PMP, PCP)");
                    ui.end_row();
                    ui.label("Descobrir o IP público");
                    ui.checkbox(&mut form.discover_public_ip, "")
                        .on_hover_text("Pergunta a servidores STUN (Cloudflare e Google). Nada sobre o servidor ou os jogadores é enviado.");
                    ui.end_row();
                    ui.label("Endereço público");
                    ui.add(egui::TextEdit::singleline(&mut form.public_address).hint_text("vazio = descobrir"))
                        .on_hover_text(
                            "Só se você usa um domínio ou um túnel (playit.gg, Localtonet...).\n\
                             host:porta, ou host:porta/host:porta se o túnel der um endereço para \
                             UDP (jogo) e outro para TCP (contas).",
                        );
                    ui.end_row();
                    ui.label("Pasta do mapa");
                    ui.add(egui::TextEdit::singleline(&mut form.map_dir).hint_text("mapa"))
                        .on_hover_text(
                            "Onde ficam os arquivos do mapa do servidor (map_dir). Relativa à pasta \
                             do server.toml. A aba Mapa grava mundo.toml nela; os outros .toml da \
                             pasta são camadas escritas à mão.",
                        );
                    ui.end_row();
                });
                widgets::hint(ui, "Mundo público único: não há salas. Cada jogador recebe só quem está por perto.");
            });
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Combate e progressão").color(theme::GOLD));
                ui.horizontal(|ui| {
                    for mode in PvpMode::ALL {
                        ui.radio_value(&mut form.pvp_mode, mode, mode.label());
                    }
                });
                widgets::hint(ui, form.pvp_mode.description());
                egui::Grid::new("pvp").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label("Limite de níveis acima (PvP Enforced)");
                    ui.add_enabled(
                        form.pvp_mode.rewards_kills(),
                        egui::DragValue::new(&mut form.pvp_max_level_diff).range(0..=1000),
                    )
                    .on_hover_text(
                        "Quantos níveis acima do matador a vítima pode estar para o abate render \
                         experiência. 0 = sem limite.",
                    );
                    ui.end_row();
                    ui.label("Nível máximo");
                    ui.add(egui::DragValue::new(&mut form.max_level).range(1..=1000));
                    ui.end_row();
                    ui.label("XP do nível 1");
                    ui.add(egui::DragValue::new(&mut form.level_xp_base).range(1..=1_000_000))
                        .on_hover_text("A barra de cada nível vai de 0 até este valor × nível².");
                    ui.end_row();
                    ui.label("Alcance de visão (m)");
                    ui.add(egui::DragValue::new(&mut form.view_distance_m).range(10.0..=10_000.0).speed(5.0));
                    ui.end_row();
                    ui.label("Jogadores visíveis por vez");
                    ui.add(egui::DragValue::new(&mut form.max_visible_players).range(1..=1000));
                    ui.end_row();
                    ui.label("Criaturas/NPCs visíveis por vez");
                    ui.add(egui::DragValue::new(&mut form.max_visible_entities).range(1..=1000));
                    ui.end_row();
                    ui.label("Ouro inicial");
                    ui.add(egui::DragValue::new(&mut form.starting_gold).range(0..=1_000_000_000_000u64).speed(10));
                    ui.end_row();
                    ui.label("IA das criaturas");
                    ui.checkbox(&mut form.simulate_creatures, "criaturas perseguem e atacam");
                    ui.end_row();
                });
                widgets::hint(ui, "Sem a IA, as criaturas ficam paradas no ponto de spawn (bom para testes).");
                egui::CollapsingHeader::new("Liberado no jogo para todos").show(ui, |ui| {
                    widgets::hint(ui, "Menus, feitiços de uso geral e viagens que o modo história só abriria com as missões. Um nome por linha.");
                    egui::ScrollArea::vertical().id_salt("game_unlocks").max_height(220.0).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut form.game_unlocks).desired_width(f32::INFINITY));
                    });
                });
            });
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Rates").color(theme::GOLD));
                egui::Grid::new("rates").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    for (label, rate, range) in [
                        ("Experiência", &mut form.rates.exp, 0.0..=1000.0),
                        ("Saque (itens e ouro)", &mut form.rates.loot, 0.0..=100.0),
                        ("Spawn (velocidade de renascer)", &mut form.rates.spawn, 0.01..=100.0),
                    ] {
                        ui.label(label);
                        ui.add(egui::DragValue::new(rate).range(range).speed(0.05).max_decimals(2).suffix("x"));
                        ui.end_row();
                    }
                });
                widgets::hint(ui, "1x = normal. A experiência vale para criaturas e abates. Acima de 1x no PvP Enforced, dois jogadores combinados conseguem subir derrotando um ao outro.");
            });
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Chat global").color(theme::GOLD));
                egui::Grid::new("chat").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label("Mensagens antigas ao entrar");
                    ui.add(egui::DragValue::new(&mut form.chat.history_on_join).range(0..=arcantia_protocol::CHAT_HISTORY_MAX));
                    ui.end_row();
                    ui.label("Limite por jogador");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut form.chat.flood_max_messages).range(1..=100));
                        ui.label("mensagens a cada");
                        ui.add(egui::DragValue::new(&mut form.chat.flood_window_secs).range(1..=3600).suffix(" s"));
                    });
                    ui.end_row();
                    ui.label("Guardar por (dias)");
                    ui.add(egui::DragValue::new(&mut form.chat.retention_days).range(0..=36_500));
                    ui.end_row();
                });
                widgets::hint(ui, "0 dias = guardar para sempre. As mensagens ficam no banco e aparecem na aba Chat.");
            });
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Mods").color(theme::GOLD));
                egui::Grid::new("mods").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label("Carregar mods");
                    ui.checkbox(&mut form.mods.enabled, "");
                    ui.end_row();
                    ui.label("Ler recursos package.json");
                    ui.checkbox(&mut form.mods.compat, "")
                        .on_hover_text(
                            "Formato com bloco \"mafiahub\": só os scripts de servidor e só a parte mais \
                             usada da API. Conferir se a licença de cada recurso permite o uso é \
                             responsabilidade sua.",
                        );
                    ui.end_row();
                    ui.label("Limites de cada mod");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut form.mods.time_limit_ms).range(5..=1000).suffix(" ms"));
                        ui.label("por evento e");
                        ui.add(egui::DragValue::new(&mut form.mods.memory_mb).range(8..=1024).suffix(" MB"));
                    });
                    ui.end_row();
                    ui.label("Início dos comandos no chat");
                    ui.add(egui::TextEdit::singleline(&mut form.mods.command_prefix).char_limit(3).desired_width(40.0));
                    ui.end_row();
                });
                widgets::hint(ui, "Permissões e administradores dos mods: seção [mods] do server.toml.");
            });
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Vida e reaparecimento").color(theme::GOLD));
                egui::Grid::new("vida").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label("Vida no nível 1");
                    ui.add(egui::DragValue::new(&mut form.player_base_health).range(1.0..=1_000_000.0).speed(5.0));
                    ui.end_row();
                    ui.label("Vida a mais por nível");
                    ui.add(egui::DragValue::new(&mut form.player_health_per_level).range(0.0..=100_000.0).speed(1.0));
                    ui.end_row();
                    ui.label("Regeneração (vida/s fora de combate)");
                    ui.add(egui::DragValue::new(&mut form.player_regen_per_sec).range(0.0..=100_000.0).speed(0.5));
                    ui.end_row();
                    ui.label("Espera para reaparecer (s)");
                    ui.add(egui::DragValue::new(&mut form.respawn_secs).range(0..=3600));
                    ui.end_row();
                    ui.label("Proteção após reaparecer (s)");
                    ui.add(egui::DragValue::new(&mut form.respawn_protection_secs).range(0..=600));
                    ui.end_row();
                    ui.label("Onde reaparece");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut form.respawn_fixed, false, "onde caiu");
                        ui.radio_value(&mut form.respawn_fixed, true, "ponto fixo");
                    });
                    ui.end_row();
                    if form.respawn_fixed {
                        ui.label("Ponto fixo (x, y, z em m)");
                        ui.horizontal(|ui| {
                            for v in &mut form.respawn_point_m {
                                ui.add(egui::DragValue::new(v).range(-20_000.0..=20_000.0).speed(1.0));
                            }
                        });
                        ui.end_row();
                    }
                });
                widgets::hint(ui, "Vida máxima = vida no nível 1 + (nível − 1) × vida por nível. Durante a proteção o jogador não recebe dano.");
            });
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Mundo: relógio e clima").color(theme::GOLD));
                egui::Grid::new("mundo").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label("Duração do dia (min reais)");
                    ui.add(egui::DragValue::new(&mut form.day_length_minutes).range(0.0..=10_080.0).speed(1.0));
                    ui.end_row();
                    ui.label("Hora ao ligar o servidor");
                    ui.add(egui::DragValue::new(&mut form.start_hour).range(0.0..=23.99).speed(0.25).suffix(" h"));
                    ui.end_row();
                    ui.label("Clima ao ligar");
                    egui::ComboBox::from_id_salt("start_weather")
                        .selected_text(form.start_weather.label())
                        .show_ui(ui, |ui| {
                            for w in arcantia_protocol::Weather::ALL {
                                ui.selectable_value(&mut form.start_weather, w, w.label());
                            }
                        });
                    ui.end_row();
                    ui.label("Clima dinâmico");
                    ui.checkbox(&mut form.dynamic_weather, "sortear o clima de tempos em tempos");
                    ui.end_row();
                    ui.label("Trocar o clima a cada (min)");
                    ui.add_enabled(form.dynamic_weather, egui::DragValue::new(&mut form.weather_change_minutes).range(1..=10_080));
                    ui.end_row();
                });
                widgets::hint(ui, "Duração 0 = relógio parado na hora inicial. Com o clima dinâmico desligado, o clima inicial fica fixo.");
                ui.add_enabled_ui(form.dynamic_weather, |ui| {
                    ui.label("Chance de cada clima (pesos; 0 = nunca)");
                    let total = form.weather_weights.total().max(1);
                    egui::Grid::new("clima").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
                        for w in arcantia_protocol::Weather::ALL {
                            let weight = settings::weight_mut(&mut form.weather_weights, w);
                            let pct = f64::from(*weight) * 100.0 / total as f64;
                            ui.label(w.label());
                            ui.add(egui::DragValue::new(weight).range(0..=1_000_000));
                            widgets::hint(ui, format!("{pct:.0}%"));
                            ui.end_row();
                        }
                    });
                });
            });
            widgets::card(ui, |ui| {
                ui.label(RichText::new("Saves").color(theme::GOLD));
                egui::Grid::new("saves").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                    ui.label("Save automático a cada (min)");
                    ui.add(egui::DragValue::new(&mut form.autosave_minutes).range(1..=1440));
                    ui.end_row();
                    ui.label("Salvar ao entrar");
                    ui.checkbox(&mut form.save_on_login, "");
                    ui.end_row();
                    ui.label("Salvar ao sair");
                    ui.checkbox(&mut form.save_on_logout, "");
                    ui.end_row();
                    ui.label("Salvar ao desligar");
                    ui.checkbox(&mut form.save_on_shutdown, "");
                    ui.end_row();
                    ui.label("Histórico de saves (dias)");
                    ui.add(egui::DragValue::new(&mut form.history_retention_days).range(1..=3650));
                    ui.end_row();
                });
            });
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, &self.art, Icon::Scroll, "SALVAR CONFIGURAÇÕES", true).clicked() {
                    save = true;
                }
                if ui.button("Descartar alterações").clicked() {
                    reload = true;
                }
            });
            if let Some((err, m)) = &self.form_message {
                ui.colored_label(if *err { theme::CURSE } else { theme::POTION }, m);
            }
        });
        if save {
            let result = form.save(&self.config_path);
            self.form_message = Some(match result {
                Ok(()) if self.is_running() => {
                    (false, "Salvo. Reinicie o servidor para aplicar.".into())
                }
                Ok(()) => (false, "Salvo.".into()),
                Err(e) => (true, format!("{e:#}")),
            });
        }
        if reload {
            self.reload_form();
        }
    }

    fn chat_tab(&mut self, ui: &mut egui::Ui) {
        widgets::section(ui, &self.art, Icon::Scroll, "Chat global");
        if !self.is_running() {
            widgets::hint(ui, "Inicie o servidor para ver o registro do chat.");
            return;
        }
        if let Some(cmd) = self.chat.show(ui, arcantia_server::now_unix()) {
            self.send(cmd);
        }
    }

    fn log_tab(&mut self, ui: &mut egui::Ui) {
        widgets::section(ui, &self.art, Icon::Scroll, "Registro");
        let lines = self.log.snapshot();
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for line in &lines {
                    let color = if line.contains("ERROR") {
                        theme::CURSE
                    } else if line.contains("WARN") {
                        theme::EMBER
                    } else {
                        theme::MIST
                    };
                    ui.label(RichText::new(line).monospace().color(color));
                }
            });
    }
}

impl eframe::App for HostApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain(&ctx);

        // Fechar a janela com o mapa alterado: pergunta antes (aba Mapa).
        if ctx.input(|i| i.viewport().close_requested()) && !self.map.allow_close() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.tab = Tab::Map;
        }
        // Fechar a janela com o servidor ligado: salva e desliga antes.
        if ctx.input(|i| i.viewport().close_requested())
            && self.map.allow_close()
            && matches!(
                self.phase,
                Phase::Running(_) | Phase::Starting | Phase::Stopping
            )
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.quitting {
                self.quitting = true;
                self.phase = Phase::Stopping;
                self.send(Command::Stop);
            }
        }

        egui::Panel::top("banner").show(ui, |ui| {
            let subtitle = match &self.phase {
                Phase::Running(info) => format!("{} — no ar", info.name),
                Phase::Stopping if self.quitting => {
                    "Salvando e desligando antes de fechar...".into()
                }
                _ => "Painel do servidor".into(),
            };
            widgets::banner(ui, &self.art, "ARCANTIA", &subtitle);
            ui.add_space(4.0);
            self.tabs(ui);
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Dashboard => {
                egui::ScrollArea::vertical().show(ui, |ui| self.dashboard(ui));
            }
            Tab::Players => self.players_tab(ui),
            Tab::Moderation => self.moderation_tab(ui),
            Tab::Chat => self.chat_tab(ui),
            Tab::Mods => {
                if let Some(cmd) = self.mods.show(ui, &self.art) {
                    self.send(cmd);
                }
            }
            Tab::Map => {
                let running = self.is_running();
                for cmd in self.map.show(ui, &self.art, running) {
                    self.send(Command::Map(cmd));
                }
            }
            Tab::Performance => self.performance_tab(ui),
            Tab::Settings => self.settings_tab(ui),
            Tab::Log => self.log_tab(ui),
        });
        self.ban_dialog(&ctx);
        if self.is_running() || matches!(self.phase, Phase::Starting | Phase::Stopping) {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }
}

/// Endereço para divulgar, situação da rede e o que falta fazer. Devolve se pediram para verificar
/// de novo.
fn network_card(ui: &mut egui::Ui, network: &Reachability) -> bool {
    match network.share() {
        Some((address, scope)) => {
            ui.label(format!("Endereço para divulgar ({scope}):"));
            ui.horizontal_wrapped(|ui| {
                let color = match scope {
                    Scope::Internet | Scope::Announced => theme::GOLD,
                    Scope::Vpn(_) | Scope::Lan => theme::EMBER,
                };
                ui.label(RichText::new(&address).size(20.0).strong().color(color));
                if ui.button("Copiar").clicked() {
                    ui.ctx().copy_text(address);
                }
            });
        }
        None if network.outlook == Outlook::Checking => {}
        None => {
            ui.colored_label(theme::EMBER, "Esta máquina está sem rede.");
        }
    }
    let status = match network.outlook {
        Outlook::Checking => Status::Pending,
        Outlook::Open | Outlook::Likely => Status::Ok,
        Outlook::Unknown | Outlook::AnnouncedSilent => Status::Warn,
        Outlook::NeedsPorts | Outlook::BehindNat => Status::Error,
    };
    widgets::status_line(ui, status, network.headline());
    let steps = network.steps();
    if !steps.is_empty() {
        let open = !matches!(network.outlook, Outlook::Likely);
        egui::CollapsingHeader::new("O que fazer")
            .default_open(open)
            .show(ui, |ui| {
                for step in &steps {
                    ui.label(RichText::new(format!("• {step}")).small());
                }
            });
    }
    let mut again = false;
    ui.horizontal(|ui| {
        let label = if network.busy {
            "Verificando..."
        } else {
            "Verificar de novo"
        };
        again = ui
            .add_enabled(!network.busy, egui::Button::new(label))
            .clicked();
        if let Some(gateway) = network.gateway.filter(|_| !steps.is_empty())
            && ui.button("Abrir página do roteador").clicked()
        {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(format!("http://{gateway}")));
        }
    });
    for (who, address) in network.alternatives() {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{who}:"));
            ui.monospace(&address);
            if ui.small_button("Copiar").clicked() {
                ui.ctx().copy_text(address);
            }
        });
    }
    ui.label(format!("O servidor usa {}.", network.ports));
    again
}

fn short(fp: &str) -> String {
    if fp.len() > 20 {
        format!("{}…{}", &fp[..10], &fp[fp.len() - 10..])
    } else {
        fp.to_owned()
    }
}

fn yes(v: bool) -> &'static str {
    if v { "sim" } else { "não" }
}

pub(crate) fn interval(secs: u64) -> String {
    match secs {
        s if s >= 3600 && s % 3600 == 0 => format!("{} h", s / 3600),
        s if s >= 3600 => format!("{} h {} min", s / 3600, (s % 3600) / 60),
        s if s >= 60 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}
