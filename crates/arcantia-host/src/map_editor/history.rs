//! Documento do editor com desfazer/refazer ilimitado.
//!
//! O editor muda o [`MapFile`] à vontade (arrastar, inspetor, colar) e depois chama
//! [`Document::commit`]. O commit compara o mapa com a última versão confirmada e guarda, por
//! tipo de entrada, **só o trecho que mudou** (prefixo e sufixo iguais ficam de fora): mover um
//! objeto num mapa de 50 mil entradas guarda um objeto antes e um depois, não o mapa inteiro.
//!
//! Edições seguidas no mesmo campo (digitar um nome, arrastar um número) com a mesma chave
//! viram um passo só ([`Document::commit`] com `merge`).

use std::path::PathBuf;

use arcantia_server::map::MapFile;

/// Tempo máximo entre duas edições do mesmo campo para virarem um passo só (s).
pub const MERGE_WINDOW_SECS: f64 = 1.5;

/// Trecho de um vetor que mudou: `before` estava em `at..at + before.len()`, virou `after`.
#[derive(Debug, Clone, PartialEq)]
struct VecPatch<T> {
    at: usize,
    before: Vec<T>,
    after: Vec<T>,
}

impl<T: Clone + PartialEq> VecPatch<T> {
    fn diff(old: &[T], new: &[T]) -> Option<Self> {
        if old == new {
            return None;
        }
        let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let room = old.len().min(new.len()) - prefix;
        let suffix = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take(room)
            .take_while(|(a, b)| a == b)
            .count();
        Some(Self {
            at: prefix,
            before: old[prefix..old.len() - suffix].to_vec(),
            after: new[prefix..new.len() - suffix].to_vec(),
        })
    }

    fn redo(&self, v: &mut Vec<T>) {
        let end = (self.at + self.before.len()).min(v.len());
        v.splice(self.at.min(end)..end, self.after.iter().cloned());
    }

    fn undo(&self, v: &mut Vec<T>) {
        let end = (self.at + self.after.len()).min(v.len());
        v.splice(self.at.min(end)..end, self.before.iter().cloned());
    }

    /// Junta `next` (que veio logo depois) a este trecho, se mexerem no mesmo lugar.
    fn absorb(&mut self, next: &Self) -> bool {
        if next.at == self.at && next.before == self.after {
            self.after.clone_from(&next.after);
            true
        } else {
            false
        }
    }
}

macro_rules! map_patch {
    ($($field:ident: $ty:ty),* $(,)?) => {
        /// O que um passo mudou, por tipo de entrada.
        #[derive(Debug, Clone, Default, PartialEq)]
        struct Patch {
            $($field: Option<VecPatch<$ty>>,)*
        }

        impl Patch {
            fn diff(old: &MapFile, new: &MapFile) -> Self {
                Self { $($field: VecPatch::diff(&old.$field, &new.$field),)* }
            }

            fn is_empty(&self) -> bool {
                true $(&& self.$field.is_none())*
            }

            fn redo(&self, map: &mut MapFile) {
                $(if let Some(p) = &self.$field { p.redo(&mut map.$field); })*
            }

            fn undo(&self, map: &mut MapFile) {
                $(if let Some(p) = &self.$field { p.undo(&mut map.$field); })*
            }

            /// Junta `next` a este passo, se cada trecho de `next` continuar um trecho daqui.
            fn absorb(&mut self, next: &Self) -> bool {
                let fits = true $(&& match (&self.$field, &next.$field) {
                    (_, None) => true,
                    (Some(a), Some(b)) => b.at == a.at && b.before == a.after,
                    (None, Some(_)) => false,
                })*;
                if !fits {
                    return false;
                }
                $(if let (Some(a), Some(b)) = (&mut self.$field, &next.$field) {
                    a.absorb(b);
                })*
                true
            }
        }
    };
}

map_patch!(
    object: arcantia_server::map::ObjectDef,
    teleport: arcantia_server::map::TeleportDef,
    waypoint: arcantia_server::map::WaypointDef,
    zone: arcantia_server::map::ZoneDef,
    spawn: arcantia_server::content::SpawnDef,
    native: arcantia_server::map::NativeRuleDef,
    player_spawn: arcantia_server::map::PlayerSpawnDef,
);

#[derive(Debug, Clone)]
struct Step {
    /// Revisão a que o passo leva (única; muda também quando o passo absorve outro).
    revision: u64,
    label: String,
    merge: Option<u64>,
    at: f64,
    patch: Patch,
}

