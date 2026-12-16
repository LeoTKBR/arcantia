//! Serialização (postcard) e enquadramento das mensagens.
//!
//! - **Stream de controle:** cada mensagem é `u32 little-endian (tamanho) + payload`.
//! - **Datagramas:** o datagrama inteiro é o payload (sem prefixo).
//!
//! O IO assíncrono fica em `hlmp-net`; aqui só há funções puras.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Tamanho máximo de uma mensagem de controle (proteção contra alocação abusiva).
pub const MAX_FRAME_SIZE: usize = 256 * 1024;

/// Tamanho do prefixo de tamanho de um frame.
pub const FRAME_HEADER_SIZE: usize = 4;

#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("falha ao serializar/desserializar: {0}")]
    Postcard(#[from] postcard::Error),
    #[error("frame de {size} bytes excede o máximo de {max}")]
    FrameTooLarge { size: usize, max: usize },
}

/// Serializa `msg` sem prefixo (para datagramas).
pub fn encode<T: Serialize>(msg: &T) -> Result<Vec<u8>, CodecError> {
    Ok(postcard::to_stdvec(msg)?)
}

/// Desserializa um payload sem prefixo (para datagramas).
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, CodecError> {
    Ok(postcard::from_bytes(bytes)?)
}

/// Serializa `msg` como frame: `u32 LE` + payload.
pub fn encode_frame<T: Serialize>(msg: &T) -> Result<Vec<u8>, CodecError> {
    let payload = encode(msg)?;
    check_frame_size(payload.len())?;
    let mut out = Vec::with_capacity(FRAME_HEADER_SIZE + payload.len());
    // check_frame_size garante que cabe em u32.
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Lê o tamanho do payload a partir do cabeçalho do frame e o valida.
pub fn frame_len(header: [u8; FRAME_HEADER_SIZE]) -> Result<usize, CodecError> {
    let size = u32::from_le_bytes(header) as usize;
    check_frame_size(size)?;
    Ok(size)
}

fn check_frame_size(size: usize) -> Result<(), CodecError> {
    if size > MAX_FRAME_SIZE {
        return Err(CodecError::FrameTooLarge {
            size,
            max: MAX_FRAME_SIZE,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    fn sample_state() -> PlayerState {
        PlayerState {
            seq: 42,
            position: Vec3::new(1.0, 2.0, 3.0),
            rotation: Rot3::new(0.0, 90.0, 0.0),
            velocity: Vec3::new(0.0, 300.0, 0.0),
            movement: MovementMode::Jog,
            flags: state_flags::WAND_OUT,
        }
    }

    #[test]
    fn control_frame_roundtrip() {
        let msg = ClientMessage::Hello(Hello {
            protocol_version: PROTOCOL_VERSION,
            client_version: "0.1.0".into(),
            nickname: "Sebastian".into(),
            appearance: Appearance {
                house: House::Slytherin,
                gender: Gender::Male,
            },
            password: None,
        });
        let frame = encode_frame(&msg).unwrap();
        let header: [u8; 4] = frame[..4].try_into().unwrap();
        let len = frame_len(header).unwrap();
        assert_eq!(len, frame.len() - 4);
        let back: ClientMessage = decode(&frame[4..]).unwrap();
        assert_eq!(back, msg);
    }

    #[test]
    fn datagram_roundtrip_and_size() {
        let dg = ClientDatagram::State(sample_state());
        let bytes = encode(&dg).unwrap();
        // Datagramas precisam caber folgadamente no MTU (~1200 bytes úteis em QUIC).
        assert!(bytes.len() < 64, "estado ocupa {} bytes", bytes.len());
        assert_eq!(decode::<ClientDatagram>(&bytes).unwrap(), dg);
    }

    #[test]
    fn snapshot_with_many_players_fits_in_datagram() {
        let snap = ServerDatagram::Snapshot(Snapshot {
            tick: 1,
            players: (0..16)
                .map(|id| PlayerSnapshot {
                    player_id: id,
                    state: sample_state(),
                })
                .collect(),
        });
        let bytes = encode(&snap).unwrap();
        assert!(
            bytes.len() < 1200,
            "snapshot de 16 jogadores ocupa {} bytes",
            bytes.len()
        );
    }

    #[test]
    fn rejects_oversized_frame() {
        let header = ((MAX_FRAME_SIZE + 1) as u32).to_le_bytes();
        assert!(matches!(
            frame_len(header),
            Err(CodecError::FrameTooLarge { .. })
        ));
    }

    #[test]
    fn garbage_does_not_panic() {
        assert!(decode::<ServerMessage>(&[0xff, 0xff, 0xff]).is_err());
    }
}
