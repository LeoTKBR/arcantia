//! Criação de endpoints QUIC (servidor e cliente) com os parâmetros do ARCANTIA.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use arcantia_protocol::{HostPort, ServerAddress};
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{ClientConfig, Endpoint, EndpointConfig, ServerConfig, TransportConfig, VarInt};
use socket2::{Domain, Protocol, Socket, Type};

use crate::tls::{CertVerification, ServerIdentity, client_tls_config, server_tls_config};
use crate::{NetError, Result};

/// Intervalo de keep-alive (mantém NAT aberto e detecta quedas).
pub const KEEP_ALIVE: Duration = Duration::from_secs(4);
/// Sem tráfego por este tempo, a conexão é considerada perdida.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(15);

fn transport_config() -> Arc<TransportConfig> {
    let mut transport = TransportConfig::default();
    transport.keep_alive_interval(Some(KEEP_ALIVE));
    transport.max_idle_timeout(Some(
        IDLE_TIMEOUT
            .try_into()
            .expect("IDLE_TIMEOUT cabe em VarInt"),
    ));
    // Só usamos um stream bidirecional de controle por conexão.
    transport.max_concurrent_bidi_streams(VarInt::from_u32(2));
    transport.max_concurrent_uni_streams(VarInt::from_u32(0));
    transport.datagram_receive_buffer_size(Some(256 * 1024));
    Arc::new(transport)
}

fn server_config(identity: &ServerIdentity) -> Result<ServerConfig> {
    let tls = server_tls_config(identity, arcantia_protocol::ALPN)?;
    let quic = QuicServerConfig::try_from(tls).map_err(|e| NetError::Certificate(e.to_string()))?;
    let mut config = ServerConfig::with_crypto(Arc::new(quic));
    config.transport_config(transport_config());
    Ok(config)
}

/// Cria o endpoint do servidor escutando em `bind`.
pub fn server(bind: SocketAddr, identity: &ServerIdentity) -> Result<Endpoint> {
    Ok(Endpoint::server(server_config(identity)?, bind)?)
}

/// Como [`server`], em todos os endereços IPv6 (e só neles: o IPv4 tem o próprio endpoint).
pub fn server_v6(port: u16, identity: &ServerIdentity) -> Result<Endpoint> {
    let socket = v6_only(port, Type::DGRAM, Protocol::UDP)?;
    let runtime =
        quinn::default_runtime().ok_or_else(|| std::io::Error::other("sem runtime assíncrono"))?;
    Ok(Endpoint::new(
        EndpointConfig::default(),
        Some(server_config(identity)?),
        socket.into(),
        runtime,
    )?)
}

/// Porta TCP em todos os endereços IPv6, e só neles.
pub fn listen_tcp_v6(port: u16) -> Result<tokio::net::TcpListener> {
    let socket = v6_only(port, Type::STREAM, Protocol::TCP)?;
    socket.listen(256)?;
    Ok(tokio::net::TcpListener::from_std(socket.into())?)
}

/// Sem `IPV6_V6ONLY`, o Linux recusaria a porta que o IPv4 já usa.
fn v6_only(port: u16, kind: Type, protocol: Protocol) -> std::io::Result<Socket> {
    let socket = Socket::new(Domain::IPV6, kind, Some(protocol))?;
    socket.set_only_v6(true)?;
    // Como a tokio faz: no Linux, permite reiniciar o servidor logo após parar.
    #[cfg(unix)]
    if kind == Type::STREAM {
        socket.set_reuse_address(true)?;
    }
    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
    Ok(socket)
}

/// Configuração de cliente com a política de verificação de certificado indicada.
pub fn client_config(verification: CertVerification) -> Result<ClientConfig> {
    let tls = client_tls_config(verification, arcantia_protocol::ALPN)?;
    let quic = QuicClientConfig::try_from(tls).map_err(|e| NetError::Certificate(e.to_string()))?;
    let mut config = ClientConfig::new(Arc::new(quic));
    config.transport_config(transport_config());
    Ok(config)
}

/// Cria um endpoint cliente (porta efêmera) já configurado, na família de endereços de `server`.
pub fn client(verification: CertVerification, server: SocketAddr) -> Result<Endpoint> {
    let local: IpAddr = match server {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let mut endpoint = Endpoint::client(SocketAddr::new(local, 0))?;
    endpoint.set_default_client_config(client_config(verification)?);
    Ok(endpoint)
}

/// Interpreta o endereço digitado pelo jogador.
pub fn parse(address: &str) -> Result<ServerAddress> {
    ServerAddress::parse(address).map_err(NetError::Address)
}

/// Endereços IP de `target`, com os IPv4 primeiro (é o que quase todo servidor tem aberto).
pub async fn resolve(target: &HostPort) -> Result<Vec<SocketAddr>> {
    let mut found: Vec<SocketAddr> = tokio::net::lookup_host((target.host.as_str(), target.port))
        .await
        .map_err(|e| NetError::Address(format!("{target}: {e}")))?
        .collect();
    if found.is_empty() {
        return Err(NetError::Address(target.to_string()));
    }
    found.sort_by_key(SocketAddr::is_ipv6);
    found.dedup();
    Ok(found)
}
