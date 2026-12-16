//! Criação de endpoints QUIC (servidor e cliente) com os parâmetros do HLMP.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{ClientConfig, Endpoint, ServerConfig, TransportConfig, VarInt};

use crate::tls::{CertVerification, FingerprintVerifier, ServerIdentity, crypto_provider};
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

/// Cria o endpoint do servidor escutando em `bind`.
pub fn server(bind: SocketAddr, identity: &ServerIdentity) -> Result<Endpoint> {
    let mut tls = rustls::ServerConfig::builder_with_provider(crypto_provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(vec![identity.cert.clone()], identity.key_der())?;
    tls.alpn_protocols = vec![hlmp_protocol::ALPN.to_vec()];

    let quic = QuicServerConfig::try_from(tls).map_err(|e| NetError::Certificate(e.to_string()))?;
    let mut config = ServerConfig::with_crypto(Arc::new(quic));
    config.transport_config(transport_config());
    Ok(Endpoint::server(config, bind)?)
}

/// Configuração de cliente com a política de verificação de certificado indicada.
pub fn client_config(verification: CertVerification) -> Result<ClientConfig> {
    let mut tls = rustls::ClientConfig::builder_with_provider(crypto_provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(FingerprintVerifier::new(verification)))
        .with_no_client_auth();
    tls.alpn_protocols = vec![hlmp_protocol::ALPN.to_vec()];

    let quic = QuicClientConfig::try_from(tls).map_err(|e| NetError::Certificate(e.to_string()))?;
    let mut config = ClientConfig::new(Arc::new(quic));
    config.transport_config(transport_config());
    Ok(config)
}

/// Cria um endpoint cliente (porta efêmera) já configurado.
pub fn client(verification: CertVerification) -> Result<Endpoint> {
    let bind: SocketAddr = ([0, 0, 0, 0], 0).into();
    let mut endpoint = Endpoint::client(bind)?;
    endpoint.set_default_client_config(client_config(verification)?);
    Ok(endpoint)
}

/// Resolve `host:porta` (aceita nomes DNS). Se a porta for omitida, usa a padrão.
pub async fn resolve(address: &str) -> Result<SocketAddr> {
    let with_port = if address
        .rsplit_once(':')
        .is_some_and(|(_, p)| p.parse::<u16>().is_ok())
    {
        address.to_owned()
    } else {
        format!("{address}:{}", hlmp_protocol::DEFAULT_PORT)
    };
    tokio::net::lookup_host(&with_port)
        .await
        .map_err(|e| NetError::Address(format!("{address}: {e}")))?
        .find(SocketAddr::is_ipv4)
        .ok_or_else(|| NetError::Address(address.to_owned()))
}
