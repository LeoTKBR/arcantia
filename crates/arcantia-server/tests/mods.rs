//! Mods de ponta a ponta: servidor real em 127.0.0.1 (banco em memória), clientes reais e scripts
//! lidos de uma pasta temporária.

#![allow(clippy::unwrap_used)] // testes podem usar unwrap

use std::path::{Path, PathBuf};
use std::time::Duration;

use arcantia_net::ClientSession;
use arcantia_protocol::*;
use arcantia_server::config::{ChatConfig, ModsConfig};
use arcantia_server::content::ContentPack;
use arcantia_server::mods::{ModInfo, ModState, Permission};
use arcantia_server::testkit::TestServer;
use arcantia_server::{ServerConfig, Store};

const CONTENT: &str = r#"
    [[item]]
    id = "pocao"
    name = "Poção"
    max_stack = 10
    [[creature]]
    id = "rato"
    name = "Rato"
    archetype = "BP_Rat_C"
    level = 1
    health = 10.0
    damage = { min = 1.0, max = 1.0 }
"#;

/// Pasta de mods que some no fim do teste.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("arcantia-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Mod nosso, de um script só.
    fn add(&self, id: &str, extra: &str, script: &str) {
        self.write(
            &format!("{id}/mod.toml"),
            &format!("id = '{id}'\nname = '{id}'\nversion = '1'\napi = 1\n{extra}"),
        );
        self.write(&format!("{id}/server/main.js"), script);
    }

    fn config(&self, mods: ModsConfig) -> ServerConfig {
        ServerConfig {
            mods: ModsConfig {
                dir: self.0.clone(),
                ..mods
            },
            chat: ChatConfig {
                flood_max_messages: 100,
                ..ChatConfig::default()
            },
            ..ServerConfig::default()
        }
    }

    async fn start(&self, mods: ModsConfig) -> TestServer {
        let content = ContentPack::from_sources([("x.toml".into(), CONTENT)]).unwrap();
        TestServer::start_with_content(self.config(mods), content)
            .await
            .unwrap()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn wait_for<T>(
    session: &mut ClientSession,
    what: &str,
    mut pick: impl FnMut(&ServerMessage) -> Option<T>,
) -> T {
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let msg = session.control.recv::<ServerMessage>().await.unwrap();
            if let Some(v) = pick(&msg) {
                return v;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("tempo esgotado esperando {what}"))
}

async fn notice(session: &mut ClientSession) -> String {
    wait_for(session, "Notice", |m| match m {
        ServerMessage::Notice { text } => Some(text.clone()),
        _ => None,
    })
    .await
}

async fn heard(session: &mut ClientSession) -> String {
    wait_for(session, "Chat", |m| match m {
        ServerMessage::Chat { text, .. } => Some(text.clone()),
        _ => None,
    })
    .await
}

async fn say(session: &mut ClientSession, text: &str) {
    session
        .control
        .send(&ClientMessage::Chat { text: text.into() })
        .await
        .unwrap();
}

/// Envia uma linha e devolve o próximo aviso.
async fn ask(session: &mut ClientSession, text: &str) -> String {
    say(session, text).await;
    notice(session).await
}

async fn join(s: &TestServer, name: &str) -> ClientSession {
    let grant = s.create_player(name).await.unwrap();
    s.connect(&grant.session_token).await.unwrap()
}

fn info(s: &TestServer, id: &str) -> ModInfo {
    let list = s.handle.mods().unwrap().list();
    list.into_iter().find(|m| m.id == id).unwrap()
}

fn failure(s: &TestServer, id: &str) -> String {
    match info(s, id).state {
        ModState::Failed(why) => why,
        other => panic!("{id}: {other:?}"),
    }
}

/// Os exemplos distribuídos funcionam como estão.
#[tokio::test]
async fn shipped_examples_run_and_storage_survives_a_restart() {
    let mods = ModsConfig {
        dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/mods"),
        compat: true,
        admins: vec!["Minerva".into()],
        permissions: [("exemplo-compativel".to_owned(), vec![Permission::Chat])].into(),
        ..ModsConfig::default()
    };
    let config = ServerConfig {
        mods,
        ..ServerConfig::default()
    };
    let store = Store::memory();
    let start =
        || TestServer::start_with_store(config.clone(), ContentPack::default(), store.clone());
    let s = start().await.unwrap();
    for id in ["boas-vindas", "exemplo-compativel"] {
        assert_eq!(info(&s, id).state, ModState::Running, "{id}");
    }
    let mut luna = join(&s, "Luna").await;
    assert!(notice(&mut luna).await.starts_with("Olá, Luna!"));
    assert_eq!(notice(&mut luna).await, "Luna chegou ao castelo.");
    assert_eq!(notice(&mut luna).await, "Bem-vindo, Luna!");
    assert_eq!(ask(&mut luna, "/ONLINE").await, "1 online: Luna");
    assert_eq!(ask(&mut luna, "/hora").await, "09:00, céu limpo");
    assert_eq!(
        ask(&mut luna, "/contagem").await,
        "1 online, 1 da sua casa."
    );
    assert!(
        ask(&mut luna, "/visitas")
            .await
            .contains("não tem permissão")
    );
    let help = ask(&mut luna, "/ajuda").await;
    assert_eq!(
        help, "/hora: a hora e o clima do mundo",
        "sem o de moderador"
    );
    s.shutdown().await;

    let s = start().await.unwrap();
    let mut minerva = join(&s, "Minerva").await;
    for _ in 0..3 {
        notice(&mut minerva).await;
    }
    assert_eq!(ask(&mut minerva, "/visitas").await, "Entradas até hoje: 2");
    s.shutdown().await;
}

#[tokio::test]
async fn commands_stay_out_of_the_chat_and_the_chat_can_be_filtered() {
    let dir = Dir::new("chat");
    dir.add(
        "filtro",
        "permissions = ['chat.filter', 'commands', 'chat']",
        r#"
        arcantia.on("chat", (player, text) => {
          if (text.includes("feio")) return false;
          if (text === "lento") while (true) {}
          return text.replace("snape", "Severo");
        });
        arcantia.on("command", (player, name) => name !== "proibido");
        arcantia.command("proibido", (player) => player.sendMessage("não devia"));
        arcantia.command("eco", (player, args, raw) => player.sendMessage(`${args.length} ${raw}`));
        arcantia.command("quebra", () => nada.x);
        "#,
    );
    dir.add(
        "curioso",
        "",
        r#"arcantia.on("chat", () => false); arcantia.on("chat", (p, text) => arcantia.log(text));"#,
    );
    let s = dir.start(ModsConfig::default()).await;
    let mut a = join(&s, "Luna").await;
    let mut b = join(&s, "Ron").await;
    say(&mut a, "/eco Um  dois").await;
    say(&mut a, "feio").await;
    say(&mut a, "oi snape").await;
    say(&mut a, "lento").await;
    say(&mut a, "/proibido").await;
    assert_eq!(
        heard(&mut b).await,
        "oi Severo",
        "comando e cancelada não chegam"
    );
    assert_eq!(
        heard(&mut b).await,
        "lento",
        "quem demora não segura o chat"
    );
    assert_eq!(notice(&mut a).await, "2 Um  dois");
    assert!(ask(&mut a, "/nada").await.contains("desconhecido: /nada"));
    assert!(ask(&mut a, "/quebra").await.contains("falhou"));
    // Replies can arrive before the mod status snapshot is published.
    let filtro = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let status = info(&s, "filtro");
            if status.errors >= 2 {
                break status;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("mod errors were not published");
    assert_eq!((filtro.state, filtro.errors), (ModState::Running, 2));
    assert!(filtro.last_error.unwrap().contains("nada is not defined"));
    let curioso = info(&s, "curioso").last_error.unwrap();
    assert!(
        curioso.contains("falta a permissão \"chat.filter\""),
        "{curioso}"
    );
    s.shutdown().await;
}

/// Uma função por permissão: sem declarar, erro que explica; declarada e tirada pelo dono, também.
#[tokio::test]
async fn permissions_are_enforced() {
    let dir = Dir::new("permissoes");
    let script = r#"
        const tenta = (fn) => { try { fn(); return "ok"; } catch (e) { return e.message; } };
        const usos = {
          chat: () => arcantia.world.broadcast("oi"),
          world: () => arcantia.world.setTime(8),
          items: () => arcantia.players.list().forEach((p) => p.addGold(1)),
          npcs: () => arcantia.world.spawnEntity("rato", { x: 0, y: 0, z: 0 }).remove(),
          storage: () => arcantia.storage.set("a", 1),
          commands: () => arcantia.command("z", () => {}),
        };
        for (const [nome, fn] of Object.entries(usos)) arcantia.log.error(`${nome}=${tenta(fn)}`);
        arcantia.exports("tudo", () => Object.entries(usos).map(([n, fn]) => [n, tenta(fn)]));
        arcantia.exports("kick", () => { arcantia.players.list()[0].kick("fora"); });
    "#;
    let all = "permissions = ['chat', 'world', 'items', 'npcs', 'storage', 'commands']";
    dir.add("pode", all, script);
    dir.add("naopode", "", script);
    dir.add("tirado", all, script);
    dir.add(
        "relator",
        "permissions = ['commands', 'chat']\ndependencies = ['pode', 'naopode', 'tirado']",
        r#"
        arcantia.command("relate", (player, [id]) => {
          const ruins = arcantia.mod(id).tudo().filter(([, r]) => r !== "ok");
          player.sendMessage(ruins.length ? ruins.map(([, r]) => r).join("\n") : "tudo ok");
        });
        arcantia.command("kick", () => arcantia.mod("pode").kick());
        "#,
    );
    let s = dir
        .start(ModsConfig {
            permissions: [("tirado".to_owned(), vec![Permission::World])].into(),
            ..ModsConfig::default()
        })
        .await;
    let mut luna = join(&s, "Luna").await;
    loop {
        // "oi" de quem pode, inclusive enquanto relata.
        let text = ask(&mut luna, "/relate pode").await;
        if text == "tudo ok" {
            break;
        }
        assert_eq!(text, "oi");
    }
    say(&mut luna, "/relate naopode").await;
    for permission in ["chat", "world", "items", "npcs", "storage", "commands"] {
        let mut text = notice(&mut luna).await;
        while text == "oi" || text == "tudo ok" {
            text = notice(&mut luna).await;
        }
        let expected = format!("falta a permissão \"{permission}\": acrescente-a");
        assert!(text.starts_with(&expected), "{text}");
    }
    say(&mut luna, "/relate tirado").await;
    for permission in ["chat", "items", "npcs", "storage", "commands"] {
        let text = notice(&mut luna).await;
        let expected = format!("o dono do servidor não liberou \"{permission}\"");
        assert!(text.starts_with(&expected), "{text}");
    }
    assert_eq!(info(&s, "tirado").permissions, [Permission::World].into());
    assert!(ask(&mut luna, "/kick").await.contains("falhou"));
    // The chat reply can arrive before the mod status snapshot is published.
    let error = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let Some(error) = info(&s, "relator").last_error {
                break error;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("mod error was not published");
    assert!(
        error.contains("pode: falta a permissão \"players.kick\""),
        "{error}"
    );
    assert_eq!(s.handle.players().await.len(), 1, "ninguém foi expulso");
    s.shutdown().await;
}

#[tokio::test]
async fn a_bad_mod_is_suspended_and_the_server_goes_on() {
    let dir = Dir::new("suspenso");
    dir.add(
        "travado",
        "permissions = ['commands']",
        r#"arcantia.command("trava", () => { while (true) {} });"#,
    );
    dir.add(
        "guloso",
        "",
        r#"const l = []; arcantia.on("levelUp", () => {});
           setInterval(() => { while (true) l.push("x".repeat(1000) + l.length); }, 50);"#,
    );
    dir.add("sintaxe", "", "const = 1;");
    dir.add("lerdo", "", "while (true) {}");
    dir.add("orfao", "dependencies = ['sintaxe']", "");
    dir.add(
        "certo",
        "permissions = ['commands', 'chat']",
        r#"arcantia.command("vivo", (p) => p.sendMessage("sim"));"#,
    );
    let s = dir
        .start(ModsConfig {
            time_limit_ms: 20,
            memory_mb: 8,
            max_errors: 3,
            ..ModsConfig::default()
        })
        .await;
    assert!(failure(&s, "sintaxe").contains("SyntaxError"));
    assert!(failure(&s, "lerdo").contains("limite de 200 ms"));
    assert!(failure(&s, "orfao").contains("\"sintaxe\", que não carregou"));

    let mut luna = join(&s, "Luna").await;
    for _ in 0..3 {
        assert!(ask(&mut luna, "/trava").await.contains("/trava falhou"));
    }
    assert!(ask(&mut luna, "/trava").await.contains("desconhecido"));
    let ModState::Suspended(why) = info(&s, "travado").state else {
        panic!("deveria estar suspenso");
    };
    assert!(why.contains("limite de 20 ms"), "{why}");
    for _ in 0..100 {
        if matches!(info(&s, "guloso").state, ModState::Suspended(_)) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(matches!(info(&s, "guloso").state, ModState::Suspended(_)));
    assert_eq!(ask(&mut luna, "/vivo").await, "sim");

    // O dono conserta e recarrega.
    dir.add(
        "travado",
        "permissions = ['commands', 'chat']",
        r#"arcantia.command("trava", (p) => p.sendMessage("consertado"));"#,
    );
    dir.add("sintaxe", "", "");
    let mods = s.handle.mods().unwrap();
    mods.reload(Some("travado")).await;
    assert_eq!(ask(&mut luna, "/trava").await, "consertado");
    mods.reload(Some("sintaxe")).await;
    assert_eq!(
        info(&s, "orfao").state,
        ModState::Running,
        "dependência voltou"
    );
    s.shutdown().await;
}

#[tokio::test]
async fn mods_change_the_world_and_clean_up_after_themselves() {
    let dir = Dir::new("mundo");
    dir.add(
        "mestre",
        "permissions = ['chat', 'commands', 'items', 'npcs', 'world', 'map']\n[config]\nitem = 'pocao'",
        r#"
        arcantia.command("kit", (p) => {
          const deu = p.giveItem(arcantia.config.item, 12, "kit");
          const tirou = [p.takeItem("pocao", 11), p.takeItem("pocao", 4)];
          const ouro = [p.addGold(50, "kit"), p.addGold(-1000), p.gold];
          p.sendMessage(JSON.stringify([deu, tirou, ouro, p.inventory().items]));
        });
        arcantia.command("ratos", (p) => {
          const r = arcantia.world.spawnEntity("rato", p.position ?? { x: 0, y: 0, z: 0 });
          arcantia.world.spawnEntity("rato", { x: 1, y: 2, z: 3 });
          p.sendMessage(`${r.name} ${r.alive} ${arcantia.world.entity(r.id).exists} ${r.remove()} ${r.exists}`);
        });
        arcantia.command("noite", (p) => {
          arcantia.world.setTime(23, 30);
          arcantia.world.setWeather("storm");
          const { hour, minute, weather } = arcantia.world.time;
          p.sendMessage(`${hour}:${minute} ${weather}`);
        });
        arcantia.command("voar", (p) => {
          const ok = p.teleport(100, 200, 300, 90);
          let erro = "";
          try { p.teleport(NaN, 0, 0); } catch (e) { erro = e.message; }
          p.sendMessage(`${ok} ${erro !== ""}`);
        });
        arcantia.command("depois", (p) => {
          let n = 0;
          const t = setInterval(() => { if (++n === 3) { clearInterval(t); arcantia.emit("fim", p, n); } }, 50);
        });
        arcantia.on("modStop", () => arcantia.world.broadcast("até logo"));
        "#,
    );
    dir.add(
        "ouvinte",
        "permissions = ['chat']",
        r#"arcantia.on("mestre:fim", (p, n) => p.sendMessage(`${p.nickname} ${n} ${p.online}`));"#,
    );
    let s = dir.start(ModsConfig::default()).await;
    let mut luna = join(&s, "Luna").await;
    assert_eq!(
        ask(&mut luna, "/kit").await,
        r#"[10,[false,true],[true,false,150],[{"item":"pocao","quantity":6}]]"#
    );
    assert_eq!(ask(&mut luna, "/ratos").await, "Rato true true true false");
    assert_eq!(s.handle.metrics().await.entities_total, 1);
    assert_eq!(ask(&mut luna, "/noite").await, "23:30 storm");
    // Teleporte de mod (permissão `map`): o mesmo caminho do mapa; posição inválida é recusada.
    say(&mut luna, "/voar").await;
    let (position, yaw) = wait_for(&mut luna, "Teleported", |m| match m {
        ServerMessage::Teleported { position, yaw, .. } => Some((*position, *yaw)),
        _ => None,
    })
    .await;
    assert_eq!((position, yaw), (Vec3::new(100.0, 200.0, 300.0), 90.0));
    assert_eq!(notice(&mut luna).await, "true true");
    assert_eq!(ask(&mut luna, "/depois").await, "Luna 3 true");

    s.handle.mods().unwrap().set_enabled("mestre", false).await;
    assert_eq!(info(&s, "mestre").state, ModState::Disabled);
    assert_eq!(notice(&mut luna).await, "até logo");
    assert_eq!(
        s.handle.metrics().await.entities_total,
        0,
        "levou as criaturas"
    );
    assert!(ask(&mut luna, "/kit").await.contains("desconhecido"));
    s.handle.mods().unwrap().set_enabled("mestre", true).await;
    assert_eq!(ask(&mut luna, "/noite").await, "23:30 storm");
    s.shutdown().await;
}

/// Um mod não remove a criatura ou o NPC criado por outro; quem criou, sim.
#[tokio::test]
async fn only_the_mod_that_spawned_an_entity_removes_it() {
    let dir = Dir::new("dono");
    dir.add(
        "dono",
        "permissions = ['npcs', 'commands', 'chat']",
        r#"
        let id = null;
        arcantia.exports("id", () => id);
        arcantia.command("cria", (p) => {
          id = arcantia.world.spawnEntity("rato", { x: 0, y: 0, z: 0 }).id;
          p.sendMessage("criou");
        });
        arcantia.command("tira", (p) => p.sendMessage(`${arcantia.world.removeEntity(id)}`));
        "#,
    );
    dir.add(
        "intruso",
        "permissions = ['npcs', 'commands', 'chat']\ndependencies = ['dono']",
        r#"
        const tenta = (fn) => { try { return String(fn()); } catch (e) { return e.message; } };
        arcantia.command("rouba", (p) => {
          const id = arcantia.mod("dono").id();
          p.sendMessage(tenta(() => arcantia.world.removeEntity(id)));
          p.sendMessage(tenta(() => arcantia.world.entity(id).remove()));
        });
        "#,
    );
    let s = dir.start(ModsConfig::default()).await;
    let mut luna = join(&s, "Luna").await;
    assert_eq!(ask(&mut luna, "/cria").await, "criou");
    say(&mut luna, "/rouba").await;
    for _ in 0..2 {
        let text = notice(&mut luna).await;
        assert!(text.contains("foi criada por outro mod"), "{text}");
    }
    assert_eq!(
        s.handle.metrics().await.entities_total,
        1,
        "continua no mundo"
    );
    assert_eq!(ask(&mut luna, "/tira").await, "true");
    assert_eq!(s.handle.metrics().await.entities_total, 0);
    s.shutdown().await;
}

#[tokio::test]
async fn compat_layer_covers_the_common_names_and_refuses_the_rest() {
    let dir = Dir::new("compat");
    dir.write(
        "placar-lib/package.json",
        r#"{"name": "placar-lib", "mafiahub": {
            "sharedScripts": ["shared/regras.js"], "serverScripts": ["server/main.js"],
            "clientScripts": ["client/ui.js"], "exports": ["somar", "esquecido"]
        }}"#,
    );
    dir.write(
        "placar-lib/shared/regras.js",
        "module.exports = { vale: 5 };",
    );
    dir.write(
        "placar-lib/server/main.js",
        r#"const { vale } = require("../shared/regras.js");
           const pontos = new Map();
           Exports.register("somar", (id) => {
             pontos.set(id, (pontos.get(id) ?? 0) + vale);
             Events.emit("placar:mudou", id, pontos.get(id));
             return pontos.get(id);
           });"#,
    );
    dir.write(
        "a-jogo/package.json",
        r#"{"name": "a-jogo", "mafiahub": {
            "serverScripts": ["main.js"], "resourceDependencies": ["placar-lib"]
        }}"#,
    );
    dir.write(
        "a-jogo/main.js",
        r#"
        const vistos = new Set();
        const tenta = (fn) => { try { return String(fn()); } catch (e) { return e.message; } };
        Events.on("playerConnected", (player) => { vistos.add(player); });
        Events.on("chatMessage", (player, message) => Chat.sendToAll(`<${player.nickname}> ${message}`));
        Events.on("placar:mudou", (id, total) => PlayerManager.getById(id).sendChat(`total ${total}`));
        Events.on("chatCommand", (player, message, command, args) => {
          if (command === "somaDois") Imports.get("placar-lib").somar(player.id);
          if (command === "teste") {
            World.setTime(6, 15);
            World.setWeather("HeavyRain_01");
            player.sendChat([
              message, args.length, vistos.has(PlayerManager.getAll()[0]),
              `${World.hour}:${World.minute}`, World.weather, player.house, player.accountId.length,
            ].join("|"));
          }
          if (command === "fora") {
            player.sendChat([
              tenta(() => NPCManager.getAll()), tenta(() => player.inventory),
              tenta(() => World.setWeather("meteoros")), tenta(() => require("fs")), typeof arcantia,
              tenta(() => Events.onClient("x", () => {})),
            ].join("\n"));
          }
        });
        "#,
    );
    dir.write(
        "sem-licenca/package.json",
        r#"{"name": "sem-licenca", "mafiahub": {"server": "m.js"}}"#,
    );
    dir.write("sem-licenca/m.js", r#"Events.on("chatMessage", () => {});"#);

    let s = dir.start(ModsConfig::default()).await;
    assert!(failure(&s, "a-jogo").contains("compat = true"), "opt-in");
    s.shutdown().await;

    let s = dir
        .start(ModsConfig {
            compat: true,
            permissions: [(
                "a-jogo".to_owned(),
                vec![Permission::Chat, Permission::ChatFilter, Permission::World],
            )]
            .into(),
            ..ModsConfig::default()
        })
        .await;
    let denied = failure(&s, "sem-licenca");
    assert!(
        denied.contains("\"sem-licenca\" = [\"chat.filter\"]"),
        "{denied}"
    );
    let warnings = info(&s, "placar-lib").warnings.join("; ");
    assert!(
        warnings.contains("client/ui.js") && warnings.contains("esquecido"),
        "{warnings}"
    );

    let mut luna = join(&s, "Luna").await;
    assert_eq!(
        ask(&mut luna, "/teste um dois").await,
        "/teste um dois|2|true|6:15|rain|Hufflepuff|32"
    );
    assert_eq!(ask(&mut luna, "/somaDois").await, "total 5");
    assert_eq!(ask(&mut luna, "/somaDois").await, "total 10");
    say(&mut luna, "oi").await;
    assert_eq!(
        notice(&mut luna).await,
        "<Luna> oi",
        "quem ouve o chat repassa"
    );
    say(&mut luna, "/fora").await;
    for expected in [
        "NPCManager is not defined",
        "player.inventory: não suportado pela camada de compatibilidade",
        "World.setWeather(\"meteoros\"): não suportado",
        "require(\"fs\")",
        "undefined",
        "Events.onClient: não suportado",
    ] {
        let text = notice(&mut luna).await;
        assert!(text.contains(expected), "{text}");
    }
    s.shutdown().await;
}
