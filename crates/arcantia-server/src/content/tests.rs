use super::*;

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/content")
}

#[test]
fn shipped_examples_are_valid() {
    let pack = ContentPack::load(&examples_dir()).unwrap();
    assert!(pack.warnings.is_empty(), "{:?}", pack.warnings);
    assert!(pack.creatures.contains_key("troll_da_montanha"));
    assert!(pack.npcs.contains_key("vendedor_de_pocoes"));
    assert_eq!(pack.creatures["troll_da_montanha"].abilities.len(), 2);
    assert_eq!(
        pack.spawned_entities(),
        7,
        "1 troll + 5 aranhas + 1 vendedor"
    );
    assert!(pack.files.len() >= 5);
    // Saque e lojas apontam para itens definidos; feitiços com efeito do jogo.
    for id in [
        "pocao_wiggenweld",
        "pocao_edurus",
        "osso_de_troll",
        "seda_de_aranha",
    ] {
        assert!(pack.items.contains_key(id), "{id}");
    }
    assert!(pack.spells.len() >= 5);
    assert!(
        pack.spells
            .values()
            .all(|s| s.effect.ends_with("SpellTool"))
    );
    assert!(
        pack.spells
            .values()
            .any(|s| s.kind == arcantia_protocol::SpellKind::Heal)
    );
    let infos = pack.spell_infos();
    assert_eq!(infos.len(), pack.spells.len());
}

#[test]
fn items_and_spells_are_validated() {
    let text = r#"
        [[item]]
        id = "pocao"
        name = ""
        max_stack = 0

        [[spell]]
        id = "raio"
        name = "Raio"
        effect = "  "
        amount = -1.0
        range = 0.0
        cooldown_secs = -2.0
        level_required = 0

        [[creature]]
        id = "lobo"
        name = "Lobo"
        archetype = "BP_Wolf_C"
        health = 100.0
        damage = { min = 1.0, max = 2.0 }
        gold = { min = 5, max = 1 }
        loot = [{ item = "inexistente", chance = 0.5 }]

        [[npc]]
        id = "vendedor"
        name = "Vendedor"
        archetype = "NPC_Character"
        role = "merchant"
        shop = [{ item = "sumiu", price = 1 }]
    "#;
    let errs = errors(&[("x.toml", text)]);
    let all = errs.join("\n");
    for expected in [
        "item \"pocao\": name deve ter",
        "max_stack deve estar",
        "effect (nome do feitiço no jogo) é obrigatório",
        "amount deve estar",
        "range deve ser > 0",
        "cooldown_secs deve estar",
        "level_required deve estar",
        "gold precisa de min <= max",
    ] {
        assert!(all.contains(expected), "faltou \"{expected}\" em:\n{all}");
    }
    assert!(errs.iter().all(|e| e.starts_with("x.toml")), "{all}");
}

#[test]
fn spell_ids_unique_and_limited() {
    let spell = |id: &str| {
        format!(
            "[[spell]]\nid = \"{id}\"\nname = \"F\"\neffect = \"ConfringoSpellTool\"\n\
             amount = 1.0\nrange = 100.0\n"
        )
    };
    let errs = errors(&[("a.toml", &spell("raio")), ("b.toml", &spell("raio"))]);
    assert!(
        errs[0].contains("feitiço \"raio\" já definido em a.toml"),
        "{errs:?}"
    );

    let many: String = (0..=validate::MAX_SPELLS)
        .map(|i| spell(&format!("f{i}")))
        .collect();
    let errs = errors(&[("m.toml", &many)]);
    assert!(errs[0].contains("máximo é 64"), "{errs:?}");

    let ok =
        ContentPack::from_sources([(PathBuf::from("s.toml"), spell("raio").as_str())]).unwrap();
    let info = ok.spells["raio"].info();
    assert_eq!(
        (
            info.kind,
            info.school.as_str(),
            info.cooldown_ms,
            info.level_required
        ),
        (arcantia_protocol::SpellKind::Damage, "fisico", 0, 1)
    );
}

#[test]
fn missing_dir_is_empty() {
    let pack = ContentPack::load(Path::new("nao/existe")).unwrap();
    assert_eq!(pack, ContentPack::default());
}

fn errors(sources: &[(&str, &str)]) -> Vec<String> {
    match ContentPack::from_sources(sources.iter().map(|(p, t)| (PathBuf::from(p), *t))) {
        Err(ContentError::Invalid(e)) => e,
        other => panic!("esperava erro de validação: {other:?}"),
    }
}

