//! Endereço de um servidor, como o dono divulga e o jogador digita.
//!
//! ```text
//! host[:porta]                      jogo e contas no mesmo host (o caso normal)
//! host[:porta]/porta_de_contas      contas em outra porta
//! host[:porta]/host:porta           contas em outro host (túneis que dão um endereço por protocolo)
//! ```
//!
//! `host` é um nome DNS, IPv4 ou IPv6 (com colchetes se tiver porta: `[2001:db8::1]:7777`).

use std::fmt;
use std::net::Ipv6Addr;

use crate::DEFAULT_PORT;
use crate::accounts::accounts_port;

/// Host e porta. A exibição põe colchetes em IPv6.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPort {
    /// Sem colchetes.
    pub host: String,
    pub port: u16,
}

impl fmt::Display for HostPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}

/// Onde encontrar um servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddress {
    /// Jogo (QUIC/UDP).
    pub game: HostPort,
    /// Portal de contas (TCP), se foi informado. Ver [`ServerAddress::accounts_candidates`].
    pub accounts: Option<HostPort>,
}

impl ServerAddress {
    /// Interpreta o endereço. O erro é uma mensagem para o usuário.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (game, accounts) = match text.trim().split_once('/') {
            Some((game, accounts)) => (game, Some(accounts.trim())),
            None => (text.trim(), None),
        };
        let game = host_port(game, Some(DEFAULT_PORT))?;
        let accounts = match accounts {
            None => None,
            Some(a) if !a.is_empty() && a.bytes().all(|b| b.is_ascii_digit()) => Some(HostPort {
                host: game.host.clone(),
                port: port(a)?,
            }),
            Some(a) => Some(host_port(a, None)?),
        };
        Ok(Self { game, accounts })
    }

    /// Onde procurar o portal de contas, em ordem. Sem endereço explícito: a própria porta do jogo
    /// (o servidor atende TCP nela, então basta divulgar uma porta) e depois a porta seguinte.
    pub fn accounts_candidates(&self) -> Vec<HostPort> {
        if let Some(a) = &self.accounts {
            return vec![a.clone()];
        }
        let same = self.game.clone();
        let next = HostPort {
            host: same.host.clone(),
            port: accounts_port(same.port),
        };
        if next == same {
            vec![same]
        } else {
            vec![same, next]
        }
    }
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.game)?;
        match &self.accounts {
            None => Ok(()),
            Some(a) if a.host == self.game.host => write!(f, "/{}", a.port),
            Some(a) => write!(f, "/{a}"),
        }
    }
}

fn port(text: &str) -> Result<u16, String> {
    match text.parse::<u16>() {
        Ok(p) if p > 0 => Ok(p),
        _ => Err(format!("porta inválida: \"{text}\" (use 1 a 65535)")),
    }
}

/// `default` ausente = a porta é obrigatória.
fn host_port(text: &str, default: Option<u16>) -> Result<HostPort, String> {
    let text = text.trim();
    let (host, explicit) = if let Some(rest) = text.strip_prefix('[') {
        let (host, after) = rest
            .split_once(']')
            .ok_or_else(|| format!("falta fechar o colchete: \"{text}\""))?;
        match after.strip_prefix(':') {
            Some(p) => (host, Some(port(p)?)),
            None if after.is_empty() => (host, None),
            None => return Err(format!("endereço inválido: \"{text}\"")),
        }
    } else if text.matches(':').count() > 1 {
        // IPv6 sem colchetes: não há como ter porta.
        (text, None)
    } else if let Some((host, p)) = text.split_once(':') {
        (host, Some(port(p)?))
    } else {
        (text, None)
    };
    let valid = if host.contains(':') {
        host.parse::<Ipv6Addr>().is_ok()
    } else {
        !host.is_empty()
            && host.len() <= 253
            && host
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '.' | '_'))
    };
    if !valid {
        return Err(format!("endereço inválido: \"{text}\""));
    }
    let port = explicit
        .or(default)
        .ok_or_else(|| format!("falta a porta em \"{text}\""))?;
    Ok(HostPort {
        host: host.to_owned(),
        port,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> String {
        ServerAddress::parse(text).unwrap().to_string()
    }

    fn candidates(text: &str) -> Vec<String> {
        ServerAddress::parse(text)
            .unwrap()
            .accounts_candidates()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn parses_hosts_and_ports() {
        assert_eq!(shown("meuservidor.com"), "meuservidor.com:7777");
        assert_eq!(shown(" 1.2.3.4:9000 "), "1.2.3.4:9000");
        assert_eq!(shown("::1"), "[::1]:7777");
        assert_eq!(shown("[::1]:9000"), "[::1]:9000");
        assert_eq!(shown("[2001:db8::1]"), "[2001:db8::1]:7777");
        assert_eq!(shown("1.2.3.4:9000/9100"), "1.2.3.4:9000/9100");
        assert_eq!(
            shown("a.tunel.gg:1200 / b.tunel.gg:900"),
            "a.tunel.gg:1200/b.tunel.gg:900"
        );
        // Ida e volta: o que é exibido é aceito de novo.
        for t in ["h:1/2", "[::1]:5/[::2]:6", "h:1/x:2"] {
            assert_eq!(shown(t), t);
        }
    }

    #[test]
    fn accounts_are_looked_up_on_the_game_port_first() {
        assert_eq!(candidates("h"), ["h:7777", "h:7778"]);
        assert_eq!(candidates("h:65535"), ["h:65535"]);
        assert_eq!(candidates("h:1200/900"), ["h:900"]);
        assert_eq!(candidates("h:1200/x:900"), ["x:900"]);
    }

    #[test]
    fn rejects_nonsense() {
        for bad in [
            "",
            "  ",
            ":7777",
            "h:",
            "h:0",
            "h:70000",
            "h:abc",
            "h/",
            "h/x",
            "h/0",
            "[::1",
            "[::1]x",
            "1:2:3",
            "http://h",
            "h com espaço",
        ] {
            assert!(ServerAddress::parse(bad).is_err(), "{bad:?}");
        }
    }
}
