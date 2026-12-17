//! IP público e camadas de NAT, vistos de dentro da rede.
//!
//! O IP público vem de servidores STUN (RFC 8489): um pacote vazio vai, volta o endereço de onde
//! ele saiu. Nada sobre o servidor ou os jogadores é enviado. `discover_public_ip = false` desliga.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::net::UdpSocket;
use tracing::debug;

const STUN_SERVERS: [&str; 3] = [
    "stun.cloudflare.com:3478",
    "stun.l.google.com:19302",
    "stun1.l.google.com:19302",
];
/// Intervalo entre os envios (UDP pode se perder).
const RESEND: Duration = Duration::from_millis(700);
const ATTEMPTS: usize = 3;
const DNS_TIMEOUT: Duration = Duration::from_secs(2);

const MAGIC: u32 = 0x2112_A442;
type TransactionId = [u8; 12];

/// IP público de onde saem os pacotes de `lan`. `None` = sem internet, UDP bloqueado...
pub async fn public_ip(lan: Ipv4Addr) -> Option<Ipv4Addr> {
    let mut servers = Vec::new();
    for name in STUN_SERVERS {
        if let Ok(Ok(found)) =
            tokio::time::timeout(DNS_TIMEOUT, tokio::net::lookup_host(name)).await
        {
            servers.extend(found.filter(SocketAddr::is_ipv4).take(1));
        }
    }
    ask(lan, &servers).await
}

async fn ask(lan: Ipv4Addr, servers: &[SocketAddr]) -> Option<Ipv4Addr> {
    if servers.is_empty() {
        return None;
    }
    let socket = UdpSocket::bind((lan, 0)).await.ok()?;
    let mut id = TransactionId::default();
    getrandom::fill(&mut id).ok()?;
    let request = binding_request(id);
    let mut buf = [0u8; 1024];
    for _ in 0..ATTEMPTS {
        for server in servers {
            let _ = socket.send_to(&request, server).await;
        }
        let deadline = tokio::time::Instant::now() + RESEND;
        while let Ok(received) = tokio::time::timeout_at(deadline, socket.recv_from(&mut buf)).await
        {
            // No Windows, um servidor inalcançável vira erro aqui: espera os outros.
            let Ok((len, from)) = received else { continue };
            if servers.contains(&from)
                && let Some(ip) = mapped_address(&buf[..len], id)
            {
                return Some(ip);
            }
        }
    }
    debug!("nenhum servidor STUN respondeu");
    None
}

fn binding_request(id: TransactionId) -> [u8; 20] {
    let mut out = [0u8; 20];
    out[1] = 1; // Binding Request, sem atributos
    out[4..8].copy_from_slice(&MAGIC.to_be_bytes());
    out[8..].copy_from_slice(&id);
    out
}

/// Endereço IPv4 de uma resposta STUN à nossa requisição.
fn mapped_address(packet: &[u8], id: TransactionId) -> Option<Ipv4Addr> {
    let (header, mut body) = packet.split_at_checked(20)?;
    if header[..2] != [0x01, 0x01] || header[4..8] != MAGIC.to_be_bytes() || header[8..] != id {
        return None;
    }
    let mut plain = None;
    while let Some((head, rest)) = body.split_at_checked(4) {
        let kind = u16::from_be_bytes([head[0], head[1]]);
        let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
        let value = rest.get(..len)?;
        if let [_, 1, _, _, a, b, c, d] = *value {
            let ip = u32::from_be_bytes([a, b, c, d]);
            match kind {
                0x0020 => return Some(Ipv4Addr::from(ip ^ MAGIC)),
                // MAPPED-ADDRESS: servidores antigos.
                0x0001 => plain = Some(Ipv4Addr::from(ip)),
                _ => {}
            }
        }
        body = rest.get(len.next_multiple_of(4)..).unwrap_or_default();
    }
    plain
}

/// Há outro roteador entre o nosso e a internet (CGNAT ou dois roteadores)? `None` = não deu para
/// saber.
///
/// O IP público pertence ao nosso roteador se ele responder já no primeiro salto.
pub async fn behind_another_router(public: IpAddr) -> Option<bool> {
    for _ in 0..2 {
        if ping(public, 1).await {
            return Some(false);
        }
    }
    ping(public, 30).await.then_some(true)
}

/// `ping` do sistema: um ICMP com TTL limitado exigiria administrador ou FFI.
async fn ping(ip: IpAddr, hops: u8) -> bool {
    let mut cmd = tokio::process::Command::new("ping");
    if cfg!(windows) {
        cmd.args(["-n", "1", "-w", "1000", "-i"]);
    } else {
        cmd.args(["-c", "1", "-W", "1", "-t"]);
    }
    cmd.arg(hops.to_string())
        .arg(ip.to_string())
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(crate::db::managed::CREATE_NO_WINDOW);
    let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(4), cmd.output()).await else {
        return false;
    };
    if cfg!(windows) {
        // O código de saída é 0 mesmo quando quem respondeu foi um roteador do caminho; "TTL=" só
        // aparece na resposta do próprio destino, em qualquer idioma.
        out.stdout.windows(4).any(|w| w == b"TTL=")
    } else {
        out.status.success()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(id: TransactionId, attributes: &[u8]) -> Vec<u8> {
        let mut p = vec![1, 1, 0, attributes.len() as u8];
        p.extend(MAGIC.to_be_bytes());
        p.extend(id);
        p.extend(attributes);
        p
    }

    fn xor(ip: [u8; 4]) -> Vec<u8> {
        let mut v = vec![0, 0x20, 0, 8, 0, 1, 0xAB, 0xCD];
        v.extend((u32::from_be_bytes(ip) ^ MAGIC).to_be_bytes());
        v
    }

    #[test]
    fn parses_stun_answers() {
        let id = [7; 12];
        // Atributo desconhecido de tamanho ímpar (com preenchimento) antes do que interessa.
        let mut attributes = vec![0x80, 0x22, 0, 5, b'a', b'b', b'c', b'd', b'e', 0, 0, 0];
        attributes.extend(xor([179, 104, 1, 2]));
        let ok = response(id, &attributes);
        assert_eq!(mapped_address(&ok, id), Some([179, 104, 1, 2].into()));
        assert_eq!(mapped_address(&ok, [8; 12]), None, "resposta de outro");
        let old = response(id, &[0, 1, 0, 8, 0, 1, 0, 80, 9, 8, 7, 6]);
        assert_eq!(mapped_address(&old, id), Some([9, 8, 7, 6].into()));
        // Cortado em qualquer ponto: sem pânico.
        for n in 0..ok.len() {
            assert_eq!(mapped_address(&ok[..n], id), None);
        }
    }

    #[tokio::test]
    async fn asks_until_someone_answers() {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = server.local_addr().unwrap();
        let dead: SocketAddr = ([127, 0, 0, 1], 1).into();
        tokio::spawn(async move {
            let mut buf = [0u8; 64];
            // Perde o primeiro pedido.
            let _ = server.recv_from(&mut buf).await;
            let (n, from) = server.recv_from(&mut buf).await.unwrap();
            assert_eq!(n, 20);
            let id = buf[8..20].try_into().unwrap();
            let reply = response(id, &xor([200, 1, 2, 3]));
            server.send_to(&reply, from).await.unwrap();
        });
        let ip = ask(Ipv4Addr::LOCALHOST, &[dead, addr]).await;
        assert_eq!(ip, Some([200, 1, 2, 3].into()));
        assert_eq!(ask(Ipv4Addr::LOCALHOST, &[]).await, None);
    }
}