#[test]
fn reports_every_problem_with_its_file() {
    let bad = r#"
        [[creature]]
        id = "Troll Grande"
        name = ""
        archetype = "BP_Troll_C"
        level = 500
        health = -1.0
        damage = { min = 10.0, max = 5.0 }
        resistances = { fogo = 2.0 }

        [[spawn]]
        id = "s1"
        entity = "nao_existe"
        position = [0.0, 0.0, 9999999.0]
        count = 0
    "#;
    let errs = errors(&[("criaturas/ruim.toml", bad)]);
    let text = errs.join("\n");
    for expected in [
        "id inválido",
        "name deve ter",
        "level deve estar",
        "health deve ser",
        "damage precisa",
        "resistances.fogo",
        "não é uma criatura nem um NPC",
        "position fora do mundo",
        "count deve estar",
    ] {
        assert!(text.contains(expected), "faltou \"{expected}\" em:\n{text}");
    }
    assert!(errs.iter().all(|e| e.starts_with("criaturas/ruim.toml")));
}

#[test]
fn duplicate_ids_across_files() {
    let a = r#"
        [[creature]]
        id = "lobo"
        name = "Lobo"
        archetype = "BP_Wolf_C"
        health = 100.0
        damage = { min = 1.0, max = 2.0 }
    "#;
    let b = r#"
        [[npc]]
        id = "lobo"
        name = "Lobo Falante"
        archetype = "BP_Wolf_C"
    "#;
    let errs = errors(&[("a.toml", a), ("b.toml", b)]);
    assert!(errs[0].contains("já definido em a.toml"), "{errs:?}");
}

#[test]
fn unknown_fields_are_rejected() {
    let typo = r#"
        [[creature]]
        id = "lobo"
        name = "Lobo"
        archetype = "BP_Wolf_C"
        health = 100.0
        damage = { min = 1.0, max = 2.0 }
        helth = 5
    "#;
    let errs = errors(&[("x.toml", typo)]);
    assert!(errs[0].contains("helth"), "{errs:?}");
}

#[test]
fn spawn_can_reference_other_file_and_npc_shop_needs_merchant() {
    let creature = r#"
        [[creature]]
        id = "lobo"
        name = "Lobo"
        archetype = "BP_Wolf_C"
        health = 100.0
        damage = { min = 1.0, max = 2.0 }
    "#;
    let spawn = r#"
        [[spawn]]
        id = "alcateia"
        entity = "lobo"
        position = [0.0, 0.0, 0.0]
        count = 3
        radius = 200.0
    "#;
    let ok = ContentPack::from_sources([
        (PathBuf::from("s.toml"), spawn),
        (PathBuf::from("c.toml"), creature),
    ])
    .unwrap();
    assert_eq!(ok.spawned_entities(), 3);

    let npc = r#"
        [[npc]]
        id = "guarda"
        name = "Guarda"
        archetype = "BP_Guard_C"
        role = "guard"
        shop = [{ item = "espada", price = 1 }]
    "#;
    let errs = errors(&[("n.toml", npc)]);
    assert!(errs[0].contains("merchant"), "{errs:?}");
}

/// Conteúdo antigo (sem `[[item]]`) continua subindo: itens citados viram implícitos, com aviso.
#[test]
fn undefined_items_become_implicit_with_warning() {
    let text = r#"
        [[creature]]
        id = "lobo"
        name = "Lobo"
        archetype = "BP_Enemy_Character_C"
        health = 100.0
        damage = { min = 1.0, max = 2.0 }
        loot = [{ item = "pele_de_lobo", chance = 0.5 }]

        [[npc]]
        id = "vendedor"
        name = "Vendedor"
        archetype = "NPC_Character"
        role = "merchant"
        shop = [{ item = "pocao", price = 1 }, { item = "pele_de_lobo", price = 3 }]
    "#;
    let pack =
        ContentPack::from_sources([(std::path::PathBuf::from("antigo.toml"), text)]).unwrap();
    assert_eq!(pack.items["pele_de_lobo"].name, "pele_de_lobo");
    assert!(pack.items.contains_key("pocao"));
    assert_eq!(pack.warnings.len(), 3, "{:?}", pack.warnings);
    assert!(
        pack.warnings
            .iter()
            .all(|w| w.starts_with("antigo.toml") && w.contains("implícito"))
    );
    assert_eq!(pack.item_infos().len(), 2);
}
