//! Interface egui da aba Mapa: barra de ferramentas, canvas, painel lateral (inspetor, lista,
//! problemas, ao vivo, importação, fundo) e barra de estado. Fina por cima da lógica pura de
//! `map_editor`; fala com o servidor só por [`MapCommand`].

mod canvas;
mod inspector;
mod panels;

use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use arcantia_protocol::{NativeObject, PlayerId};
use arcantia_server::content::ContentPack;
use arcantia_server::map::{MapFile, MapPack};
use arcantia_server::world::map::{LiveView, MapApplied};
use arcantia_ui::widgets::{self, Status};
use arcantia_ui::{Art, Icon, theme};
use eframe::egui::{self, Key, Modifiers, RichText};

use super::backend::{Loaded, MapCommand, MapEvent};
use super::clip::Clip;
use super::doc::{self, Category, Ref, TakenIds};
use super::handles::Handle;
use super::history::Document;
use super::import::{ConvertOptions, ConvertTo};
use super::prefs::{MapPrefs, PrefsFile};
use super::select::{self, Mode};
use super::validate::{self, Problem, Target};
use super::view::{self, View};

/// Intervalo entre pedidos da visão ao vivo (s): ~2 Hz.
const LIVE_EVERY: f64 = 0.5;
/// Espera da importação do jogo antes de desistir (o servidor desiste em 60 s).
const EXPORT_TIMEOUT_SECS: f64 = 60.0;
/// Intervalo mínimo entre duas validações (s).
const VALIDATE_EVERY: f64 = 0.25;

/// Camadas que dá para ligar e desligar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    Category(Category),
    /// Outros arquivos da pasta do mapa (só leitura).
    Other,
    /// Objetos nativos importados do jogo.
    Imported,
    Players,
    Entities,
    Background,
    Grid,
}

impl Layer {
    fn all() -> impl Iterator<Item = Layer> {
        Category::ALL.into_iter().map(Layer::Category).chain([
            Layer::Other,
            Layer::Imported,
            Layer::Players,
            Layer::Entities,
            Layer::Background,
            Layer::Grid,
        ])
    }

    fn label(self) -> &'static str {
        match self {
            Layer::Category(c) => c.label(),
            Layer::Other => "Outras camadas (só leitura)",
            Layer::Imported => "Nativos importados",
            Layer::Players => "Jogadores ao vivo",
            Layer::Entities => "Criaturas/NPCs ao vivo",
            Layer::Background => "Imagem de fundo",
            Layer::Grid => "Grade",
        }
    }

    /// Nome gravado nas preferências.
    fn key(self) -> String {
        match self {
            Layer::Category(c) => format!("{c:?}"),
            other => format!("{other:?}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Measure,
    Create(Category),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Inspector,
    List,
    Problems,
    Live,
    Import,
    Background,
}

impl Side {
    const ALL: [Side; 6] = [
        Side::Inspector,
        Side::List,
        Side::Problems,
        Side::Live,
        Side::Import,
        Side::Background,
    ];

    fn label(self) -> &'static str {
        match self {
            Side::Inspector => "Inspetor",
            Side::List => "Lista",
            Side::Problems => "Problemas",
            Side::Live => "Ao vivo",
            Side::Import => "Importar",
            Side::Background => "Fundo",
        }
    }
}

/// Arrasto em andamento no canvas.
#[derive(Debug, Clone)]
enum Drag {
    /// Movendo a seleção: ponto do mundo onde começou e as posições originais.
    Move {
        origin: [f32; 2],
        start: Vec<(Ref, [f32; 3])>,
        /// Posição original da entrada agarrada (é ela que encaixa na grade).
        anchor: [f32; 3],
    },
    Handle {
        target: Ref,
        handle: Handle,
    },
    /// Caixa de seleção (mundo). `natives` = seleciona os nativos importados.
    Box {
        from: [f32; 2],
        to: [f32; 2],
        mode: Mode,
        natives: bool,
    },
    Pan,
    Measure,
}

/// Confirmações pendentes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Confirm {
    /// Recarregar com alterações não salvas.
    Reload,
    /// Salvar com problemas (o servidor não sobe com um mapa inválido).
    SaveWithProblems,
    /// Fechar o painel com alterações não salvas.
    Close,
}

/// O que foi lido para editar.
struct Data {
    pack: MapPack,
    /// Outras camadas somadas (cache de `pack.other_layers()`).
    other: MapFile,
    content: Option<ContentPack>,
    content_error: Option<String>,
    from_server: bool,
    doc: Document,
    /// Itens do conteúdo: (id, rótulo).
    items: Vec<(String, String)>,
    /// Criaturas e NPCs: (id, rótulo).
    entities: Vec<(String, String)>,
}

impl Data {
    fn new(loaded: Loaded) -> Self {
        let other = loaded.pack.other_layers();
        let doc = Document::new(loaded.pack.editor_map(), loaded.pack.editor_path());
        let (items, entities) = match &loaded.content {
            Some(c) => (
                c.items
                    .values()
                    .map(|i| (i.id.clone(), format!("{} ({})", i.name, i.id)))
                    .collect(),
                c.creatures
                    .values()
                    .map(|e| (e.id.clone(), format!("{} — criatura ({})", e.name, e.id)))
                    .chain(
                        c.npcs
                            .values()
                            .map(|e| (e.id.clone(), format!("{} — NPC ({})", e.name, e.id))),
                    )
                    .collect(),
            ),
            None => (Vec::new(), Vec::new()),
        };
        Self {
            pack: loaded.pack,
            other,
            content: loaded.content,
            content_error: loaded.content_error,
            from_server: loaded.from_server,
            doc,
            items,
            entities,
        }
    }

    fn taken(&self) -> TakenIds {
        TakenIds::collect(&[&self.other, &self.doc.map], self.content.as_ref())
    }

