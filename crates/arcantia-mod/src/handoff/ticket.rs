//! Ticket de sessão gravado pelo launcher (`%LOCALAPPDATA%\arcantia\data\session.json`).
//!
//! O ticket só é **apagado depois que o servidor aceita a entrada** ([`consume`]): se a
//! conexão falhar, o jogador pode tentar de novo sem voltar ao launcher (dentro da validade).

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use arcantia_protocol::handoff::{LaunchTicket, TICKET_FILE_NAME};

/// Lê o ticket em `dir`. Recusa tickets expirados (e os apaga).
pub fn read(dir: &Path) -> Result<LaunchTicket> {
    let path = dir.join(TICKET_FILE_NAME);
    let text = std::fs::read_to_string(&path).with_context(|| {
        format!(
            "ticket não encontrado em {} — inicie o jogo pelo launcher",
            path.display()
        )
    })?;
    let ticket: LaunchTicket = serde_json::from_str(&text).context("ticket inválido")?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if ticket.is_expired(now) {
        let _ = std::fs::remove_file(&path);
        bail!("ticket expirado — clique em Jogar novamente no launcher");
    }
    Ok(ticket)
}

/// Apaga o ticket (o token não fica em disco além do necessário).
pub fn consume(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(TICKET_FILE_NAME));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, created_at: u64) -> LaunchTicket {
        let ticket = LaunchTicket {
            server_address: "127.0.0.1:7777".into(),
            cert_fingerprint: None,
            username: "Alice".into(),
            session_token: "ab".repeat(32),
            created_at,
        };
        std::fs::write(
            dir.join(TICKET_FILE_NAME),
            serde_json::to_string(&ticket).unwrap(),
        )
        .unwrap();
        ticket
    }

    #[test]
    fn read_keeps_ticket_until_consumed() {
        let dir = std::env::temp_dir().join(format!("arcantia-ticket-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let ticket = write(&dir, now);
        assert_eq!(read(&dir).unwrap(), ticket);
        assert_eq!(read(&dir).unwrap(), ticket, "ler não apaga");
        consume(&dir);
        assert!(read(&dir).is_err());

        write(&dir, 0);
        assert!(read(&dir).is_err(), "expirado");
        assert!(!dir.join(TICKET_FILE_NAME).exists(), "expirado é apagado");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
