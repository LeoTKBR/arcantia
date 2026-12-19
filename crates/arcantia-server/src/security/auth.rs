//! Credenciais: hash de senha (Argon2id), tokens de sessão e limite de tentativas.
//!
//! Funções puras ou quase puras, testadas aqui. O hash de senha é caro de propósito
//! (~19 MiB de memória, dezenas de ms): chame-o via `spawn_blocking`.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use sha2::{Digest, Sha256};

/// Hash SHA-256 de um token de sessão (é isso que fica no banco, nunca o token).
pub type TokenHash = [u8; 32];

/// Gera o hash Argon2id (formato PHC) de uma senha, com sal aleatório.
pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let hash: PasswordHash = Argon2::default()
        .hash_password(password.as_bytes())
        .map_err(|e| anyhow!("falha ao gerar hash da senha: {e}"))?;
    Ok(hash.to_string())
}

/// Confere uma senha com o hash PHC salvo. Hash corrompido conta como senha errada.
pub fn verify_password(password: &str, phc: &str) -> bool {
    let Ok(hash) = PasswordHash::new(phc) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .is_ok()
}

/// Hash usado quando o usuário não existe, para que "usuário inexistente" e "senha errada"
/// levem o mesmo tempo (não revela quais contas existem).
pub fn dummy_hash() -> &'static str {
    use std::sync::OnceLock;
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| hash_password("arcantia-dummy-password").unwrap_or_default())
}

/// Comparação em tempo constante (para códigos de convite e afins).
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Bytes aleatórios do sistema operacional.
pub fn random_bytes<const N: usize>() -> anyhow::Result<[u8; N]> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).map_err(|e| anyhow!("gerador aleatório indisponível: {e}"))?;
    Ok(buf)
}

/// Novo token de sessão: `(token em hex para o cliente, hash para o banco)`.
pub fn new_session_token() -> anyhow::Result<(String, TokenHash)> {
    let token = hex::encode(random_bytes::<32>()?);
    let hash = token_hash(&token);
    Ok((token, hash))
}

pub fn token_hash(token: &str) -> TokenHash {
    let digest = Sha256::digest(token.as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// Senha aleatória alfanumérica (para os usuários do MySQL gerenciado).
pub fn random_password(len: usize) -> anyhow::Result<String> {
    const ALPHABET: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut out = String::with_capacity(len);
    while out.len() < len {
        for b in random_bytes::<64>().context("senha aleatória")? {
            // Rejeição para não enviesar: 256 - (256 % 57) = 228.
            if usize::from(b) < 256 - 256 % ALPHABET.len() && out.len() < len {
                out.push(char::from(ALPHABET[usize::from(b) % ALPHABET.len()]));
            }
        }
    }
    Ok(out)
}

/// Limite de tentativas de login/cadastro por IP (janela deslizante simples).
///
/// Não é estado de jogo: protege o portal de contas contra força bruta. Fica atrás de um `Mutex` curto
/// no portal de contas (nenhuma espera dentro da seção crítica).
#[derive(Debug)]
pub struct RateLimiter {
    max_attempts: usize,
    window: Duration,
    attempts: HashMap<IpAddr, Vec<Instant>>,
}

impl RateLimiter {
    pub fn new(max_attempts: usize, window: Duration) -> Self {
        Self {
            max_attempts,
            window,
            attempts: HashMap::new(),
        }
    }

    /// Registra uma tentativa. `Err(segundos)` se o IP estourou o limite.
    pub fn check(&mut self, ip: IpAddr, now: Instant) -> Result<(), u32> {
        let window = self.window;
        let (ip, max_attempts) = match ip.to_canonical() {
            // Um cliente IPv6 recebe uma rede /64 inteira: trocar de endereço não zera a contagem.
            IpAddr::V6(v6) if !v6.is_loopback() => {
                let network = v6.to_bits() >> 64 << 64;
                (Ipv6Addr::from_bits(network).into(), self.max_attempts)
            }
            // Com um túnel nesta máquina (playit, ngrok...), todos os jogadores chegam daqui. O
            // bloqueio por conta continua valendo.
            ip if ip.is_loopback() => (ip, self.max_attempts * 10),
            ip => (ip, self.max_attempts),
        };
        // Limpeza ocasional para o mapa não crescer sem limite.
        if self.attempts.len() > 10_000 {
            self.attempts
                .retain(|_, v| v.last().is_some_and(|t| now.duration_since(*t) < window));
        }
        let list = self.attempts.entry(ip).or_default();
        list.retain(|t| now.duration_since(*t) < window);
        if list.len() >= max_attempts {
            let oldest = list.first().copied().unwrap_or(now);
            let wait = window.saturating_sub(now.duration_since(oldest));
            return Err(u32::try_from(wait.as_secs().max(1)).unwrap_or(u32::MAX));
        }
        list.push(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip() {
        let h = hash_password("alohomora123").unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password("alohomora123", &h));
        assert!(!verify_password("errada", &h));
        assert!(!verify_password("alohomora123", "lixo"));
    }

    #[test]
    fn tokens_are_random_and_hashed() {
        let (a, ha) = new_session_token().unwrap();
        let (b, _) = new_session_token().unwrap();
        assert_ne!(a, b);
        assert!(arcantia_protocol::validate::session_token(&a));
        assert_eq!(token_hash(&a), ha);
    }

    #[test]
    fn constant_time_compare() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }

    #[test]
    fn random_passwords() {
        let p = random_password(24).unwrap();
        assert_eq!(p.len(), 24);
        assert!(p.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn rate_limit_blocks_and_recovers() {
        let ip: IpAddr = [1, 2, 3, 4].into();
        let mut rl = RateLimiter::new(2, Duration::from_secs(60));
        let t0 = Instant::now();
        assert!(rl.check(ip, t0).is_ok());
        assert!(rl.check(ip, t0).is_ok());
        assert!(rl.check(ip, t0).is_err());
        assert!(
            rl.check([5, 6, 7, 8].into(), t0).is_ok(),
            "outro IP não é afetado"
        );
        assert!(rl.check(ip, t0 + Duration::from_secs(61)).is_ok());

        let v6 = |text: &str| text.parse::<IpAddr>().unwrap();
        assert!(rl.check(v6("2804:14c::1"), t0).is_ok());
        assert!(rl.check(v6("2804:14c::2"), t0).is_ok());
        assert!(rl.check(v6("2804:14c::3"), t0).is_err(), "mesma /64");
        assert!(rl.check(v6("2804:14c:0:1::1"), t0).is_ok());
        let tunnel = v6("127.0.0.1");
        assert!((0..20).all(|_| rl.check(tunnel, t0).is_ok()));
        assert!(rl.check(tunnel, t0).is_err());
    }
}
