//! Transporte do portal de contas: TCP + TLS 1.3 (tokio-rustls), uma requisição por conexão.
//!
//! As mensagens estão em [`arcantia_protocol::accounts`]. O enquadramento é o mesmo do stream de
//! controle do jogo (`u32 LE` + payload postcard).

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use arcantia_protocol::accounts::{AccountAction, AccountRequest, AccountResponse};
use arcantia_protocol::codec::{self, FRAME_HEADER_SIZE};
use rustls::pki_types::ServerName;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;

use crate::tls::{
    CertVerification, FingerprintMismatch, ServerIdentity, client_tls_config, fingerprint,
    server_tls_config,
};
use crate::{NetError, Result, endpoint};

/// Tempo máximo para conectar, fazer o handshake TLS e receber a resposta.
pub const ACCOUNTS_TIMEOUT: Duration = Duration::from_secs(10);

/// Resposta do portal de contas com metadados da conexão.
#[derive(Debug, Clone)]
pub struct AccountReply {
    pub response: AccountResponse,
    /// Fingerprint do certificado apresentado (para o launcher gravar no primeiro uso).
    pub fingerprint: String,
    /// Tempo total da requisição (conexão + TLS + resposta).
    pub elapsed: Duration,
}

/// Envia `action` ao portal de contas do servidor em `address` e aguarda a resposta.
///
/// O portal é procurado em todos os lugares possíveis
/// ([`ServerAddress::accounts_candidates`](arcantia_protocol::ServerAddress::accounts_candidates)),
/// mas a requisição só é enviada uma vez, pela primeira conexão cujo certificado foi aceito.
pub async fn request(
    address: &str,
    verification: CertVerification,
    action: AccountAction,
) -> Result<AccountReply> {
    let run = async {
        let started = Instant::now();
        let mut targets = Vec::new();
        for candidate in endpoint::parse(address)?.accounts_candidates() {
            targets.extend(endpoint::resolve(&candidate).await?);
        }
        let connected =
            crate::race::first(targets, move |addr| connect(addr, verification.clone())).await?;
        exchange(connected, action, started).await
    };
    tokio::time::timeout(ACCOUNTS_TIMEOUT, run)
        .await
        .map_err(|_| NetError::Timeout)?
}

/// Como [`request`], mas com o endereço TCP do portal de contas já resolvido.
pub async fn request_addr(
    accounts: SocketAddr,
    verification: CertVerification,
    action: AccountAction,
) -> Result<AccountReply> {
    let run = async {
        let started = Instant::now();
        exchange(connect(accounts, verification).await?, action, started).await
    };
    tokio::time::timeout(ACCOUNTS_TIMEOUT, run)
        .await
        .map_err(|_| NetError::Timeout)?
}

/// Conexão com certificado conferido e o fingerprint apresentado.
type Connected = (TlsStream<TcpStream>, String);

async fn connect(addr: SocketAddr, verification: CertVerification) -> Result<Connected> {
    let tcp = TcpStream::connect(addr)
        .await
        .map_err(|e| NetError::Address(format!("portal de contas {addr}: {e}")))?;
    tcp.set_nodelay(true)?;
    let config = client_tls_config(verification, arcantia_protocol::ACCOUNTS_ALPN)?;
    let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
    let name = ServerName::try_from(arcantia_protocol::TLS_SERVER_NAME)
        .map_err(|e| NetError::Certificate(e.to_string()))?;
    let tls =
        connector
            .connect(name, tcp)
            .await
            .map_err(|e| match FingerprintMismatch::from_io(&e) {
                Some(m) => NetError::FingerprintMismatch(m),
                None => NetError::Io(e),
            })?;
    let fingerprint = tls
        .get_ref()
        .1
        .peer_certificates()
        .and_then(|c| c.first())
        .map(fingerprint)
        .ok_or_else(|| NetError::Certificate("servidor não apresentou certificado".into()))?;
    // Outro serviço TLS qualquer nesta porta não negocia o nosso protocolo.
    if tls.get_ref().1.alpn_protocol() != Some(arcantia_protocol::ACCOUNTS_ALPN) {
        return Err(NetError::Address(format!(
            "{addr} não é um portal de contas do ARCANTIA"
        )));
    }
    Ok((tls, fingerprint))
}

async fn exchange(
    (mut tls, fingerprint): Connected,
    action: AccountAction,
    started: Instant,
) -> Result<AccountReply> {
    let req = AccountRequest {
        protocol_version: arcantia_protocol::PROTOCOL_VERSION,
        action,
    };
    write_frame(&mut tls, &req).await?;
    let response: AccountResponse = read_frame(&mut tls).await?;
    let _ = tls.shutdown().await;
    Ok(AccountReply {
        response,
        fingerprint,
        elapsed: started.elapsed(),
    })
}

