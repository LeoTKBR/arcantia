//! Feitiços: do que o jogo lançou para o que o servidor conhece (#19), e do feitiço do
//! servidor para o efeito visual nos bonecos.
//!
//! O jogo identifica um feitiço pelo `ASpellTool` (classe `BP_IncendioSpell_C`, campo
//! `DatabaseName`). O servidor manda, no `Welcome.spells`, o `SpellInfo.effect` = nome do
//! feitiço **no jogo**. Comparamos os dois depois de normalizar (minúsculas, sem `BP_`,
//! `_C`, `Spell`...). O mod só **relata**; o servidor valida recarga, alcance e regras.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use arcantia_protocol::{EntityId, PlayerId, Rot3, SpellInfo, SpellKind, Target, Vec3};

/// Normaliza um nome de feitiço do jogo ou do conteúdo para comparação:
/// `BP_IncendioSpell_C`, `Default__BP_IncendioSpell_C`, `Incendio`, `SPELL_Incendio` → `incendio`.
pub fn spell_key(raw: &str) -> String {
    let mut s = raw.trim();
    if let Some(i) = s.rfind('.') {
        s = &s[i + 1..];
    }
    s = s.strip_prefix("Default__").unwrap_or(s);
    let lower = s.to_ascii_lowercase();
    let mut key = lower.as_str();
    for prefix in ["bp_", "spell_"] {
        key = key.strip_prefix(prefix).unwrap_or(key);
    }
    key = key.strip_suffix("_c").unwrap_or(key);
    let mut key: String = key.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    for suffix in ["spelltool", "spell"] {
        if key.len() > suffix.len() && key.ends_with(suffix) {
            key.truncate(key.len() - suffix.len());
            break;
        }
    }
    key
}

fn without_spell_suffix(effect: &str) -> &str {
    effect
        .strip_suffix("SpellTool")
        .or_else(|| effect.strip_suffix("Spell"))
        .unwrap_or(effect)
}

/// Nome curto do feitiço no jogo (`Confringo`), usado nas travas e na barra, a partir do `effect`
/// do servidor (`ConfringoSpellTool`, `BP_ConfringoSpell_C`).
pub fn game_spell_name(effect: &str) -> Option<&str> {
    let name = effect.trim();
    let name = name.strip_prefix("BP_").unwrap_or(name);
    let name = without_spell_suffix(name.strip_suffix("_C").unwrap_or(name));
    let valid = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric());
    valid.then_some(name)
}

/// Candidatos de nome (formato do dump) para a classe do feitiço no jogo, a partir do
/// `effect` do servidor. Ex.: `Incendio` ou `IncendioSpellTool` →
/// `BlueprintGeneratedClass BP_IncendioSpell.BP_IncendioSpell_C`.
pub fn effect_class_candidates(effect: &str) -> Vec<String> {
    let effect = effect.trim();
    if effect.is_empty()
        || !effect
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut push = |class: String| {
        let package = class.strip_suffix("_C").unwrap_or(&class).to_owned();
        let full = format!("BlueprintGeneratedClass {package}.{class}");
        if !out.contains(&full) {
            out.push(full);
        }
    };
    if effect.starts_with("BP_") && effect.ends_with("_C") {
        push(effect.to_owned());
    } else {
        // O conteúdo do servidor usa a classe nativa (`ConfringoSpellTool`); o blueprint
        // instanciado pelo jogo é `BP_ConfringoSpell_C` (ambos no dump).
        let base = without_spell_suffix(effect);
        push(format!("BP_{base}Spell_C"));
        push(format!("BP_{base}_C"));
    }
    out
}

/// Nome (formato do dump) do objeto padrão (CDO) de uma classe de blueprint:
/// `BlueprintGeneratedClass P.C` → `C P.Default__C`.
pub fn blueprint_cdo_name(class_full_name: &str) -> Option<String> {
    let (_, path) = class_full_name.split_once(' ')?;
    let (package, class) = path.rsplit_once('.')?;
    if package.is_empty() || class.is_empty() {
        return None;
    }
    Some(format!("{class} {package}.Default__{class}"))
}

