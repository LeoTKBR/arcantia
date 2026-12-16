//! Leitura do ticket de sessão gravado pelo launcher.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use hlmp_protocol::handoff::{LaunchTicket, TICKET_FILE_NAME};

/// Lê e **consome** (apaga) o ticket em `dir`. Recusa tickets expirados.
pub fn take(dir: &Path) -> Result<LaunchTicket> {
    let path = dir.join(TICKET_FILE_NAME);
    let text = std::fs::read_to_string(&path).with_context(|| {
        format!(
            "ticket não encontrado em {} — inicie o jogo pelo launcher",
            path.display()
        )
    })?;
    let _ = std::fs::remove_file(&path);
    let ticket: LaunchTicket = serde_json::from_str(&text).context("ticket inválido")?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if ticket.is_expired(now) {
        bail!("ticket expirado — clique em Jogar novamente no launcher");
    }
    Ok(ticket)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hlmp_protocol::Appearance;

    #[test]
    fn take_consumes_ticket() {
        let dir = std::env::temp_dir().join(format!("hlmp-ticket-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let ticket = LaunchTicket {
            server_address: "127.0.0.1:7777".into(),
            cert_fingerprint: None,
            nickname: "Alice".into(),
            appearance: Appearance::default(),
            password: None,
            created_at: now,
        };
        std::fs::write(
            dir.join(TICKET_FILE_NAME),
            serde_json::to_string(&ticket).unwrap(),
        )
        .unwrap();
        assert_eq!(take(&dir).unwrap(), ticket);
        assert!(take(&dir).is_err(), "o ticket deve ser apagado após o uso");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
