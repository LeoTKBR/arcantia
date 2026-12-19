//! Stream de controle: mensagens confiáveis e ordenadas, enquadradas por tamanho.

use arcantia_protocol::codec::{self, FRAME_HEADER_SIZE};
use quinn::{RecvStream, SendStream};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{NetError, Result};

/// Metade de escrita do stream de controle.
#[derive(Debug)]
pub struct ControlSend(pub SendStream);

/// Metade de leitura do stream de controle.
#[derive(Debug)]
pub struct ControlRecv(pub RecvStream);

/// Stream de controle completo (escrita + leitura).
#[derive(Debug)]
pub struct ControlStream {
    pub send: ControlSend,
    pub recv: ControlRecv,
}

impl ControlStream {
    pub fn new(send: SendStream, recv: RecvStream) -> Self {
        Self {
            send: ControlSend(send),
            recv: ControlRecv(recv),
        }
    }

    pub async fn send<T: Serialize>(&mut self, msg: &T) -> Result<()> {
        self.send.send(msg).await
    }

    pub async fn recv<T: DeserializeOwned>(&mut self) -> Result<T> {
        self.recv.recv().await
    }

    pub fn split(self) -> (ControlSend, ControlRecv) {
        (self.send, self.recv)
    }
}

impl ControlSend {
    pub async fn send<T: Serialize>(&mut self, msg: &T) -> Result<()> {
        let frame = codec::encode_frame(msg)?;
        self.0.write_all(&frame).await?;
        Ok(())
    }

    /// Sinaliza fim do stream (o par recebe [`NetError::StreamClosed`] na próxima leitura).
    pub fn finish(&mut self) {
        let _ = self.0.finish();
    }
}

impl ControlRecv {
    /// Move a leitura para uma task dedicada e entrega as mensagens por canal.
    ///
    /// **Use isto sempre que for ler dentro de `tokio::select!`**: [`ControlRecv::recv`]
    /// faz duas leituras (cabeçalho + payload) e **não é cancel-safe** — se outro ramo do
    /// `select!` vencer no meio de um frame, o stream fica dessincronizado. O receptor do
    /// canal é cancel-safe. O canal entrega o erro final (ex.: `StreamClosed`) e fecha.
    pub fn spawn_reader<T>(mut self) -> tokio::sync::mpsc::Receiver<Result<T>>
    where
        T: DeserializeOwned + Send + 'static,
    {
        let (tx, rx) = tokio::sync::mpsc::channel(64);
        tokio::spawn(async move {
            loop {
                let msg = self.recv::<T>().await;
                let stop = msg.is_err();
                if tx.send(msg).await.is_err() || stop {
                    break;
                }
            }
        });
        rx
    }

    /// Lê uma mensagem. **Não é cancel-safe** (ver [`ControlRecv::spawn_reader`]).
    pub async fn recv<T: DeserializeOwned>(&mut self) -> Result<T> {
        let payload = self.recv_raw().await?;
        Ok(codec::decode(&payload)?)
    }

    /// Lê o payload de um frame sem decodificar. **Não é cancel-safe.**
    pub async fn recv_raw(&mut self) -> Result<Vec<u8>> {
        let mut header = [0u8; FRAME_HEADER_SIZE];
        match self.0.read_exact(&mut header).await {
            Ok(()) => {}
            Err(quinn::ReadExactError::FinishedEarly(_)) => return Err(NetError::StreamClosed),
            Err(e) => return Err(e.into()),
        }
        let len = codec::frame_len(header)?;
        let mut payload = vec![0u8; len];
        self.0.read_exact(&mut payload).await?;
        Ok(payload)
    }
}