    /// Arquivo de onde vem a entrada `r` das outras camadas.
    fn other_source(&self, r: Ref) -> Option<PathBuf> {
        let editor = self.pack.editor_path();
        let mut index = r.index;
        for source in self.pack.sources.iter().filter(|s| s.path != editor) {
            let n = r.kind.len(&source.map);
            if index < n {
                return Some(source.path.clone());
            }
            index -= n;
        }
        None
    }
}

/// Importação do jogo.
#[derive(Debug)]
struct ImportState {
    player: Option<PlayerId>,
    radius_m: f32,
    /// Pedido em andamento: jogador, apelido e quando começou.
    pending: Option<(PlayerId, String, f64)>,
    natives: Vec<NativeObject>,
    selected: BTreeSet<usize>,
    class: Option<String>,
    text: String,
    filtered: Vec<usize>,
    filter_dirty: bool,
    convert: ConvertTo,
    options: ConvertOptions,
    error: Option<String>,
}

impl Default for ImportState {
    fn default() -> Self {
        Self {
            player: None,
            radius_m: 100.0,
            pending: None,
            natives: Vec::new(),
            selected: BTreeSet::new(),
            class: None,
            text: String::new(),
            filtered: Vec::new(),
            filter_dirty: true,
            convert: ConvertTo::Prop,
            options: ConvertOptions::default(),
            error: None,
        }
    }
}

/// Calibração em andamento: dois cliques na imagem + coordenadas do mundo.
#[derive(Debug, Clone, Default)]
struct Wizard {
    /// Pixels da imagem escolhidos.
    image: [Option<[f32; 2]>; 2],
    /// Coordenadas do mundo digitadas (m).
    world_m: [[f32; 2]; 2],
    /// Qual ponto o próximo clique no canvas marca.
    picking: Option<usize>,
    mirror: bool,
}

/// Imagem de fundo decodificada (textura e tamanho original em px) ou o erro.
type DecodedImage = Result<(egui::ColorImage, [f32; 2]), String>;

/// Imagem de fundo carregada.
#[derive(Default)]
struct BackgroundState {
    path_input: String,
    texture: Option<egui::TextureHandle>,
    /// Tamanho da imagem original (px).
    size: [f32; 2],
    loaded: Option<PathBuf>,
    loading: Option<std::sync::mpsc::Receiver<DecodedImage>>,
    error: Option<String>,
    wizard: Option<Wizard>,
}

impl std::fmt::Debug for BackgroundState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackgroundState")
            .field("loaded", &self.loaded)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// Lista de entradas (cache do filtro).
#[derive(Debug, Default)]
struct ListState {
    text: String,
    category: Option<Category>,
    include_other: bool,
    /// (editor?, ref)
    rows: Vec<(bool, Ref)>,
    key: Option<(u64, String, Option<Category>, bool)>,
}

/// Aba Mapa.
pub struct MapTab {
    requested: bool,
    loading: bool,
    load_error: Option<String>,
    data: Option<Data>,
    view: View,
    fitted: bool,
    tool: Tool,
    selection: BTreeSet<Ref>,
    /// Entrada de outra camada clicada (inspetor só leitura).
    other_pick: Option<Ref>,
    drag: Option<Drag>,
    clip: Option<Clip>,
    hidden: BTreeSet<Layer>,
    show_legend: bool,
    snap: bool,
    snap_m: f32,
    problems: Vec<Problem>,
    needs_validation: bool,
    last_validation: f64,
    side: Side,
    list: ListState,
    live: LiveView,
    live_pending: bool,
    last_live: f64,
    follow: Option<PlayerId>,
    import: ImportState,
    bg: BackgroundState,
    prefs_path: Option<PathBuf>,
    prefs_file: PrefsFile,
    prefs: MapPrefs,
    message: Option<(bool, String)>,
    /// Revisão que está sendo gravada.
    saving: Option<u64>,
    publishing: bool,
    applied: Option<MapApplied>,
    publish_errors: Vec<String>,
    confirm: Option<Confirm>,
    /// O "salvar mesmo assim" publica em seguida.
    confirm_publish: bool,
    measure: Option<([f32; 2], [f32; 2])>,
    cursor: Option<[f32; 2]>,
    /// Ponto do mundo do último clique direito.
    menu_at: [f32; 2],
    out: Vec<MapCommand>,
    running: bool,
    close_approved: bool,
    clock: f64,
}

impl std::fmt::Debug for MapTab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapTab")
            .field("loaded", &self.data.is_some())
            .field("selection", &self.selection.len())
            .finish_non_exhaustive()
    }
}

impl Default for MapTab {
    fn default() -> Self {
        Self {
            requested: false,
            loading: false,
            load_error: None,
            data: None,
            view: View::default(),
            fitted: false,
            tool: Tool::Select,
            selection: BTreeSet::new(),
            other_pick: None,
            drag: None,
            clip: None,
            hidden: BTreeSet::new(),
            show_legend: true,
            snap: false,
            snap_m: 1.0,
            problems: Vec::new(),
            needs_validation: false,
            last_validation: f64::NEG_INFINITY,
            side: Side::Inspector,
            list: ListState::default(),
            live: LiveView::default(),
            live_pending: false,
            last_live: f64::NEG_INFINITY,
            follow: None,
            import: ImportState::default(),
            bg: BackgroundState::default(),
            prefs_path: PrefsFile::default_path(),
            prefs_file: PrefsFile::default(),
            prefs: MapPrefs::default(),
            message: None,
            saving: None,
            publishing: false,
            applied: None,
            publish_errors: Vec::new(),
            confirm: None,
            confirm_publish: false,
            measure: None,
            cursor: None,
            menu_at: [0.0; 2],
            out: Vec::new(),
            running: false,
            close_approved: false,
            clock: 0.0,
        }
    }
}

impl MapTab {
    /// Há alterações não salvas no mapa.
    pub fn is_dirty(&self) -> bool {
        self.data.as_ref().is_some_and(|d| d.doc.has_changes())
    }

