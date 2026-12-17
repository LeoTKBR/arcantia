//! Abertura automática de portas no roteador (UPnP IGD).
//!
//! Mapeia **UDP** (jogo, QUIC) e **TCP** (portal de contas) para esta máquina, renova o mapeamento
//! periodicamente e o remove ao encerrar. Também descobre o IP público pelo próprio roteador
//! (nenhum serviço externo é consultado).
//!
//! Falhar aqui **não** impede o servidor de subir: o anfitrião pode abrir as portas à mão.
//! Casos comuns de falha: UPnP desligado no roteador, rede corporativa, CGNAT da operadora
//! (o "IP público" do roteador é privado, 100.64.0.0/10) ou dupla camada de NAT.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use igd_next::aio::tokio::{Tokio, search_gateway};
use igd_next::{AddPortError, PortMappingProtocol, SearchOptions};
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

/// Duração pedida para o mapeamento. Renovamos na metade.
const LEASE_SECS: u32 = 60 * 60;
const SEARCH_TIMEOUT: Duration = Duration::from_secs(5);

/// Resultado da tentativa de abrir as portas.
#[derive(Debug, Clone, Default)]
pub struct UpnpReport {
    /// IP público informado pelo roteador.
    pub external_ip: Option<IpAddr>,
    /// Mapeamentos criados, ex.: `"UDP 7777"`.
    pub mapped: Vec<String>,
    /// Motivo de falha (parcial ou total).
    pub error: Option<String>,
}

impl UpnpReport {
    /// IP do roteador é privado/CGNAT: jogadores de fora não alcançam mesmo com UPnP.
    pub fn behind_cgnat(&self) -> bool {
        match self.external_ip {
            Some(IpAddr::V4(ip)) => is_private_or_cgnat(ip),
            _ => false,
        }
    }
}

pub fn is_private_or_cgnat(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || (o[0] == 100 && (64..128).contains(&o[1]))
}

/// Tarefa de UPnP em execução.
#[derive(Debug)]
pub struct UpnpHandle {
    report: Option<oneshot::Receiver<UpnpReport>>,
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl UpnpHandle {
    /// Espera o resultado da primeira tentativa (no máximo `timeout`).
    pub async fn report(&mut self, timeout: Duration) -> UpnpReport {
        let Some(rx) = self.report.take() else {
            return UpnpReport::default();
        };
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(r)) => r,
            _ => UpnpReport {
                error: Some("o roteador não respondeu a tempo".into()),
                ..Default::default()
            },
        }
    }

    /// Remove os mapeamentos e encerra a tarefa.
    pub async fn shutdown(self) {
        let _ = self.stop.send(true);
        let _ = tokio::time::timeout(Duration::from_secs(5), self.task).await;
    }
}

/// Inicia o UPnP para as portas do jogo (UDP) e do portal de contas (TCP).
pub fn spawn(game_port: u16, accounts_port: u16) -> UpnpHandle {
    let (report_tx, report_rx) = oneshot::channel();
    let (stop_tx, stop_rx) = watch::channel(false);
    let task = tokio::spawn(run(game_port, accounts_port, report_tx, stop_rx));
    UpnpHandle {
        report: Some(report_rx),
        stop: stop_tx,
        task,
    }
}

type Gateway = igd_next::aio::Gateway<Tokio>;

async fn run(
    game_port: u16,
    accounts_port: u16,
    report_tx: oneshot::Sender<UpnpReport>,
    mut stop: watch::Receiver<bool>,
) {
    let mappings = [
        (PortMappingProtocol::UDP, game_port, "HLMP jogo (QUIC)"),
        (PortMappingProtocol::TCP, accounts_port, "HLMP contas"),
    ];
    let mut options = SearchOptions::default();
    options.timeout = Some(SEARCH_TIMEOUT);
    let gateway = match search_gateway(options).await {
        Ok(g) => g,
        Err(e) => {
            let _ = report_tx.send(UpnpReport {
                error: Some(format!("roteador com UPnP não encontrado: {e}")),
                ..Default::default()
            });
            return;
        }
    };
    let Some(local_ip) = local_ip_towards(gateway.addr) else {
        let _ = report_tx.send(UpnpReport {
            error: Some("não foi possível descobrir o IP local desta máquina".into()),
            ..Default::default()
        });
        return;
    };
    debug!(gateway = %gateway.addr, %local_ip, "roteador UPnP encontrado");

    let mut report = UpnpReport::default();
    let mut lease = LEASE_SECS;
    let mut errors = Vec::new();
    for (proto, port, desc) in mappings {
        match map(&gateway, proto, port, local_ip, &mut lease, desc).await {
            Ok(()) => report.mapped.push(format!("{proto} {port}")),
            Err(e) => errors.push(format!("{proto} {port}: {e}")),
        }
    }
    report.external_ip = gateway.get_external_ip().await.ok();
    if !errors.is_empty() {
        report.error = Some(errors.join("; "));
    }
    let mapped_any = !report.mapped.is_empty();
    let _ = report_tx.send(report);
    if !mapped_any {
        return;
    }

    // Renovação periódica (roteadores com lease permanente dispensam).
    loop {
        if lease == 0 {
            let _ = stop.changed().await;
            break;
        }
        let wait = Duration::from_secs(u64::from(lease / 2));
        tokio::select! {
            _ = tokio::time::sleep(wait) => {
                for (proto, port, desc) in mappings {
                    if let Err(e) = map(&gateway, proto, port, local_ip, &mut lease, desc).await {
                        warn!(%proto, port, "falha ao renovar UPnP: {e}");
                    }
                }
            }
            _ = stop.changed() => break,
        }
    }
    for (proto, port, _) in mappings {
        match gateway.remove_port(proto, port).await {
            Ok(()) => info!(%proto, port, "porta fechada no roteador (UPnP)"),
            Err(e) => debug!(%proto, port, "remoção UPnP falhou: {e}"),
        }
    }
}

async fn map(
    gateway: &Gateway,
    proto: PortMappingProtocol,
    port: u16,
    local_ip: Ipv4Addr,
    lease: &mut u32,
    desc: &str,
) -> Result<(), AddPortError> {
    let local = SocketAddr::new(IpAddr::V4(local_ip), port);
    match gateway.add_port(proto, port, local, *lease, desc).await {
        Err(AddPortError::OnlyPermanentLeasesSupported) if *lease != 0 => {
            *lease = 0;
            gateway.add_port(proto, port, local, 0, desc).await
        }
        other => other,
    }
}

/// IP local da interface usada para chegar em `target` (sem enviar pacotes: `connect` em UDP
/// só escolhe a rota).
pub fn local_ip_towards(target: SocketAddr) -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    socket.connect(target).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cgnat_and_private() {
        assert!(is_private_or_cgnat(Ipv4Addr::new(100, 64, 1, 1)));
        assert!(is_private_or_cgnat(Ipv4Addr::new(192, 168, 0, 10)));
        assert!(!is_private_or_cgnat(Ipv4Addr::new(100, 128, 0, 1)));
        assert!(!is_private_or_cgnat(Ipv4Addr::new(8, 8, 8, 8)));
        let r = UpnpReport {
            external_ip: Some(IpAddr::V4(Ipv4Addr::new(100, 70, 0, 1))),
            ..Default::default()
        };
        assert!(r.behind_cgnat());
    }
}