/// Nome do feitiço lançado: `DatabaseName` do `SpellTool` quando preenchido, senão o nome da
/// classe (`BP_IncendioSpell_C`). `None`/vazio contam como ausentes.
pub fn cast_spell_name(database_name: Option<&str>, class_name: Option<&str>) -> Option<String> {
    let usable = |s: &&str| !s.trim().is_empty() && *s != "None";
    database_name
        .filter(usable)
        .or(class_name.filter(usable))
        .map(str::to_owned)
}

/// Para onde o feitiço local foi lançado, como o jogo informou (já traduzido pela ponte).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CastTarget {
    /// Sem alvo (lançado no vazio).
    None,
    Player(PlayerId),
    Entity(EntityId),
    Point(Vec3),
}

/// Feitiço lançado pelo jogador local, detectado no jogo.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalCast {
    /// Nome do feitiço no jogo (`DatabaseName` ou classe do `SpellTool`).
    pub game_spell: String,
    /// Alvo em que o jogo travou a mira.
    pub target: CastTarget,
    /// Para onde a câmera apontava.
    pub aim: Option<Rot3>,
}

/// Escolhe quem está na mira quando o jogo não travou em ninguém (o jogo não mira em bonecos de
/// jogadores): o mais perto do centro, num cone estreito, até `range` cm. Sem ninguém, devolve o
/// ponto mirado (só efeito visual).
pub fn aimed_target(
    from: Vec3,
    aim: Rot3,
    range: f32,
    candidates: impl Iterator<Item = (CastTarget, Vec3)>,
) -> CastTarget {
    /// Desvio horizontal tolerado: um ângulo ou, de perto, a largura de uma pessoa.
    const MAX_ANGLE_DEG: f32 = 10.0;
    const MAX_SIDE_CM: f32 = 80.0;
    /// A câmera fica acima e atrás do personagem: na vertical a folga é maior.
    const MAX_VERTICAL_DEG: f32 = 35.0;

    let (yaw, pitch) = (aim.yaw.to_radians(), aim.pitch.to_radians());
    let (dx, dy) = (yaw.cos(), yaw.sin());
    candidates
        .filter_map(|(target, at)| {
            let (x, y, z) = (at.x - from.x, at.y - from.y, at.z - from.z);
            let flat = x.hypot(y);
            let ahead = x * dx + y * dy;
            let side = (x * dy - y * dx).abs();
            let angle = side.atan2(ahead).to_degrees();
            let vertical = z.atan2(flat).to_degrees() - aim.pitch;
            let inside = ahead > 0.0
                && flat.hypot(z) <= range
                && (angle <= MAX_ANGLE_DEG || side <= MAX_SIDE_CM)
                && (vertical.abs() <= MAX_VERTICAL_DEG || flat <= MAX_SIDE_CM * 2.0);
            inside.then_some((angle, target))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or_else(
            || {
                // Um pouco antes do limite: o servidor confere a distância.
                let reach = range * 0.9;
                let flat = reach * pitch.cos();
                CastTarget::Point(Vec3::new(
                    from.x + dx * flat,
                    from.y + dy * flat,
                    from.z + reach * pitch.sin(),
                ))
            },
            |(_, target)| target,
        )
}

/// Feitiços do servidor (do `Welcome`).
#[derive(Debug, Default, Clone)]
pub struct SpellBook {
    spells: Vec<SpellInfo>,
    by_key: HashMap<String, usize>,
}

impl SpellBook {
    pub fn new(spells: Vec<SpellInfo>) -> Self {
        let mut by_key = HashMap::new();
        for (i, s) in spells.iter().enumerate() {
            by_key.entry(spell_key(&s.effect)).or_insert(i);
        }
        Self { spells, by_key }
    }

    pub fn iter(&self) -> impl Iterator<Item = &SpellInfo> + '_ {
        self.spells.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.spells.is_empty()
    }

    pub fn len(&self) -> usize {
        self.spells.len()
    }

    pub fn by_id(&self, id: &str) -> Option<&SpellInfo> {
        self.spells.iter().find(|s| s.id == id)
    }

    /// Feitiço do servidor correspondente ao que o jogo lançou.
    pub fn resolve(&self, game_spell: &str) -> Option<&SpellInfo> {
        self.by_key
            .get(&spell_key(game_spell))
            .and_then(|i| self.spells.get(*i))
    }
}

/// Converte o alvo do jogo para o alvo do protocolo. `None` = não relatar (feitiço de dano
/// sem alvo nem ponto: mandar `Caster` faria o servidor mirar o próprio jogador).
pub fn protocol_target(spell: &SpellInfo, target: CastTarget) -> Option<Target> {
    match target {
        CastTarget::Player(id) => Some(Target::Player(id)),
        CastTarget::Entity(id) => Some(Target::Entity(id)),
        CastTarget::Point(p) => Some(Target::Point(p)),
        CastTarget::None => (spell.kind == SpellKind::Heal).then_some(Target::Caster),
    }
}

/// Evita mandar ao servidor o mesmo feitiço mais rápido que a recarga (o servidor também
/// valida; isto só reduz ruído e mensagens `SpellRejected`).
#[derive(Debug, Default)]
pub struct CastGate {
    last: HashMap<String, Instant>,
}

impl CastGate {
    pub fn allow(&mut self, spell: &SpellInfo, now: Instant) -> bool {
        let cooldown = Duration::from_millis(u64::from(spell.cooldown_ms));
        match self.last.get(&spell.id) {
            Some(t) if now.saturating_duration_since(*t) < cooldown => false,
            _ => {
                self.last.insert(spell.id.clone(), now);
                true
            }
        }
    }

    pub fn clear(&mut self) {
        self.last.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_game_names() {
        for effect in ["ConfringoSpellTool", "BP_ConfringoSpell_C", "Confringo"] {
            assert_eq!(game_spell_name(effect), Some("Confringo"));
        }
        assert_eq!(game_spell_name("../x"), None);
        assert_eq!(game_spell_name(""), None);
    }

    #[test]
    fn aims_at_who_is_in_front() {
        let from = Vec3::ZERO;
        let aim = Rot3::new(-10.0, 90.0, 0.0); // olhando para +Y, câmera um pouco para baixo
        let ana = (CastTarget::Player(1), Vec3::new(60.0, 1000.0, 0.0));
        let bia = (CastTarget::Player(2), Vec3::new(120.0, 900.0, 0.0));
        let behind = (CastTarget::Player(3), Vec3::new(0.0, -300.0, 0.0));
        let far = (CastTarget::Entity(4), Vec3::new(0.0, 5000.0, 0.0));
        let pick =
            |list: &[(CastTarget, Vec3)]| aimed_target(from, aim, 2000.0, list.iter().copied());
        assert_eq!(pick(&[behind, bia, far, ana]), CastTarget::Player(1));
        assert_eq!(pick(&[bia]), CastTarget::Player(2));
        let CastTarget::Point(p) = pick(&[behind, far]) else {
            panic!("sem ninguém na mira deveria ser um ponto");
        };
        assert!(
            p.y > 1700.0 && p.z < 0.0 && p.distance(from) < 2000.0,
            "{p:?}"
        );
    }

    fn spell(id: &str, effect: &str, kind: SpellKind) -> SpellInfo {
        SpellInfo {
            id: id.into(),
            name: id.into(),
            kind,
            school: "fogo".into(),
            effect: effect.into(),
            amount: 10.0,
            range: 2000.0,
            cooldown_ms: 1000,
            level_required: 1,
        }
    }

    #[test]
    fn keys_ignore_decorations() {
        for raw in [
            "BP_IncendioSpell_C",
            "Default__BP_IncendioSpell_C",
            "BP_IncendioSpell.BP_IncendioSpell_C",
            "Incendio",
            "incendio",
            "SPELL_Incendio",
            "IncendioSpellTool",
        ] {
            assert_eq!(spell_key(raw), "incendio", "{raw}");
        }
        assert_eq!(spell_key("BP_DW_StupefySpell_C"), "dwstupefy");
        assert_eq!(spell_key("Spell"), "spell", "não esvazia o nome");
    }

    #[test]
    fn book_resolves_game_names() {
        let book = SpellBook::new(vec![
            spell("bola_de_fogo", "Incendio", SpellKind::Damage),
            spell("cura", "Episkey", SpellKind::Heal),
        ]);
        assert_eq!(
            book.resolve("BP_IncendioSpell_C").unwrap().id,
            "bola_de_fogo"
        );
        assert_eq!(book.resolve("EpiskeySpellTool").unwrap().id, "cura");
        assert!(book.resolve("BP_LumosSpell_C").is_none());
        assert_eq!(book.by_id("cura").unwrap().effect, "Episkey");
    }

    #[test]
    fn class_candidates() {
        assert_eq!(
            effect_class_candidates("Incendio")[0],
            "BlueprintGeneratedClass BP_IncendioSpell.BP_IncendioSpell_C"
        );
        assert_eq!(
            effect_class_candidates("BP_ConfringoSpell_C"),
            vec!["BlueprintGeneratedClass BP_ConfringoSpell.BP_ConfringoSpell_C".to_owned()]
        );
        assert_eq!(
            effect_class_candidates("ConfringoSpellTool")[0],
            "BlueprintGeneratedClass BP_ConfringoSpell.BP_ConfringoSpell_C"
        );
        assert!(effect_class_candidates("a b").is_empty());
        assert!(effect_class_candidates("").is_empty());
    }

    #[test]
    fn targets() {
        let heal = spell("cura", "Episkey", SpellKind::Heal);
        assert_eq!(
            protocol_target(&heal, CastTarget::None),
            Some(Target::Caster)
        );
        assert_eq!(
            protocol_target(&heal, CastTarget::Player(3)),
            Some(Target::Player(3))
        );
        let p = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(
            protocol_target(&heal, CastTarget::Point(p)),
            Some(Target::Point(p))
        );
        let fire = spell("fogo", "Incendio", SpellKind::Damage);
        assert_eq!(
            protocol_target(&fire, CastTarget::None),
            None,
            "nunca mira o próprio"
        );
        assert_eq!(
            protocol_target(&fire, CastTarget::Entity(9)),
            Some(Target::Entity(9))
        );
    }

    #[test]
    fn gate_respects_cooldown() {
        let s = spell("x", "Incendio", SpellKind::Damage);
        let mut g = CastGate::default();
        let t0 = Instant::now();
        assert!(g.allow(&s, t0));
        assert!(!g.allow(&s, t0 + Duration::from_millis(500)));
        assert!(g.allow(&s, t0 + Duration::from_millis(1000)));
    }

    #[test]
    fn cdo_and_cast_names() {
        assert_eq!(
            blueprint_cdo_name("BlueprintGeneratedClass BP_IncendioSpell.BP_IncendioSpell_C")
                .as_deref(),
            Some("BP_IncendioSpell_C BP_IncendioSpell.Default__BP_IncendioSpell_C")
        );
        assert_eq!(blueprint_cdo_name("semespaco"), None);
        assert_eq!(
            cast_spell_name(Some("Incendio"), Some("BP_X_C")).as_deref(),
            Some("Incendio")
        );
        assert_eq!(
            cast_spell_name(Some("None"), Some("BP_IncendioSpell_C")).as_deref(),
            Some("BP_IncendioSpell_C")
        );
        assert_eq!(cast_spell_name(Some(""), None), None);
    }
}