    /// Antes de fechar o painel: `true` = pode fechar; `false` = mostra a confirmação.
    pub fn allow_close(&mut self) -> bool {
        if self.close_approved || !self.is_dirty() {
            return true;
        }
        self.confirm = Some(Confirm::Close);
        false
    }

    /// O servidor acabou de subir: relê o mapa (conteúdo em vigor) se nada foi alterado.
    pub fn server_started(&mut self) {
        if self.requested && !self.is_dirty() {
            self.request_load();
        }
    }

    fn request_load(&mut self) {
        self.requested = true;
        self.loading = true;
        self.out.push(MapCommand::Load);
    }

    /// Resposta do controlador.
    pub fn receive(&mut self, event: MapEvent) {
        match event {
            MapEvent::Loaded(result) => {
                self.loading = false;
                match *result {
                    Ok(loaded) => {
                        let dir = loaded.pack.dir.clone();
                        self.data = Some(Data::new(loaded));
                        self.selection.clear();
                        self.other_pick = None;
                        self.drag = None;
                        self.load_error = None;
                        self.needs_validation = true;
                        self.list.key = None;
                        self.load_prefs(&dir);
                    }
                    Err(e) => self.load_error = Some(e),
                }
            }
            MapEvent::Saved(result) => {
                let revision = self.saving.take();
                match result {
                    Ok(path) => {
                        if let (Some(d), Some(rev)) = (&mut self.data, revision) {
                            d.doc.mark_saved_as(rev);
                        }
                        self.message =
                            Some((false, format!("Mapa gravado em {}.", path.display())));
                    }
                    Err(e) => {
                        // "Salvar e publicar" não publica se a gravação falhou.
                        self.publishing = false;
                        self.message = Some((true, format!("Não foi possível gravar: {e}")));
                    }
                }
            }
            MapEvent::Published(result) => {
                self.publishing = false;
                match result {
                    Ok(applied) => {
                        self.applied = Some(applied);
                        self.publish_errors.clear();
                        self.message =
                            Some((false, format!("Publicado: {}.", applied_text(&applied))));
                    }
                    Err(errors) => {
                        self.message = Some((
                            true,
                            format!("O servidor recusou o mapa ({} problemas).", errors.len()),
                        ));
                        self.publish_errors = errors;
                    }
                }
            }
            MapEvent::Live(view) => {
                self.live_pending = false;
                self.live = *view;
                if let Some(id) = self.follow
                    && let Some(p) = self.live.players.iter().find(|p| p.player_id == id)
                {
                    self.view.center = [p.position.x, p.position.y];
                }
                // Jogador da importação saiu do servidor.
                if let Some((id, nick, _)) = &self.import.pending
                    && !self.live.players.iter().any(|p| p.player_id == *id)
                {
                    self.import.error =
                        Some(format!("{nick} saiu do servidor: importação cancelada."));
                    self.import.pending = None;
                    self.out.push(MapCommand::CancelExport);
                }
            }
            MapEvent::Exported(result) => {
                let Some((_, nick, _)) = self.import.pending.take() else {
                    return;
                };
                match result {
                    Ok(natives) => {
                        self.import.error = None;
                        self.message = Some((
                            false,
                            format!(
                                "{} objetos do jogo importados em volta de {nick}.",
                                natives.len()
                            ),
                        ));
                        self.import.natives = natives;
                        self.import.selected.clear();
                        self.import.class = None;
                        self.import.filter_dirty = true;
                        self.hidden.remove(&Layer::Imported);
                    }
                    Err(e) => self.import.error = Some(format!("Importação falhou: {e}")),
                }
            }
            MapEvent::Teleported(text) => self.message = Some((false, text)),
        }
    }

    fn load_prefs(&mut self, map_dir: &std::path::Path) {
        if let Some(path) = &self.prefs_path {
            self.prefs_file = PrefsFile::load(path);
        }
        self.prefs = self.prefs_file.for_map(map_dir);
        self.snap = self.prefs.snap;
        self.snap_m = self.prefs.snap_m.clamp(0.01, 10_000.0);
        let hidden: Vec<String> = self.prefs.hidden.clone();
        self.hidden = Layer::all().filter(|l| hidden.contains(&l.key())).collect();
        if let Some(bg) = &self.prefs.background {
            self.bg.path_input = bg.path.display().to_string();
            if self.bg.loaded.as_ref() != Some(&bg.path) {
                let path = bg.path.clone();
                self.load_background(path);
            }
        } else {
            self.bg.texture = None;
            self.bg.loaded = None;
        }
    }

    fn save_prefs(&mut self) {
        let Some(dir) = self.data.as_ref().map(|d| d.pack.dir.clone()) else {
            return;
        };
        self.prefs.snap = self.snap;
        self.prefs.snap_m = self.snap_m;
        self.prefs.hidden = self.hidden.iter().map(|l| l.key()).collect();
        self.prefs_file.set_for_map(&dir, self.prefs.clone());
        if let Some(path) = &self.prefs_path
            && let Err(e) = self.prefs_file.save(path)
        {
            self.message = Some((true, format!("Preferências do mapa não gravadas: {e}")));
        }
    }

    fn visible(&self, layer: Layer) -> bool {
        !self.hidden.contains(&layer)
    }

    /// Passo do encaixe (cm; 0 = sem encaixe).
    fn snap_step(&self) -> f32 {
        if self.snap { self.snap_m * 100.0 } else { 0.0 }
    }

    /// Confirma o que mudou no documento como um passo do histórico.
    fn commit(&mut self, label: &str, merge: Option<u64>) {
        let now = self.clock;
        if let Some(d) = &mut self.data
            && d.doc.commit(label, merge, now)
        {
            self.needs_validation = true;
        }
    }

    fn prune_selection(&mut self) {
        if let Some(d) = &self.data {
            let map = &d.doc.map;
            self.selection.retain(|r| r.index < r.kind.len(map));
        }
    }

    fn undo(&mut self) {
        if let Some(d) = &mut self.data
            && d.doc.undo()
        {
            self.needs_validation = true;
            self.drag = None;
            self.prune_selection();
        }
    }

