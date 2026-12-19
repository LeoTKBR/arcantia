//! Aba **Mapa**: editor e construtor do mapa do servidor (`arcantia_server::map`).
//!
//! O editor abre o arquivo do editor (`mapa/mundo.toml`, [`arcantia_server::map::EDITOR_FILE`]) e
//! mostra as outras camadas da pasta só para leitura. Salvar grava o arquivo; **Publicar** manda o
//! mapa somado (`MapPack::with_editor`) ao servidor no ar, que valida e aplica.
//!
//! A lógica é pura e testada, sem egui:
//! - [`doc`]: tipos de entrada, referências, ids únicos, entradas novas;
//! - [`history`]: documento com desfazer/refazer por trechos alterados;
//! - [`view`]: câmera (pan/zoom), grade e encaixe;
//! - [`select`]: clique e caixa; [`handles`]: alças (giro, raios, caixa, destino);
//! - [`clip`]: copiar/colar/duplicar; [`import`]: objetos nativos do jogo → mapa;
//! - [`calib`]: calibração da imagem de fundo por dois pontos;
//! - [`validate`]: problemas ligados às entradas; [`archetypes`]: classes sugeridas;
//! - [`prefs`]: preferências locais (imagem de fundo), fora do mapa e do repositório.
//!
//! [`backend`] roda no controlador (tokio) e [`ui`] é a interface egui por cima.

pub mod archetypes;
pub mod backend;
pub mod calib;
pub mod clip;
pub mod doc;
pub mod handles;
pub mod history;
pub mod import;
pub mod prefs;
pub mod select;
pub mod ui;
pub mod validate;
pub mod view;

pub use backend::{MapCommand, MapEvent};
pub use ui::MapTab;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use arcantia_protocol::{NativeRuleAction, PvpMode, Vec3};
    use arcantia_server::content::LootDef;
    use arcantia_server::map::{self, MapPack, ObjectType};

    use super::doc::{Category, TakenIds, new_entry};
    use super::history::Document;

    /// Um mapa com um pouco de tudo, editado pelo documento, gravado e lido de volta igual.
    #[test]
    fn save_and_read_back_is_identical() {
        let dir = std::env::temp_dir().join(format!("arcantia-editor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pack = MapPack {
            dir: dir.clone(),
            sources: Vec::new(),
        };
        let mut doc = Document::new(pack.editor_map(), pack.editor_path());
        let mut taken = TakenIds::default();
        for (i, category) in Category::ALL.into_iter().enumerate() {
            let at = [i as f32 * 100.0, -50.5, 12.25];
            new_entry(category, at, &mut taken, None, &doc.map).push_into(&mut doc.map);
        }
        let chest = doc
            .map
            .object
            .iter_mut()
            .find(|o| o.kind == ObjectType::Chest)
            .unwrap();
        chest.chest.loot.push(LootDef {
            item: "pocao".into(),
            chance: 0.25,
            min: 1,
            max: 2,
        });
        chest.tags = vec!["teste".into(), "porão".into()];
        doc.map.zone[0].pvp = Some(PvpMode::PvpEnforced);
        doc.map.zone[0].respawn = Some([1.0, 2.0, 3.0]);
        // Viagem rápida com destino separado do marcador (origem → alcance → destino).
        doc.map.waypoint[0].arrival = Some([700.0, -40.0, 15.5]);
        doc.map.waypoint[0].arrival_yaw = Some(-45.0);
        doc.map.native[0].class = "BP_Torch_C".into();
        doc.map.native[0].action = NativeRuleAction::Passable;
        doc.map.object[0].archetype = "BP_Crates_B_C".into();
        doc.map.object[0].position = map::to_array(Vec3::new(0.1, 0.2, 0.3));
        doc.map.spawn[0].entity = "troll".into();
        doc.map.spawn[0].respawn_secs = Some(90);
        assert!(doc.commit("tudo", None, 0.0));
        assert!(doc.is_dirty());

        map::save(&doc.path, &doc.map).unwrap();
        doc.mark_saved();
        assert!(!doc.is_dirty());
        let text = std::fs::read_to_string(&doc.path).unwrap();
        let back = map::parse(&doc.path, &text).unwrap();
        assert_eq!(back, doc.map);
        let reread = MapPack::read(&dir).unwrap();
        assert_eq!(reread.editor_map(), doc.map);
        assert_eq!(reread.editor_path(), PathBuf::from(&doc.path));
        assert!(
            map::validate_map(&back, None).is_empty(),
            "{:?}",
            map::validate_map(&back, None)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