/// Aceitador TLS do lado do servidor (mesmo certificado do jogo, ALPN do portal de contas).
pub fn acceptor(identity: &ServerIdentity) -> Result<tokio_rustls::TlsAcceptor> {
    let config = server_tls_config(identity, arcantia_protocol::ACCOUNTS_ALPN)?;
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(config)))
}

/// Escreve um frame (`u32 LE` + postcard) e dá flush.
pub async fn write_frame<W, T>(writer: &mut W, msg: &T) -> Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let frame = codec::encode_frame(msg)?;
    writer.write_all(&frame).await?;
    writer.flush().await?;
    Ok(())
}

/// Lê e decodifica um frame. Fim de stream antes do cabeçalho vira [`NetError::StreamClosed`].
pub async fn read_frame<R, T>(reader: &mut R) -> Result<T>
where
    R: AsyncRead + Unpin,
    T: DeserializeOwned,
{
    let mut header = [0u8; FRAME_HEADER_SIZE];
    match reader.read_exact(&mut header).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
            return Err(NetError::StreamClosed);
        }
        Err(e) => return Err(e.into()),
    }
    let len = codec::frame_len(header)?;
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;
    Ok(codec::decode(&payload)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcantia_protocol::accounts::AccountError;

    /// Portal de contas mínimo: responde `Unavailable` a qualquer requisição.
    async fn tiny_accounts(identity: &ServerIdentity) -> SocketAddr {
        let acceptor = acceptor(identity).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let Ok(mut tls) = acceptor.accept(tcp).await else {
                        return;
                    };
                    let _req: AccountRequest = read_frame(&mut tls).await.unwrap();
                    write_frame(&mut tls, &AccountResponse::Error(AccountError::Unavailable))
                        .await
                        .unwrap();
                    let _ = tls.shutdown().await;
                });
            }
        });
        addr
    }

    /// O portal na própria porta do jogo, numa porta explícita, e um serviço estranho na porta
    /// do jogo sem atrapalhar o portal na porta seguinte.
    #[tokio::test]
    async fn finds_the_portal_wherever_it_is() {
        let identity = ServerIdentity::generate().unwrap();
        let pinned = || CertVerification::Pinned(identity.fingerprint());
        let portal = tiny_accounts(&identity).await;
        for address in [
            portal.to_string(),
            format!("127.0.0.1:1/{}", portal.port()),
            format!("localhost:1/127.0.0.1:{}", portal.port()),
        ] {
            let reply = request(&address, pinned(), AccountAction::Status).await;
            assert!(reply.is_ok(), "{address}: {reply:?}");
        }

        // Aceita a conexão e não responde: o portal na porta seguinte assume.
        if let Ok(_mute) = tokio::net::TcpListener::bind(game_address(portal)).await {
            let reply = request(&game_address(portal), pinned(), AccountAction::Status).await;
            assert!(reply.is_ok(), "{reply:?}");
        }
    }

    /// Endereço "de jogo" cujo portal de contas (porta + 1) é `portal de contas`.
    fn game_address(accounts: SocketAddr) -> String {
        format!("{}:{}", accounts.ip(), accounts.port() - 1)
    }

    #[tokio::test]
    async fn tofu_then_pinned_then_mismatch() {
        let identity = ServerIdentity::generate().unwrap();
        // Porta explícita: a vizinha pode ser o portal de outro teste.
        let portal = tiny_accounts(&identity).await;
        let addr = format!("127.0.0.1:1/{}", portal.port());

        let first = request(
            &addr,
            CertVerification::TrustOnFirstUse,
            AccountAction::Status,
        )
        .await
        .unwrap();
        assert_eq!(first.fingerprint, identity.fingerprint());
        assert_eq!(
            first.response,
            AccountResponse::Error(AccountError::Unavailable)
        );

        let pinned = CertVerification::Pinned(first.fingerprint.clone());
        assert!(request(&addr, pinned, AccountAction::Status).await.is_ok());

        let wrong = CertVerification::Pinned("00".repeat(32));
        match request(&addr, wrong, AccountAction::Status).await {
            Err(NetError::FingerprintMismatch(m)) => {
                assert_eq!(m.actual, identity.fingerprint());
            }
            other => panic!("esperado FingerprintMismatch, veio {other:?}"),
        }
    }
}