    fn redo(&mut self) {
        if let Some(d) = &mut self.data
            && d.doc.redo()
        {
            self.needs_validation = true;
            self.drag = None;
            self.prune_selection();
        }
    }

    fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        if let Some(d) = &mut self.data {
            doc::remove(&mut d.doc.map, &self.selection);
        }
        let n = self.selection.len();
        self.selection.clear();
        self.commit(&format!("apagar {n}"), None);
    }

    fn copy_selection(&mut self, ctx: &egui::Context) {
        let Some(d) = &self.data else { return };
        if let Some(clip) = Clip::copy(&d.doc.map, &self.selection) {
            ctx.copy_text(clip.to_toml());
            self.message = Some((false, format!("{} entradas copiadas.", clip.entries.len())));
            self.clip = Some(clip);
        }
    }

    /// Cola `clip` em `at` (mundo; `None` = no mesmo lugar + um passo, como duplicar).
    fn paste(&mut self, clip: Clip, at: Option<[f32; 2]>, label: &str) {
        let Some(d) = &mut self.data else { return };
        let mut taken = d.taken();
        let at = at.map(|p| {
            let step = if self.snap { self.snap_m * 100.0 } else { 0.0 };
            [view::snap(p[0], step), view::snap(p[1], step)]
        });
        let created = clip.paste(&mut d.doc.map, at, &mut taken);
        self.selection = created.into_iter().collect();
        self.commit(label, None);
    }

    fn duplicate_selection(&mut self) {
        let Some(d) = &self.data else { return };
        let Some(clip) = Clip::copy(&d.doc.map, &self.selection) else {
            return;
        };
        let step = if self.snap {
            self.snap_m * 100.0
        } else {
            200.0
        };
        let at = [clip.anchor[0] + step, clip.anchor[1] + step];
        self.paste(clip, Some(at), "duplicar");
    }

    /// Cria uma entrada nova em `at` (encaixada, se o encaixe estiver ligado), seleciona e
    /// confirma.
    fn create(&mut self, category: Category, at: [f32; 3]) {
        if self.create_entry(category, at, true).is_some() {
            self.commit(&format!("criar {}", category.label().to_lowercase()), None);
        }
    }

    /// Cria e seleciona, sem confirmar no histórico.
    fn create_entry(&mut self, category: Category, at: [f32; 3], snap: bool) -> Option<Ref> {
        let step = if snap { self.snap_step() } else { 0.0 };
        let d = self.data.as_mut()?;
        let mut taken = d.taken();
        let at = view::snap_point(at, step);
        let entry = doc::new_entry(category, at, &mut taken, d.content.as_ref(), &d.doc.map);
        let r = entry.push_into(&mut d.doc.map);
        self.selection = [r].into();
        self.other_pick = None;
        self.side = Side::Inspector;
        Some(r)
    }

    /// Move a seleção por `delta` (cm, no plano).
    fn nudge(&mut self, delta: [f32; 2]) {
        if self.selection.is_empty() {
            return;
        }
        if let Some(d) = &mut self.data {
            for &r in &self.selection {
                if let Some(mut p) = doc::position(&d.doc.map, r) {
                    p[0] += delta[0];
                    p[1] += delta[1];
                    doc::set_position(&mut d.doc.map, r, p);
                }
            }
        }
        self.commit(
            "mover com as setas",
            Some(merge_key(&("setas", &self.selection))),
        );
    }

    /// Seleciona e centraliza.
    fn focus(&mut self, target: Target) {
        let Some(d) = &self.data else { return };
        let (map, r) = match target {
            Target::Editor(r) => {
                self.selection = [r].into();
                self.other_pick = None;
                (&d.doc.map, r)
            }
            Target::Other(r) => {
                self.selection.clear();
                self.other_pick = Some(r);
                (&d.other, r)
            }
        };
        if let Some(p) = doc::position(map, r) {
            self.view.center = [p[0], p[1]];
            self.view.zoom = self.view.zoom.max(0.05);
        }
        self.side = Side::Inspector;
    }

    /// Enquadra tudo (`all`) ou a seleção.
    fn frame(&mut self, all: bool, size: [f32; 2]) {
        let Some(d) = &self.data else { return };
        let bounds = if all || self.selection.is_empty() {
            let mut b = select::bounds(&d.doc.map, doc::all_refs(&d.doc.map));
            if let Some((min, max)) = select::bounds(&d.other, doc::all_refs(&d.other)) {
                b = Some(match b {
                    Some((a, c)) => (
                        [a[0].min(min[0]), a[1].min(min[1])],
                        [c[0].max(max[0]), c[1].max(max[1])],
                    ),
                    None => (min, max),
                });
            }
            b
        } else {
            select::bounds(&d.doc.map, self.selection.iter().copied())
        };
        if let Some((min, max)) = bounds {
            self.view.fit(min, max, size);
        }
    }

    /// Salvar (e publicar em seguida, se pedido). Com problemas, pergunta antes: grava, mas
    /// não publica.
    fn save(&mut self, publish: bool) {
        self.commit("editar", None);
        self.validate_now();
        if !self.problems.is_empty() {
            self.confirm = Some(Confirm::SaveWithProblems);
            self.confirm_publish = publish;
            return;
        }
        self.save_now(publish && self.running);
    }

    fn save_now(&mut self, publish: bool) {
        let Some(d) = &self.data else { return };
        self.saving = Some(d.doc.revision());
        self.out.push(MapCommand::Save {
            path: d.doc.path.clone(),
            map: Box::new(d.doc.map.clone()),
            publish: publish.then(|| Box::new(d.pack.with_editor(&d.doc.map))),
        });
        self.publishing |= publish;
    }

    fn publish(&mut self) {
        self.commit("editar", None);
        self.validate_now();
        let Some(d) = &self.data else { return };
        if !self.problems.is_empty() || !self.running {
            self.side = Side::Problems;
            return;
        }
        self.publishing = true;
        self.out.push(MapCommand::Publish(Box::new(
            d.pack.with_editor(&d.doc.map),
        )));
    }

    fn validate_now(&mut self) {
        self.needs_validation = true;
        self.last_validation = f64::NEG_INFINITY;
        self.revalidate();
    }

    fn revalidate(&mut self) {
        if !self.needs_validation || self.clock - self.last_validation < VALIDATE_EVERY {
            return;
        }
        if let Some(d) = &self.data {
            self.problems = validate::problems(&d.other, &d.doc.map, d.content.as_ref());
        }
        self.needs_validation = false;
        self.last_validation = self.clock;
    }

    /// Desenha a aba. Devolve os pedidos para o controlador.
    pub fn show(&mut self, ui: &mut egui::Ui, art: &Art, running: bool) -> Vec<MapCommand> {
        let ctx = ui.ctx().clone();
        self.clock = ctx.input(|i| i.time);
        if self.running && !running {
            self.live = LiveView::default();
            self.live_pending = false;
            self.follow = None;
            if self.import.pending.take().is_some() {
                self.import.error = Some("O servidor parou: importação cancelada.".into());
            }
        }
        self.running = running;
        if !self.requested {
            self.request_load();
        }
        self.poll_background(&ctx);
        if running && !self.live_pending && self.clock - self.last_live >= LIVE_EVERY {
            self.live_pending = true;
            self.last_live = self.clock;
            self.out.push(MapCommand::Live);
        }
        if let Some((_, nick, since)) = &self.import.pending
            && self.clock - since > EXPORT_TIMEOUT_SECS + 5.0
        {
            self.import.error = Some(format!(
                "{nick} não respondeu a tempo: o mod dele está atualizado?"
            ));
            self.import.pending = None;
            self.out.push(MapCommand::CancelExport);
        }
        self.revalidate();
        // Sem estes pedidos, o egui só redesenharia com entrada do usuário: a visão ao vivo
        // ficaria no ritmo das atualizações do painel, e a validação adiada esperaria um clique.
        if running {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(LIVE_EVERY));
        }
        if self.needs_validation {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(VALIDATE_EVERY));
        }

        widgets::section(ui, art, Icon::Scroll, "Mapa do servidor");
        if self.data.is_none() {
            self.not_loaded(ui);
            return std::mem::take(&mut self.out);
        }

        self.keyboard(&ctx);
        egui::Panel::top("map_toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("map_status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::right("map_side")
            .resizable(true)
            .default_size(370.0)
            .min_size(280.0)
            .show(ui, |ui| self.side_panel(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| canvas::show(self, ui));
        self.dialogs(&ctx);
        std::mem::take(&mut self.out)
    }

    fn not_loaded(&mut self, ui: &mut egui::Ui) {
        if self.loading {
            widgets::status_line(ui, Status::Pending, "Lendo a pasta do mapa...");
            ui.spinner();
        } else if let Some(e) = &self.load_error {
            widgets::status_line(ui, Status::Error, "Não foi possível abrir o mapa");
            ui.colored_label(theme::CURSE, e);
            widgets::hint(
                ui,
                "Corrija o arquivo indicado (TOML inválido) ou a pasta do mapa nas Configurações.",
            );
            if ui.button("Tentar de novo").clicked() {
                self.request_load();
            }
        }
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || self.confirm.is_some() {
            return;
        }
        let cmd = Modifiers::COMMAND;
        let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        let (redo, undo, save, dup, all) = ctx.input_mut(|i| {
            let redo = i.consume_key(shift_cmd, Key::Z) || i.consume_key(cmd, Key::Y);
            (
                redo,
                i.consume_key(cmd, Key::Z),
                i.consume_key(cmd, Key::S),
                i.consume_key(cmd, Key::D),
                i.consume_key(cmd, Key::A),
            )
        });
        if redo {
            self.redo();
        } else if undo {
            self.undo();
        }
        if save {
            self.save(false);
        }
        if dup {
            self.duplicate_selection();
        }
        if all && let Some(d) = &self.data {
            let hidden = &self.hidden;
            self.selection = doc::all_refs(&d.doc.map)
                .filter(|&r| {
                    Category::of(&d.doc.map, r)
                        .is_some_and(|c| !hidden.contains(&Layer::Category(c)))
                })
                .collect();
        }

        // Copiar/colar chegam como eventos (Ctrl+C / Ctrl+V do sistema).
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::Copy => self.copy_selection(ctx),
                egui::Event::Cut => {
                    self.copy_selection(ctx);
                    self.delete_selection();
                }
                egui::Event::Paste(text) => {
                    let clip = Clip::from_toml(&text).or_else(|| self.clip.clone());
                    if let Some(clip) = clip {
                        let at = self.cursor.unwrap_or(self.view.center);
                        self.paste(clip, Some(at), "colar");
                    }
                }
                _ => {}
            }
        }

        let (del, esc, arrows, fast, keys) = ctx.input(|i| {
            let step = |k| if i.key_pressed(k) { 1.0 } else { 0.0 };
            (
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                i.key_pressed(Key::Escape),
                [
                    step(Key::ArrowRight) - step(Key::ArrowLeft),
                    step(Key::ArrowDown) - step(Key::ArrowUp),
                ],
                i.modifiers.shift,
                (
                    i.key_pressed(Key::V) && i.modifiers.is_none(),
                    i.key_pressed(Key::M) && i.modifiers.is_none(),
                    i.key_pressed(Key::G) && i.modifiers.is_none(),
                    i.key_pressed(Key::F) && i.modifiers.is_none(),
                    i.key_pressed(Key::Home),
                ),
            )
        });
        if del {
            self.delete_selection();
        }
        if esc {
            if self.drag.take().is_some() {
                if let Some(d) = &mut self.data {
                    d.doc.discard_uncommitted();
                }
            } else if self.tool != Tool::Select || self.bg.wizard.is_some() {
                self.tool = Tool::Select;
                if let Some(w) = &mut self.bg.wizard {
                    w.picking = None;
                }
            } else {
                self.selection.clear();
                self.other_pick = None;
                self.measure = None;
            }
        }
        if arrows != [0.0, 0.0] {
            let step = if self.snap {
                self.snap_m * 100.0
            } else {
                100.0
            };
            let step = if fast { step * 10.0 } else { step };
            self.nudge([arrows[0] * step, arrows[1] * step]);
        }
        let (select_tool, measure_tool, toggle_snap, frame_sel, frame_all) = keys;
        if select_tool {
            self.tool = Tool::Select;
        }
        if measure_tool {
            self.tool = Tool::Measure;
        }
        if toggle_snap {
            self.snap = !self.snap;
            self.save_prefs();
        }
        let size = ctx.content_rect().size();
        if frame_sel {
            self.frame(false, [size.x * 0.6, size.y * 0.6]);
        }
        if frame_all {
            self.frame(true, [size.x * 0.6, size.y * 0.6]);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let Some(d) = &self.data else { return };
        let dirty = d.doc.is_dirty();
        let can_undo = d.doc.can_undo();
        let can_redo = d.doc.can_redo();
        let undo_label = d.doc.undo_label().map(str::to_owned);
        let redo_label = d.doc.redo_label().map(str::to_owned);
        let problems = self.problems.len();
        let ready = problems == 0 && self.running && !self.publishing;
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("💾 Salvar")
                .on_hover_text("Grava mapa/mundo.toml (Ctrl+S). Vale no próximo início do servidor.")
                .clicked()
            {
                self.save(false);
            }
            let publish_hint = if !self.running {
                "Inicie o servidor para publicar."
            } else if problems > 0 {
                "Corrija os problemas antes de publicar."
            } else {
                "Manda o mapa ao servidor no ar: vale na hora para quem está online."
            };
            if ui
                .add_enabled(ready, egui::Button::new("Salvar e publicar"))
                .on_hover_text(publish_hint)
                .on_disabled_hover_text(publish_hint)
                .clicked()
            {
                self.save(true);
            }
            if ui
                .add_enabled(ready, egui::Button::new("Publicar"))
                .on_hover_text(
                    "Publica sem gravar: vale até o servidor reiniciar (aí volta o que está gravado).",
                )
                .on_disabled_hover_text(publish_hint)
                .clicked()
            {
                self.publish();
            }
            if self.publishing {
                ui.spinner();
            }
            if ui
                .button("⟳ Recarregar")
                .on_hover_text("Relê a pasta do mapa do disco.")
                .clicked()
            {
                if self.is_dirty() {
                    self.confirm = Some(Confirm::Reload);
                } else {
                    self.request_load();
                }
            }
            ui.separator();
            if ui
                .add_enabled(can_undo, egui::Button::new("↶"))
                .on_hover_text(format!(
                    "Desfazer {} (Ctrl+Z)",
                    undo_label.unwrap_or_default()
                ))
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_enabled(can_redo, egui::Button::new("↷"))
                .on_hover_text(format!(
                    "Refazer {} (Ctrl+Y)",
                    redo_label.unwrap_or_default()
                ))
                .clicked()
            {
                self.redo();
            }
            ui.separator();
            ui.selectable_value(&mut self.tool, Tool::Select, "Selecionar")
                .on_hover_text("Clique, caixa, Shift soma, Ctrl alterna (V)");
            ui.selectable_value(&mut self.tool, Tool::Measure, "📏 Medir")
                .on_hover_text("Arraste para medir a distância (M)");
            let creating = match self.tool {
                Tool::Create(c) => format!("Criar: {}", c.label()),
                _ => "Criar ▾".to_owned(),
            };
            ui.menu_button(creating, |ui| {
                for category in Category::ALL {
                    if ui.button(category.label()).clicked() {
                        self.tool = Tool::Create(category);
                        ui.close();
                    }
                }
            });
            ui.separator();
            let mut snap = self.snap;
            if ui
                .checkbox(&mut snap, "Encaixe")
                .on_hover_text("Encaixa na grade ao arrastar e criar (G)")
                .changed()
            {
                self.snap = snap;
                self.save_prefs();
            }
            if ui
                .add(
                    egui::DragValue::new(&mut self.snap_m)
                        .range(0.01..=10_000.0)
                        .speed(0.1)
                        .suffix(" m"),
                )
                .on_hover_text("Passo do encaixe")
                .changed()
            {
                self.save_prefs();
            }
            ui.menu_button("Camadas ▾", |ui| self.layers_menu(ui));
            if ui
                .button("⛶")
                .on_hover_text("Enquadrar tudo (Home); F enquadra a seleção")
                .clicked()
            {
                let size = ui.ctx().content_rect().size();
                self.frame(true, [size.x * 0.6, size.y * 0.6]);
            }
            ui.separator();
            if dirty {
                ui.colored_label(theme::EMBER, "● alterações não salvas");
            } else {
                ui.colored_label(theme::MIST, "salvo");
            }
            if problems > 0 {
                let text = RichText::new(format!("⚠ {problems} problemas")).color(theme::CURSE);
                if ui.add(egui::Button::new(text).frame(false)).clicked() {
                    self.side = Side::Problems;
                }
            }
        });
        ui.add_space(2.0);
    }

    fn layers_menu(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        for layer in Layer::all() {
            ui.horizontal(|ui| {
                let color = match layer {
                    Layer::Category(c) => canvas::color(c),
                    Layer::Other => theme::MIST.gamma_multiply(0.5),
                    Layer::Imported => canvas::NATIVE_COLOR,
                    Layer::Players => theme::POTION,
                    Layer::Entities => theme::CURSE,
                    Layer::Background | Layer::Grid => theme::BRASS,
                };
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 5.0, color);
                let mut on = self.visible(layer);
                if ui.checkbox(&mut on, layer.label()).changed() {
                    if on {
                        self.hidden.remove(&layer);
                    } else {
                        self.hidden.insert(layer);
                    }
                    changed = true;
                }
            });
        }
        ui.separator();
        ui.checkbox(&mut self.show_legend, "Legenda no canto do mapa");
        if changed {
            self.save_prefs();
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            match self.cursor {
                Some(c) => ui.monospace(format!(
                    "x {:>10.2} m   y {:>10.2} m",
                    c[0] / 100.0,
                    c[1] / 100.0
                )),
                None => ui.monospace("x          —     y          —"),
            };
            ui.separator();
            ui.label(format!(
                "grade {}",
                view::format_distance(self.view.grid_step(40.0))
            ));
            ui.separator();
            if !self.selection.is_empty() {
                ui.label(format!("{} selecionadas", self.selection.len()));
                ui.separator();
            }
            if let Some((a, b)) = self.measure {
                ui.colored_label(
                    theme::ARCANE,
                    format!("📏 {}", view::format_distance(view::distance2(a, b))),
                );
                ui.separator();
            }
            if let Some((err, m)) = &self.message {
                ui.colored_label(if *err { theme::CURSE } else { theme::POTION }, m);
            }
        });
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for side in Side::ALL {
                let mut text = RichText::new(side.label());
                if side == Side::Problems && !self.problems.is_empty() {
                    text = RichText::new(format!("Problemas ({})", self.problems.len()))
                        .color(theme::CURSE);
                }
                if ui.selectable_label(self.side == side, text).clicked() {
                    self.side = side;
                }
            }
        });
        ui.separator();
        // Lista e problemas têm a própria rolagem (virtualizada); os outros rolam inteiros.
        match self.side {
            Side::List => panels::list(self, ui),
            Side::Problems => panels::problems(self, ui),
            side => {
                egui::ScrollArea::vertical()
                    .id_salt("map_side_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match side {
                        Side::Inspector => inspector::show(self, ui),
                        Side::Live => panels::live(self, ui),
                        Side::Import => panels::import(self, ui),
                        _ => panels::background(self, ui),
                    });
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.confirm else { return };
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("map_confirm")).show(ctx, |ui| {
            ui.set_width(440.0);
            match confirm {
                Confirm::Reload => {
                    ui.label(
                        RichText::new("Recarregar o mapa?")
                            .heading()
                            .color(theme::GOLD),
                    );
                    ui.label("As alterações não salvas e o histórico de desfazer serão perdidos.");
                    ui.horizontal(|ui| {
                        if ui
                            .button(RichText::new("Descartar e recarregar").color(theme::CURSE))
                            .clicked()
                        {
                            self.request_load();
                            close = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            close = true;
                        }
                    });
                }
                Confirm::SaveWithProblems => {
                    ui.label(
                        RichText::new("Salvar com problemas?")
                            .heading()
                            .color(theme::GOLD),
                    );
                    ui.label(format!(
                        "O mapa tem {} problemas. O servidor não inicia com um mapa inválido, \
                         então corrija-os antes de reiniciá-lo.",
                        self.problems.len()
                    ));
                    if self.confirm_publish {
                        widgets::hint(ui, "Com problemas, o mapa só é gravado, não publicado.");
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Salvar mesmo assim").clicked() {
                            self.save_now(false);
                            close = true;
                        }
                        if ui.button("Ver problemas").clicked() {
                            self.side = Side::Problems;
                            close = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            close = true;
                        }
                    });
                }
                Confirm::Close => {
                    ui.label(
                        RichText::new("Mapa com alterações não salvas")
                            .heading()
                            .color(theme::GOLD),
                    );
                    ui.label("Fechar o painel agora perde as alterações do editor do mapa.");
                    ui.horizontal(|ui| {
                        if ui.button("Salvar e fechar").clicked() {
                            if let Some(d) = &mut self.data {
                                match arcantia_server::map::save(&d.doc.path, &d.doc.map) {
                                    Ok(()) => {
                                        d.doc.mark_saved();
                                        self.close_approved = true;
                                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    Err(e) => self.message = Some((true, e.to_string())),
                                }
                            }
                            close = true;
                        }
                        if ui
                            .button(RichText::new("Fechar sem salvar").color(theme::CURSE))
                            .clicked()
                        {
                            self.close_approved = true;
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            close = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            close = true;
                        }
                    });
                }
            }
        });
        if modal.should_close() {
            close = true;
        }
        if close {
            self.confirm = None;
        }
    }

    /// Lê a imagem de fundo numa thread (PNG/JPG grandes demoram).
    fn load_background(&mut self, path: PathBuf) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.bg.loading = Some(rx);
        self.bg.error = None;
        self.bg.loaded = Some(path.clone());
        std::thread::spawn(move || {
            let _ = tx.send(decode_image(&path));
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.bg.loading else { return };
        match rx.try_recv() {
            Ok(Ok((image, size))) => {
                self.bg.texture =
                    Some(ctx.load_texture("map_background", image, egui::TextureOptions::LINEAR));
                self.bg.size = size;
                self.bg.loading = None;
            }
            Ok(Err(e)) => {
                self.bg.error = Some(e);
                self.bg.texture = None;
                self.bg.loading = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint(),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.bg.loading = None,
        }
    }

    /// Jogadores ao vivo por apelido (para menus).
    fn players(&self) -> Vec<(PlayerId, String, [f32; 3], f32)> {
        let mut list: Vec<_> = self
            .live
            .players
            .iter()
            .map(|p| {
                (
                    p.player_id,
                    p.nickname.clone(),
                    [p.position.x, p.position.y, p.position.z],
                    p.yaw,
                )
            })
            .collect();
        list.sort_by_key(|p| p.1.to_lowercase());
        list
    }

    fn teleport(&mut self, player: PlayerId, nickname: String, at: [f32; 3], yaw: f32) {
        self.out.push(MapCommand::Teleport {
            player_id: player,
            nickname,
            position: arcantia_server::map::to_vec(at),
            yaw,
        });
    }

    /// Altura para um ponto clicado: a da entrada selecionada, senão a do primeiro jogador.
    fn default_z(&self) -> f32 {
        let from_selection = self.data.as_ref().and_then(|d| {
            self.selection
                .iter()
                .next()
                .and_then(|&r| doc::position(&d.doc.map, r))
        });
        from_selection
            .map(|p| p[2])
            .or_else(|| self.live.players.first().map(|p| p.position.z))
            .unwrap_or(0.0)
    }
}

/// Chave para juntar edições seguidas do mesmo campo num passo só.
fn merge_key(value: &impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

fn applied_text(a: &MapApplied) -> String {
    format!(
        "{} objetos, {} teleportes, {} pontos de viagem, {} zonas, {} spawns, {} regras nativas, {} nascimentos",
        a.objects, a.teleports, a.waypoints, a.zones, a.spawns, a.natives, a.player_spawns
    )
}

/// Maior lado da textura do fundo (px): a imagem é reduzida se passar disso.
const BACKGROUND_MAX_PX: u32 = 8192;

fn decode_image(path: &std::path::Path) -> DecodedImage {
    let image = image::ImageReader::open(path)
        .map_err(|e| format!("não foi possível abrir {}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| format!("imagem não suportada (use PNG ou JPG): {e}"))?;
    let size = [image.width() as f32, image.height() as f32];
    let image = if image.width() > BACKGROUND_MAX_PX || image.height() > BACKGROUND_MAX_PX {
        image.thumbnail(BACKGROUND_MAX_PX, BACKGROUND_MAX_PX)
    } else {
        image
    };
    let rgba = image.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    );
    Ok((color, size))
}

/// Rótulo de uma lista (id → texto) para combos.
fn lookup<'a>(list: &'a [(String, String)], id: &str) -> Option<&'a str> {
    list.iter().find(|(i, _)| i == id).map(|(_, l)| l.as_str())
}

/// Classes vistas na importação (para as sugestões de archetype).
fn imported_classes(natives: &[NativeObject]) -> Vec<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for n in natives {
        *counts.entry(n.class.as_str()).or_default() += 1;
    }
    let mut list: Vec<(&str, usize)> = counts.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    list.into_iter().map(|(c, _)| c.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::{EntityKind, Rot3, Transform, Vec3};
    use arcantia_server::map::MapSource;
    use arcantia_server::world::map::{LiveEntity, LivePlayer};

    /// Desenha a aba sem janela, com um pouco de cada tipo, em todos os painéis laterais e com
    /// cada tipo selecionado no inspetor: pega pânico e empréstimo errado na interface.
    #[test]
    fn renders_headless_every_panel_and_inspector() {
        let mut editor = MapFile::default();
        let mut other = MapFile::default();
        let mut taken = TakenIds::default();
        for (i, category) in Category::ALL.into_iter().enumerate() {
            let at = [i as f32 * 500.0, 100.0, 0.0];
            doc::new_entry(category, at, &mut taken, None, &editor).push_into(&mut editor);
            doc::new_entry(category, [at[0], -900.0, 0.0], &mut taken, None, &other)
                .push_into(&mut other);
        }
        let dir = PathBuf::from("mapa");
        let loaded = Loaded {
            pack: MapPack {
                dir: dir.clone(),
                sources: vec![
                    MapSource {
                        path: dir.join("camada.toml"),
                        map: other,
                    },
                    MapSource {
                        path: dir.join(arcantia_server::map::EDITOR_FILE),
                        map: editor.clone(),
                    },
                ],
            },
            content: None,
            content_error: Some("sem content/ no teste".into()),
            from_server: false,
        };

        let mut tab = MapTab {
            // Nunca ler nem gravar as preferências reais desta máquina.
            prefs_path: None,
            requested: true,
            ..MapTab::default()
        };
        tab.receive(MapEvent::Loaded(Box::new(Ok(loaded))));
        tab.receive(MapEvent::Live(Box::new(LiveView {
            players: vec![LivePlayer {
                player_id: 7,
                nickname: "Bob".into(),
                position: Vec3::new(10.0, 20.0, 30.0),
                yaw: 45.0,
            }],
            entities: vec![LiveEntity {
                entity: 1,
                name: "Troll".into(),
                kind: EntityKind::Creature,
                position: Vec3::new(-50.0, 0.0, 0.0),
                alive: true,
            }],
        })));
        tab.import.pending = Some((7, "Bob".into(), 0.0));
        tab.receive(MapEvent::Exported(Ok(vec![NativeObject {
            class: "BP_Torch_C".into(),
            name: "BP_Torch_3".into(),
            transform: Transform {
                position: Vec3::new(5.0, 5.0, 0.0),
                rotation: Rot3::new(0.0, 0.0, 0.0),
                scale: Vec3::new(1.0, 1.0, 1.0),
            },
        }])));
        assert_eq!(tab.import.natives.len(), 1);

        let ctx = egui::Context::default();
        let art = Art::load(&ctx, arcantia_ui::art::App::Server);
        let frame = |tab: &mut MapTab| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                // Nada de pedidos ao servidor só por desenhar (a visão ao vivo é pedida).
                let sent = tab.show(ui, &art, true);
                assert!(
                    sent.iter().all(|c| matches!(c, MapCommand::Live)),
                    "{sent:?}"
                );
            });
            out.textures_delta.clear();
        };
        for side in Side::ALL {
            tab.side = side;
            frame(&mut tab);
        }
        tab.side = Side::Inspector;
        for r in doc::all_refs(&editor) {
            tab.selection = [r].into();
            frame(&mut tab);
        }
        tab.selection = doc::all_refs(&editor).collect();
        frame(&mut tab);
        tab.selection.clear();
        tab.other_pick = Some(Ref::new(doc::Kind::Zone, 0));
        frame(&mut tab);
        assert!(!tab.is_dirty(), "só desenhar não altera o mapa");
    }
}
