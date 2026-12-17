//! Funções puras de apresentação (fingerprints, horário, latência). Testadas.

use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Fingerprint abreviado para caber na tela (`abcd1234…9876fedc`).
pub(super) fn short_fp(fp: &str) -> String {
    if fp.len() > 16 && fp.is_ascii() {
        format!("{}…{}", &fp[..8], &fp[fp.len() - 8..])
    } else {
        fp.to_owned()
    }
}

/// Latência com uma qualificação para o jogador (`42 ms · ótimo`).
pub(super) fn ping_label(ms: u128) -> String {
    match ms {
        0..=79 => format!("{ms} ms · ótimo"),
        80..=159 => format!("{ms} ms · bom"),
        _ => format!("{ms} ms · alto"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_shortened() {
        let fp = "0123456789abcdef0123456789abcdef";
        assert_eq!(short_fp(fp), "01234567…89abcdef");
        assert_eq!(short_fp("curto"), "curto");
    }

    #[test]
    fn ping_quality() {
        assert!(ping_label(20).ends_with("ótimo"));
        assert!(ping_label(120).ends_with("bom"));
        assert!(ping_label(400).ends_with("alto"));
    }
}
