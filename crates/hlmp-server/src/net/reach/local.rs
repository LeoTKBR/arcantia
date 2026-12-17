//! A rede vista desta máquina: placa ligada ao roteador, VPNs de jogos e IPv6.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use tracing::debug;

/// Ler as placas pode consultar o roteador (ARP); acima disto, segue só com a rota padrão.
const LIST_TIMEOUT: Duration = Duration::from_secs(4);

/// VPNs que formam uma rede entre amigos: quem está nela alcança o servidor sem abrir portas.
const FRIEND_VPNS: [(&str, &str); 5] = [
    ("tailscale", "Tailscale"),
    ("zerotier", "ZeroTier"),
    ("radmin", "Radmin VPN"),
    ("hamachi", "Hamachi"),
    ("netbird", "NetBird"),
];

/// Endereço desta máquina numa VPN de jogos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpnAddress {
    pub name: &'static str,
    pub ip: Ipv4Addr,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalNet {
    /// IP na rede do roteador.
    pub lan: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
    /// IPv6 público estável.
    pub ipv6: Option<Ipv6Addr>,
    pub vpns: Vec<VpnAddress>,
    /// A internet sai por uma VPN, e não pela placa do roteador.
    pub through_vpn: bool,
}

/// O que interessa de uma placa de rede.
#[derive(Debug, Clone, Default)]
struct Nic {
    /// Nome e descrição, em minúsculas.
    label: String,
    ipv4: Vec<Ipv4Addr>,
    ipv6: Vec<Ipv6Addr>,
    gateway: Option<Ipv4Addr>,
}

/// Alcançável de qualquer lugar da internet (não é privado, CGNAT, local nem reservado)?
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let o = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
                || ip.is_documentation()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1])))
        }
        // 2000::/3, sem 2001:db8::/32 (documentação).
        IpAddr::V6(ip) => {
            let s = ip.segments();
            s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && s[1] == 0xdb8)
        }
    }
}

/// IP local da rota até `target` (sem enviar pacotes: `connect` em UDP só escolhe a rota).
fn source_towards(target: Ipv4Addr) -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(SocketAddr::from((target, 9))).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Descobre a rede local. `bind` é o IP em que o servidor escuta (`0.0.0.0` = todos).
pub async fn discover(bind: IpAddr) -> LocalNet {
    let listing = tokio::task::spawn_blocking(list);
    let nics = match tokio::time::timeout(LIST_TIMEOUT, listing).await {
        Ok(Ok(nics)) => nics,
        _ => {
            debug!("não foi possível listar as placas de rede");
            Vec::new()
        }
    };
    // Endereço de documentação: só serve para o sistema escolher a rota padrão.
    let routed = source_towards(Ipv4Addr::new(192, 0, 2, 1));
    classify(&nics, routed, bind)
}

fn list() -> Vec<Nic> {
    netdev::get_interfaces()
        .into_iter()
        .filter(|i| i.is_up() && !i.is_loopback())
        .map(|i| Nic {
            label: format!(
                "{} {} {}",
                i.name,
                i.friendly_name.as_deref().unwrap_or_default(),
                i.description.as_deref().unwrap_or_default()
            )
            .to_lowercase(),
            ipv4: i.ipv4.iter().map(|n| n.addr()).collect(),
            ipv6: i
                .ipv6
                .iter()
                .enumerate()
                // Endereços temporários (privacidade) mudam todo dia: não servem para divulgar.
                .filter(|(n, _)| {
                    i.ipv6_addr_flags
                        .get(*n)
                        .is_none_or(|f| !f.temporary && !f.deprecated)
                })
                .map(|(_, net)| net.addr())
                .collect(),
            gateway: i.gateway.as_ref().and_then(|g| g.ipv4.first().copied()),
        })
        .collect()
}

fn friend_vpn(nic: &Nic) -> Option<&'static str> {
    FRIEND_VPNS
        .iter()
        .find(|(key, _)| nic.label.contains(key))
        .map(|&(_, name)| name)
}

