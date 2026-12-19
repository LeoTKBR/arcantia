//! API de cliente de alto nível (usada pelo mod e pelo launcher).

use std::time::{Duration, Instant};

use arcantia_protocol::{
    ClientDatagram, ClientMessage, Hello, PlayerState, ServerDatagram, ServerMessage, ServerStatus,
    TLS_SERVER_NAME, Welcome, codec,
};
use quinn::{Connection, Endpoint};

use crate::control::ControlStream;
use crate::endpoint;
use crate::tls::CertVerification;
use crate::{NetError, Result};

/// Tempo máximo para conectar e concluir o handshake da aplicação.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// Sessão de jogo estabelecida (após `Hello` → `Welcome`).
#[derive(Debug)]
pub struct ClientSession {
    pub connection: Connection,
    pub control: ControlStream,
    pub welcome: Welcome,
    // Mantido vivo enquanto a sessão existir: derrubar o endpoint fecha a conexão.
    endpoint: Endpoint,
}

impl ClientSession {
    /// Conecta em `address` (ver [`arcantia_protocol::address`]) e executa o handshake.
    pub async fn connect(
        address: &str,
        verification: CertVerification,
        hello: Hello,
    ) -> Result<Self> {
        tokio::time::timeout(
            HANDSHAKE_TIMEOUT,
            Self::connect_inner(address, verification, hello),
        )
        .await
        .map_err(|_| NetError::Timeout)?
    }

    async fn connect_inner(
        address: &str,
        verification: CertVerification,
        hello: Hello,
    ) -> Result<Self> {
        let (endpoint, connection) = open(address, verification).await?;
        let (send, recv) = connection.open_bi().await?;
        let mut control = ControlStream::new(send, recv);
        control.send(&ClientMessage::Hello(hello)).await?;
        match control.recv::<ServerMessage>().await? {
            ServerMessage::Welcome(welcome) => Ok(Self {
                connection,
                control,
                welcome: *welcome,
                endpoint,
            }),
            ServerMessage::Rejected(reason) => Err(NetError::Rejected(reason)),
            other => Err(NetError::UnexpectedMessage(format!("{other:?}"))),
        }
    }

    /// Envia o estado local por datagrama (não confiável; perdas são esperadas).
    pub fn send_state(&self, state: PlayerState) -> Result<()> {
        send_datagram(&self.connection, &ClientDatagram::State(state))
    }

    /// Aguarda o próximo datagrama do servidor.
    pub async fn recv_datagram(&self) -> Result<ServerDatagram> {
        recv_datagram(&self.connection).await
    }

    /// Encerra a sessão educadamente.
    pub async fn leave(mut self) {
        let _ = self.control.send(&ClientMessage::Leave).await;
        self.control.send.finish();
        self.connection.close(0u32.into(), b"leave");
        self.endpoint.wait_idle().await;
    }
}

/// Envia um datagrama serializado.
pub fn send_datagram<T: serde::Serialize>(connection: &Connection, msg: &T) -> Result<()> {
    let bytes = codec::encode(msg)?;
    connection.send_datagram(bytes.into())?;
    Ok(())
}

/// Recebe e decodifica um datagrama.
pub async fn recv_datagram<T: serde::de::DeserializeOwned>(connection: &Connection) -> Result<T> {
    let bytes = connection.read_datagram().await?;
    Ok(codec::decode(&bytes)?)
}

/// Consulta o status público de um servidor e mede a latência (RTT do QUIC).
pub async fn query_status(
    address: &str,
    verification: CertVerification,
) -> Result<(ServerStatus, Duration)> {
    tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
        let started = Instant::now();
        let (endpoint, connection) = open(address, verification).await?;
        let (send, recv) = connection.open_bi().await?;
        let mut control = ControlStream::new(send, recv);
        control.send(&ClientMessage::StatusRequest).await?;
        let reply = control.recv::<ServerMessage>().await?;
        let rtt = connection.rtt().min(started.elapsed());
        connection.close(0u32.into(), b"status");
        endpoint.wait_idle().await;
        match reply {
            ServerMessage::Status(status) => Ok((status, rtt)),
            other => Err(NetError::UnexpectedMessage(format!("{other:?}"))),
        }
    })
    .await
    .map_err(|_| NetError::Timeout)?
}

async fn open(address: &str, verification: CertVerification) -> Result<(Endpoint, Connection)> {
    let targets = endpoint::resolve(&endpoint::parse(address)?.game).await?;
    crate::race::first(targets, move |addr| {
        let verification = verification.clone();
        async move {
            let endpoint = endpoint::client(verification, addr)?;
            let connection = endpoint.connect(addr, TLS_SERVER_NAME)?.await?;
            Ok((endpoint, connection))
        }
    })
    .await
}
