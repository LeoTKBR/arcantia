//! Funções puras de apresentação (endereços, fingerprints, horário). Testadas.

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

/// Troca (ou acrescenta) a porta de `address` (`host`, `host:porta`, `[ipv6]:porta`).
pub fn with_port(address: &str, port: u16) -> String {
    let address = address.trim();
    let host = if let Some(rest) = address.strip_prefix('[') {
        // [ipv6] ou [ipv6]:porta
        return match rest.split_once(']') {
            Some((ip, _)) => format!("[{ip}]:{port}"),
            None => format!("{address}:{port}"),
        };
    } else if address.matches(':').count() > 1 {
        // IPv6 sem colchetes: não há porta.
        return format!("[{address}]:{port}");
    } else {
        address.split(':').next().unwrap_or(address)
    };
    format!("{host}:{port}")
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
    fn port_replacement() {
        assert_eq!(with_port("meuservidor.com", 7777), "meuservidor.com:7777");
        assert_eq!(with_port(" 1.2.3.4:9000 ", 7777), "1.2.3.4:7777");
        assert_eq!(with_port("[::1]:9000", 7777), "[::1]:7777");
        assert_eq!(with_port("::1", 7777), "[::1]:7777");
    }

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