fn classify(nics: &[Nic], routed: Option<Ipv4Addr>, bind: IpAddr) -> LocalNet {
    let only = match bind {
        IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    };
    let listening = |ip: &Ipv4Addr| only.is_none_or(|o| o == *ip);

    let vpns = nics
        .iter()
        .filter_map(|n| Some((friend_vpn(n)?, n.ipv4.iter().copied().find(listening)?)))
        .map(|(name, ip)| VpnAddress { name, ip })
        .collect();

    // Placas com roteador; as virtuais (WSL, Hyper-V, VirtualBox...) não têm. Entre várias
    // (cabo e Wi-Fi), a da rota padrão.
    let candidates: Vec<&Nic> = nics
        .iter()
        .filter(|n| n.gateway.is_some() && friend_vpn(n).is_none())
        .filter(|n| n.ipv4.iter().any(listening))
        .collect();
    let holds_route = |n: &Nic| routed.is_some_and(|ip| n.ipv4.contains(&ip));
    let chosen = candidates
        .iter()
        .find(|n| holds_route(n))
        .or(candidates.first())
        .copied();
    let lan = match chosen {
        Some(n) if holds_route(n) && routed.as_ref().is_some_and(listening) => routed,
        Some(n) => n.ipv4.iter().copied().find(listening),
        None => only.or(routed),
    };
    LocalNet {
        lan,
        gateway: chosen.and_then(|n| n.gateway),
        // Só escutamos em IPv6 quando o servidor atende em todos os endereços.
        ipv6: chosen
            .filter(|_| only.is_none())
            .and_then(|n| n.ipv6.iter().copied().find(|&ip| is_public(IpAddr::V6(ip)))),
        vpns,
        through_vpn: routed.is_some() && chosen.is_some_and(|n| !holds_route(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANY: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);

    fn nic(label: &str, ip: [u8; 4], gateway: Option<[u8; 4]>) -> Nic {
        Nic {
            label: label.to_lowercase(),
            ipv4: vec![ip.into()],
            ipv6: Vec::new(),
            gateway: gateway.map(Into::into),
        }
    }

    #[test]
    fn public_addresses() {
        for ip in ["8.8.8.8", "100.128.0.1", "179.104.1.1", "2804:14c::1"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "192.168.0.10",
            "10.0.0.1",
            "172.16.0.1",
            "100.64.1.1",
            "100.127.1.1",
            "127.0.0.1",
            "0.0.0.0",
            "169.254.1.1",
            "fe80::1",
            "fd00::1",
            "::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn picks_the_card_of_the_router_among_virtual_ones() {
        let mut eth = nic("Ethernet Intel", [192, 168, 1, 24], Some([192, 168, 1, 1]));
        eth.ipv6 = vec!["fe80::1".parse().unwrap(), "2804:14c::5".parse().unwrap()];
        let nics = [
            nic("vEthernet (WSL)", [172, 24, 192, 1], None),
            nic("vEthernet (Default Switch)", [172, 22, 192, 1], None),
            eth,
            nic("Wi-Fi", [192, 168, 0, 7], Some([192, 168, 0, 1])),
        ];
        let net = classify(&nics, Some([192, 168, 1, 24].into()), ANY);
        assert_eq!(net.lan, Some([192, 168, 1, 24].into()));
        assert_eq!(net.gateway, Some([192, 168, 1, 1].into()));
        assert_eq!(net.ipv6, Some("2804:14c::5".parse().unwrap()));
        assert!(!net.through_vpn && net.vpns.is_empty());

        // Servidor preso a uma placa específica.
        let bound = classify(
            &nics,
            Some([192, 168, 1, 24].into()),
            [192, 168, 0, 7].into(),
        );
        assert_eq!(bound.lan, Some([192, 168, 0, 7].into()));
        assert_eq!(bound.gateway, Some([192, 168, 0, 1].into()));
        assert_eq!(bound.ipv6, None);
    }

    #[test]
    fn friend_vpns_are_offered_and_never_taken_for_the_router() {
        let nics = [
            // O Radmin cria uma rota padrão própria.
            nic(
                "Radmin VPN Famatech Radmin VPN Ethernet Adapter",
                [26, 1, 2, 3],
                Some([26, 0, 0, 1]),
            ),
            nic("Tailscale", [100, 100, 1, 2], None),
            nic("Ethernet", [10, 0, 0, 5], Some([10, 0, 0, 1])),
        ];
        let net = classify(&nics, Some([10, 0, 0, 5].into()), ANY);
        assert_eq!(net.gateway, Some([10, 0, 0, 1].into()));
        let names: Vec<_> = net.vpns.iter().map(|v| (v.name, v.ip)).collect();
        assert_eq!(
            names,
            [
                ("Radmin VPN", [26, 1, 2, 3].into()),
                ("Tailscale", [100, 100, 1, 2].into())
            ]
        );
    }

    #[test]
    fn detects_internet_going_through_a_vpn() {
        let nics = [
            nic("NordLynx", [10, 5, 0, 2], None),
            nic("Ethernet", [192, 168, 0, 5], Some([192, 168, 0, 1])),
        ];
        let net = classify(&nics, Some([10, 5, 0, 2].into()), ANY);
        assert!(net.through_vpn);
        assert_eq!(net.lan, Some([192, 168, 0, 5].into()));
        // Sem conseguir listar as placas, ainda há a rota padrão.
        let blind = classify(&[], Some([192, 168, 0, 5].into()), ANY);
        assert_eq!(blind.lan, Some([192, 168, 0, 5].into()));
        assert_eq!(blind.gateway, None);
        assert_eq!(classify(&[], None, ANY), LocalNet::default());
    }
}
