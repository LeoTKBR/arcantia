//! Lado do controlador (tokio) do editor do mapa: ler e gravar no disco, publicar, visão ao
//! vivo, teleporte e importação do jogo. A interface só manda [`MapCommand`] e recebe
//! [`MapEvent`]; nada aqui bloqueia a thread do egui.

use std::path::{Path, PathBuf};

use arcantia_protocol::{NativeObject, PlayerId, Vec3};
use arcantia_server::ServerConfig;
use arcantia_server::content::ContentPack;
use arcantia_server::host::Host;
use arcantia_server::map::{self, MapFile, MapPack};
use arcantia_server::world::map::{LiveView, MapApplied};
use tracing::{info, warn};

/// Pedido da aba Mapa.
#[derive(Debug)]
pub enum MapCommand {
    /// Lê a pasta do mapa e o conteúdo (do servidor no ar ou do disco).
    Load,
    /// Grava o arquivo do editor; com `publish`, publica em seguida (se gravou).
    Save {
        path: PathBuf,
        map: Box<MapFile>,
        publish: Option<Box<MapFile>>,
    },
    /// Publica o mapa somado no servidor no ar.
    Publish(Box<MapFile>),
    /// Posições ao vivo.
    Live,
    /// Leva um jogador a um lugar.
    Teleport {
        player_id: PlayerId,
        nickname: String,
        position: Vec3,
        yaw: f32,
    },
    /// Pede ao mod de um jogador os objetos nativos em volta dele.
    Export { player_id: PlayerId, radius: f32 },
    /// Desiste da importação em andamento.
    CancelExport,
}

/// O que foi lido para o editor.
#[derive(Debug)]
pub struct Loaded {
    pub pack: MapPack,
    /// `None` se o `content/` não pôde ser lido (o editor valida sem ele).
    pub content: Option<ContentPack>,
    pub content_error: Option<String>,
    /// Veio do servidor no ar (conteúdo e pasta em vigor) ou do disco.
    pub from_server: bool,
}

/// Resposta para a aba Mapa.
#[derive(Debug)]
pub enum MapEvent {
    Loaded(Box<Result<Loaded, String>>),
    /// Gravou (o caminho) ou o erro.
    Saved(Result<PathBuf, String>),
    Published(Result<MapApplied, Vec<String>>),
    Live(Box<LiveView>),
    Exported(Result<Vec<NativeObject>, String>),
    /// Teleporte pedido (mensagem para a interface).
    Teleported(String),
}

/// Lê a pasta do mapa e o conteúdo.
pub async fn load(host: Option<&Host>, config_path: &Path) -> Result<Loaded, String> {
    let running = host.map(|h| (h.config.map_dir.clone(), h.content.clone()));
    let config_path = config_path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let (dir, content, content_error, from_server) = match running {
            Some((dir, content)) => (dir, Some(content), None, true),
            None => {
                let (config, _) =
                    ServerConfig::load_or_create(&config_path).map_err(|e| format!("{e:#}"))?;
                match ContentPack::load(&config.content_dir) {
                    Ok(content) => (config.map_dir, Some(content), None, false),
                    Err(e) => (config.map_dir, None, Some(e.to_string()), false),
                }
            }
        };
        let pack = MapPack::read(&dir).map_err(|e| e.to_string())?;
        info!(
            pasta = %dir.display(),
            arquivos = pack.sources.len(),
            "mapa aberto no editor"
        );
        Ok(Loaded {
            pack,
            content,
            content_error,
            from_server,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Grava o arquivo do editor.
pub async fn save(path: PathBuf, map: MapFile) -> Result<PathBuf, String> {
    tokio::task::spawn_blocking(move || {
        map::save(&path, &map).map_err(|e| e.to_string())?;
        info!(arquivo = %path.display(), entradas = map.len(), "mapa gravado pelo editor");
        Ok(path)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Publica no servidor (ou explica por que não deu).
pub async fn publish(host: Option<&Host>, map: MapFile) -> Result<MapApplied, Vec<String>> {
    let Some(h) = host else {
        return Err(vec![
            "o servidor não está rodando: inicie-o para publicar".into(),
        ]);
    };
    let result = h.server.apply_map(map).await;
    match &result {
        Ok(applied) => info!(?applied, "mapa publicado pelo editor"),
        Err(errors) => warn!(problemas = errors.len(), "mapa recusado pelo servidor"),
    }
    result
}

/// Teleporta e devolve a mensagem para a interface.
pub async fn teleport(
    host: Option<&Host>,
    player_id: PlayerId,
    nickname: &str,
    position: Vec3,
    yaw: f32,
) -> String {
    match host {
        Some(h) => match h
            .server
            .teleport_player(player_id, position, yaw, "editor do mapa")
            .await
        {
            Ok(()) => format!(
                "{nickname} levado para ({:.1}, {:.1}, {:.1}) m.",
                position.x / 100.0,
                position.y / 100.0,
                position.z / 100.0
            ),
            Err(why) => format!("Não deu para teleportar {nickname}: {why}."),
        },
        None => "o servidor não está rodando".into(),
    }
}
