//! NAT-PMP e PCP: a alternativa ao UPnP em vários roteadores (Apple, Mikrotik, OpenWrt, pfSense).

use std::net::{IpAddr, Ipv4Addr};
use std::num::NonZeroU16;
use std::time::Duration;

use crab_nat::{
    InternetProtocol, PortMapping, PortMappingOptions, PortMappingType, TimeoutConfig, natpmp,
};
use tracing::debug;

use super::{Forward, Proto};

const LEASE_SECS: u32 = 60 * 60;
/// Roteador na mesma rede: se não respondeu nisto (~1,2 s no total), não fala o protocolo.
const TIMEOUT: TimeoutConfig = TimeoutConfig {
    initial_timeout: Duration::from_millis(400),
    max_retries: 1,
    max_retry_timeout: None,
};

/// Portas abertas num roteador.
#[derive(Debug)]
pub struct Pmp {
    router: Ipv4Addr,
    mappings: Vec<(Forward, PortMapping)>,
}

/// Abre as portas. `None` = o roteador não fala NAT-PMP nem PCP.
pub async fn open(
    router: Ipv4Addr,
    lan: Ipv4Addr,
    wanted: &[Forward],
) -> Option<Result<Pmp, String>> {
    let mut pmp = Pmp {
        router,
        mappings: Vec::new(),
    };
    for &forward in wanted {
        match map(router, lan, forward).await {
            Ok(mapping) => {
                let external = mapping.external_port().get();
                let forward = Forward {
                    external,
                    ..forward
                };
                pmp.mappings.push((forward, mapping));
            }
            Err(Failure::Silent) if pmp.mappings.is_empty() => return None,
            Err(e) => {
                pmp.close().await;
                return Some(Err(format!(
                    "o roteador recusou abrir {} {}: {e}",
                    forward.proto, forward.internal
                )));
            }
        }
    }
    Some(Ok(pmp))
}

#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error("sem resposta")]
    Silent,
    #[error("{0}")]
    Refused(String),
}

async fn map(router: Ipv4Addr, lan: Ipv4Addr, forward: Forward) -> Result<PortMapping, Failure> {
    let Some(internal) = NonZeroU16::new(forward.internal) else {
        return Err(Failure::Refused("porta 0".into()));
    };
    let protocol = match forward.proto {
        Proto::Udp => InternetProtocol::Udp,
        Proto::Tcp => InternetProtocol::Tcp,
    };
    let options = PortMappingOptions {
        external_port: NonZeroU16::new(forward.external),
        lifetime_seconds: Some(LEASE_SECS),
        timeout_config: Some(TIMEOUT),
    };
    let pcp = match PortMapping::new(router.into(), lan.into(), protocol, internal, options).await {
        Ok(mapping) => return Ok(mapping),
        Err(e) => e,
    };
    // Há roteadores só de NAT-PMP que ignoram o pedido PCP em vez de recusar a versão.
    match natpmp::port_mapping(router.into(), protocol, internal, options).await {
        Ok(mapping) => Ok(mapping),
        Err(natpmp::Failure::Timeout | natpmp::Failure::Socket(_)) => {
            debug!("PCP: {pcp}; NAT-PMP sem resposta");
            Err(Failure::Silent)
        }
        Err(e) => Err(Failure::Refused(e.to_string())),
    }
}

impl Pmp {
    pub fn forwards(&self) -> impl Iterator<Item = Forward> + '_ {
        self.mappings.iter().map(|(f, _)| *f)
    }

    /// Nome do protocolo em uso.
    pub fn name(&self) -> &'static str {
        match self.mappings.first().map(|(_, m)| m.mapping_type()) {
            Some(PortMappingType::Pcp { .. }) => "PCP",
            _ => "NAT-PMP",
        }
    }

    pub async fn external_ip(&self) -> Option<IpAddr> {
        let ip = match self.mappings.first()?.1.mapping_type() {
            PortMappingType::Pcp { external_ip, .. } => external_ip,
            PortMappingType::NatPmp => natpmp::external_address(self.router.into(), Some(TIMEOUT))
                .await
                .ok()?
                .into(),
        };
        (!ip.is_unspecified()).then_some(ip)
    }

    pub async fn renew(&mut self) -> Result<(), String> {
        for (forward, mapping) in &mut self.mappings {
            mapping.renew().await.map_err(|e| e.to_string())?;
            forward.external = mapping.external_port().get();
        }
        Ok(())
    }

    pub async fn close(&self) {
        for (forward, mapping) in &self.mappings {
            if let Err((e, _)) = mapping.clone().try_drop().await {
                debug!(porta = forward.external, "remoção falhou: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::net::UdpSocket;

    use super::*;

    const WANTED: [Forward; 2] = [
        Forward::new(Proto::Udp, 7777),
        Forward::new(Proto::Tcp, 7778),
    ];

    /// Roteador só de NAT-PMP (RFC 6886), que desloca a porta de fora em `shift`.
    fn nat_pmp_answer(request: &[u8], shift: u16) -> Vec<u8> {
        let op = request[1];
        if request[0] != 0 {
            // Versão não suportada, respondendo como NAT-PMP.
            return vec![0, 128 | op, 0, 1, 0, 0, 0, 9];
        }
        let mut out = vec![0, 128 | op, 0, 0, 0, 0, 0, 9];
        if op == 0 {
            out.extend([179, 104, 1, 2]);
        } else {
            let wanted = u16::from_be_bytes([request[6], request[7]]);
            out.extend(&request[4..6]);
            out.extend((wanted + shift).to_be_bytes());
            out.extend(&request[8..12]);
        }
        out
    }

    #[tokio::test]
    async fn opens_by_nat_pmp_with_the_port_the_router_gives() {
        // A porta do protocolo é fixa (5351): um endereço de loopback só deste teste.
        let router = Ipv4Addr::new(127, 53, 51, 1);
        let socket = UdpSocket::bind((router, crab_nat::GATEWAY_PORT))
            .await
            .unwrap();
        tokio::spawn(async move {
            let mut buf = [0u8; 1100];
            loop {
                let Ok((n, from)) = socket.recv_from(&mut buf).await else {
                    continue;
                };
                let _ = socket.send_to(&nat_pmp_answer(&buf[..n], 1000), from).await;
            }
        });
        let opened = open(router, Ipv4Addr::LOCALHOST, &WANTED).await;
        let mut pmp = opened.expect("respondeu").expect("abriu");
        assert_eq!(pmp.name(), "NAT-PMP");
        let ports: Vec<_> = pmp.forwards().map(|f| f.external).collect();
        assert_eq!(ports, [8777, 8778]);
        assert_eq!(pmp.external_ip().await, Some([179, 104, 1, 2].into()));
        pmp.renew().await.unwrap();
        pmp.close().await;
    }

    #[tokio::test]
    async fn silent_router_is_not_an_error() {
        let router = Ipv4Addr::new(127, 53, 51, 2);
        let opened = open(router, Ipv4Addr::LOCALHOST, &WANTED).await;
        assert!(opened.is_none(), "{opened:?}");
    }
}