/// O arquivo do editor aberto, com histórico.
#[derive(Debug, Clone)]
pub struct Document {
    /// O mapa como está agora (pode ter mudanças ainda não confirmadas por [`Self::commit`]).
    pub map: MapFile,
    /// Onde gravar (`MapPack::editor_path`).
    pub path: PathBuf,
    /// O mapa no último commit.
    baseline: MapFile,
    steps: Vec<Step>,
    /// Quantos passos de `steps` estão aplicados (o resto é o que dá para refazer).
    cursor: usize,
    next_revision: u64,
    saved_revision: u64,
}

impl Document {
    /// Documento recém-lido do disco (sem alterações).
    pub fn new(map: MapFile, path: PathBuf) -> Self {
        Self {
            baseline: map.clone(),
            map,
            path,
            steps: Vec::new(),
            cursor: 0,
            next_revision: 1,
            saved_revision: 0,
        }
    }

    /// Revisão atual (0 = como foi aberto). Muda a cada passo, desfeito ou refeito.
    pub fn revision(&self) -> u64 {
        match self.cursor {
            0 => 0,
            n => self.steps[n - 1].revision,
        }
    }

    /// Há passos entre o que está aberto e o que foi gravado (barato: compara revisões).
    pub fn is_dirty(&self) -> bool {
        self.revision() != self.saved_revision
    }

    /// Como [`Self::is_dirty`], contando também o que ainda não passou por [`Self::commit`]
    /// (compara o mapa inteiro: use só em confirmações).
    pub fn has_changes(&self) -> bool {
        self.is_dirty() || self.map != self.baseline
    }

    /// O que está aberto acabou de ser gravado.
    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision();
    }

    /// A revisão `revision` foi gravada (a gravação roda fora da interface: o documento pode
    /// ter mudado enquanto isso).
    pub fn mark_saved_as(&mut self, revision: u64) {
        self.saved_revision = revision;
    }

    /// Confirma as mudanças feitas em `map` desde o último commit como um passo. `merge`:
    /// edições seguidas com a mesma chave em menos de [`MERGE_WINDOW_SECS`] viram um passo só.
    /// Devolve se havia alguma mudança.
    pub fn commit(&mut self, label: &str, merge: Option<u64>, now: f64) -> bool {
        let patch = Patch::diff(&self.baseline, &self.map);
        if patch.is_empty() {
            return false;
        }
        patch.redo(&mut self.baseline);
        self.steps.truncate(self.cursor);
        let revision = self.next_revision;
        self.next_revision += 1;
        if let (Some(key), Some(last)) = (merge, self.steps.last_mut())
            && last.merge == Some(key)
            && now - last.at <= MERGE_WINDOW_SECS
            && last.revision != self.saved_revision
            && last.patch.absorb(&patch)
        {
            last.revision = revision;
            last.at = now;
            return true;
        }
        self.steps.push(Step {
            revision,
            label: label.to_owned(),
            merge,
            at: now,
            patch,
        });
        self.cursor = self.steps.len();
        true
    }

    /// Joga fora o que ainda não foi confirmado (ex.: arrastar cancelado com Esc).
    pub fn discard_uncommitted(&mut self) {
        self.map.clone_from(&self.baseline);
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor < self.steps.len()
    }

    /// Nome do passo que [`Self::undo`] desfaria.
    pub fn undo_label(&self) -> Option<&str> {
        self.cursor
            .checked_sub(1)
            .map(|i| self.steps[i].label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.steps.get(self.cursor).map(|s| s.label.as_str())
    }

    /// Desfaz o último passo (mudanças não confirmadas são descartadas antes).
    pub fn undo(&mut self) -> bool {
        self.discard_uncommitted();
        let Some(i) = self.cursor.checked_sub(1) else {
            return false;
        };
        self.steps[i].patch.undo(&mut self.map);
        self.steps[i].patch.undo(&mut self.baseline);
        // Depois de desfazer, a próxima edição não emenda no passo desfeito.
        self.steps[i].merge = None;
        self.cursor = i;
        true
    }

    pub fn redo(&mut self) -> bool {
        self.discard_uncommitted();
        let Some(step) = self.steps.get(self.cursor) else {
            return false;
        };
        step.patch.redo(&mut self.map);
        step.patch.redo(&mut self.baseline);
        self.cursor += 1;
        true
    }

    /// Passos guardados.
    #[cfg(test)]
    pub fn history_len(&self) -> usize {
        self.steps.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::Vec3;
    use arcantia_server::map::{ObjectDef, ObjectType};

    fn object(id: &str, x: f32) -> ObjectDef {
        let mut o = ObjectDef::new(id, ObjectType::Prop, Vec3::new(x, 0.0, 0.0));
        o.archetype = "BP_Crates_B_C".into();
        o
    }

    fn doc_with(n: usize) -> Document {
        let map = MapFile {
            object: (0..n)
                .map(|i| object(&format!("o_{i}"), i as f32))
                .collect(),
            ..MapFile::default()
        };
        Document::new(map, PathBuf::from("mundo.toml"))
    }

    #[test]
    fn undo_redo_walks_back_and_forth() {
        let mut doc = doc_with(3);
        let original = doc.map.clone();

        doc.map.object[1].position[0] = 500.0;
        assert!(doc.commit("mover", None, 0.0));
        let moved = doc.map.clone();
        doc.map.object.remove(0);
        assert!(doc.commit("apagar", None, 1.0));
        let removed = doc.map.clone();
        doc.map.object.push(object("novo", 9.0));
        doc.map.teleport.push(arcantia_server::map::TeleportDef {
            id: "t".into(),
            name: String::new(),
            position: [0.0; 3],
            radius: 100.0,
            destination: [1.0; 3],
            destination_yaw: 0.0,
            level_required: 0,
            archetype: None,
            cooldown_secs: 3,
            enabled: true,
        });
        assert!(doc.commit("criar", None, 2.0));
        let created = doc.map.clone();
        assert!(!doc.commit("nada", None, 3.0), "sem mudança não vira passo");

        assert_eq!(doc.undo_label(), Some("criar"));
        assert!(doc.undo());
        assert_eq!(doc.map, removed);
        assert!(doc.undo());
        assert_eq!(doc.map, moved);
        assert!(doc.undo());
        assert_eq!(doc.map, original);
        assert!(!doc.undo());
        assert!(doc.redo() && doc.redo() && doc.redo());
        assert_eq!(doc.map, created);
        assert!(!doc.redo());

        // Editar depois de desfazer apaga o que dava para refazer.
        doc.undo();
        doc.map.object[0].name = "x".into();
        assert!(doc.commit("renomear", None, 4.0));
        assert!(!doc.can_redo());
        doc.undo();
        assert_eq!(doc.map, removed);

        // O passo guarda só o trecho alterado.
        let mut big = doc_with(10_000);
        big.map.object[5000].position[1] = 1.0;
        big.commit("mover", None, 0.0);
        let p = big.steps[0].patch.object.as_ref().unwrap();
        assert_eq!((p.at, p.before.len(), p.after.len()), (5000, 1, 1));
    }

    #[test]
    fn edits_on_the_same_field_merge_into_one_step() {
        let mut doc = doc_with(1);
        for (i, name) in ["P", "Po", "Por", "Port"].into_iter().enumerate() {
            doc.map.object[0].name = name.into();
            doc.commit("nome", Some(7), i as f64 * 0.5);
        }
        assert_eq!(doc.history_len(), 1);
        // Outra chave ou tempo demais: passo novo.
        doc.map.object[0].name = "Porta".into();
        doc.commit("nome", Some(7), 10.0);
        doc.map.object[0].position[2] = 3.0;
        doc.commit("z", Some(8), 10.1);
        assert_eq!(doc.history_len(), 3);
        doc.undo();
        doc.undo();
        assert_eq!(doc.map.object[0].name, "Port");
        doc.undo();
        assert_eq!(doc.map.object[0].name, "");
    }

    #[test]
    fn dirty_follows_the_saved_revision() {
        let mut doc = doc_with(2);
        assert!(!doc.is_dirty());
        doc.map.object[0].name = "a".into();
        assert!(
            !doc.is_dirty() && doc.has_changes(),
            "mudança ainda não confirmada"
        );
        doc.commit("nome", Some(1), 0.0);
        assert!(doc.is_dirty());
        doc.undo();
        assert!(!doc.is_dirty(), "desfazer até o gravado volta a limpo");
        doc.redo();
        doc.mark_saved();
        assert!(!doc.is_dirty());
        // Continuar digitando no mesmo campo depois de gravar não pode esconder a mudança.
        doc.map.object[0].name = "ab".into();
        doc.commit("nome", Some(1), 0.2);
        assert!(doc.is_dirty());
        doc.undo();
        assert!(!doc.is_dirty());
        assert_eq!(doc.map.object[0].name, "a");
        doc.undo();
        assert!(
            doc.is_dirty(),
            "antes do gravado também é diferente do disco"
        );
    }
}
