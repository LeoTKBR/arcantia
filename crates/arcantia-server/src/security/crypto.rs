//! Cifragem de dados sensíveis **em repouso** (no banco).
//!
//! - Algoritmo: AES-256-GCM (aws-lc-rs). Cifras simétricas com chave de 256 bits continuam
//!   seguras contra computadores quânticos (Grover reduz a força efetiva para ~128 bits).
//! - Chave mestra: 32 bytes aleatórios em `data/keys/master.key`, criada na primeira execução.
//!   **Faça backup**: sem ela, os campos cifrados ficam ilegíveis (as contas continuam
//!   funcionando; só os dados cifrados, como IPs de auditoria, se perdem).
//! - Cada valor cifrado leva um **contexto** como dado associado (AAD), por exemplo
//!   `"login_audit.ip"`: um valor copiado de uma coluna para outra não decifra.
//!
//! O que é cifrado hoje: endereços IP (auditoria de login, sessões, sessões de jogo).
//! Senhas não são cifradas, e sim transformadas com Argon2id (irreversível; ver `auth`).
//! Tokens de sessão guardam só o SHA-256.
//!
//! Formato de um valor cifrado: `[versão=1][nonce: 12 bytes][texto cifrado + tag: n+16]`.

use std::net::IpAddr;
use std::path::Path;

use anyhow::{Context, anyhow, bail};
use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};

const FORMAT_V1: u8 = 1;
const KEY_LEN: usize = 32;

/// Contextos (AAD) usados no banco. Mudar um valor torna ilegíveis os dados já gravados.
pub mod context {
    pub const LOGIN_AUDIT_IP: &str = "arcantia/login_audit.ip";
    pub const SESSION_IP: &str = "arcantia/account_sessions.ip";
    pub const PLAY_SESSION_IP: &str = "arcantia/play_sessions.ip";
}

/// Chave de dados do servidor.
pub struct DataKey {
    key: LessSafeKey,
}

impl std::fmt::Debug for DataKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DataKey(<oculta>)")
    }
}

impl DataKey {
    pub fn from_bytes(bytes: &[u8; KEY_LEN]) -> anyhow::Result<Self> {
        let unbound =
            UnboundKey::new(&AES_256_GCM, bytes).map_err(|_| anyhow!("chave AES inválida"))?;
        Ok(Self {
            key: LessSafeKey::new(unbound),
        })
    }

    /// Chave aleatória que não é salva (testes, modo `memory`).
    pub fn ephemeral() -> anyhow::Result<Self> {
        Self::from_bytes(&crate::security::auth::random_bytes::<KEY_LEN>()?)
    }

    /// Lê a chave de `path` ou cria uma nova (permissão restrita ao dono no Unix).
    pub fn load_or_create(path: &Path) -> anyhow::Result<Self> {
        if path.exists() {
            let bytes = std::fs::read(path)
                .with_context(|| format!("não foi possível ler {}", path.display()))?;
            let bytes: [u8; KEY_LEN] = bytes.as_slice().try_into().map_err(|_| {
                anyhow!(
                    "{} corrompido (esperados {KEY_LEN} bytes, encontrados {})",
                    path.display(),
                    bytes.len()
                )
            })?;
            return Self::from_bytes(&bytes);
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let bytes = crate::security::auth::random_bytes::<KEY_LEN>()?;
        write_private(path, &bytes)
            .with_context(|| format!("não foi possível criar {}", path.display()))?;
        Self::from_bytes(&bytes)
    }

    /// Cifra `plaintext` vinculado a `context`.
    pub fn seal(&self, context: &str, plaintext: &[u8]) -> anyhow::Result<Vec<u8>> {
        let nonce_bytes = crate::security::auth::random_bytes::<NONCE_LEN>()?;
        let mut in_out = plaintext.to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce_bytes),
                Aad::from(context.as_bytes()),
                &mut in_out,
            )
            .map_err(|_| anyhow!("falha ao cifrar"))?;
        let mut out = Vec::with_capacity(1 + NONCE_LEN + in_out.len());
        out.push(FORMAT_V1);
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&in_out);
        Ok(out)
    }

    /// Decifra um valor produzido por [`Self::seal`] com o mesmo `context`.
    pub fn open(&self, context: &str, sealed: &[u8]) -> anyhow::Result<Vec<u8>> {
        let Some((&version, rest)) = sealed.split_first() else {
            bail!("valor cifrado vazio");
        };
        if version != FORMAT_V1 {
            bail!("formato de cifra desconhecido: {version}");
        }
        if rest.len() < NONCE_LEN + 16 {
            bail!("valor cifrado truncado");
        }
        let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
        let nonce =
            Nonce::try_assume_unique_for_key(nonce).map_err(|_| anyhow!("nonce inválido"))?;
        let mut buf = ciphertext.to_vec();
        let plain = self
            .key
            .open_in_place(nonce, Aad::from(context.as_bytes()), &mut buf)
            .map_err(|_| anyhow!("falha ao decifrar (chave ou contexto errados)"))?;
        Ok(plain.to_vec())
    }

    /// Cifra um endereço IP (ou `None` se a cifra falhar: auditoria não pode derrubar o login).
    pub fn seal_ip(&self, context: &str, ip: IpAddr) -> Option<Vec<u8>> {
        self.seal(context, ip.to_string().as_bytes()).ok()
    }

    pub fn open_ip(&self, context: &str, sealed: &[u8]) -> Option<IpAddr> {
        let plain = self.open(context, sealed).ok()?;
        std::str::from_utf8(&plain).ok()?.parse().ok()
    }
}

#[cfg(unix)]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(bytes)
}

#[cfg(not(unix))]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    // No Windows a pasta `data` herda as permissões do perfil/pasta do servidor.
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    f.write_all(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_open_roundtrip_and_context_binding() {
        let key = DataKey::ephemeral().unwrap();
        let sealed = key.seal("a", b"segredo").unwrap();
        assert_eq!(sealed[0], FORMAT_V1);
        assert!(!sealed.windows(7).any(|w| w == b"segredo"));
        assert_eq!(key.open("a", &sealed).unwrap(), b"segredo");
        assert!(
            key.open("b", &sealed).is_err(),
            "contexto diferente não decifra"
        );
        let other = DataKey::ephemeral().unwrap();
        assert!(
            other.open("a", &sealed).is_err(),
            "chave diferente não decifra"
        );
        let mut tampered = sealed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(key.open("a", &tampered).is_err(), "adulteração é detectada");
    }

    #[test]
    fn nonces_differ() {
        let key = DataKey::ephemeral().unwrap();
        assert_ne!(key.seal("a", b"x").unwrap(), key.seal("a", b"x").unwrap());
    }

    #[test]
    fn ip_roundtrip() {
        let key = DataKey::ephemeral().unwrap();
        let ip: IpAddr = "2001:db8::1".parse().unwrap();
        let sealed = key.seal_ip(context::LOGIN_AUDIT_IP, ip).unwrap();
        assert_eq!(key.open_ip(context::LOGIN_AUDIT_IP, &sealed), Some(ip));
    }

    #[test]
    fn key_file_persists() {
        let dir = std::env::temp_dir().join(format!("arcantia-key-{}", std::process::id()));
        let path = dir.join("keys/master.key");
        let a = DataKey::load_or_create(&path).unwrap();
        let sealed = a.seal("c", b"v").unwrap();
        let b = DataKey::load_or_create(&path).unwrap();
        assert_eq!(b.open("c", &sealed).unwrap(), b"v");
        std::fs::write(&path, b"curta").unwrap();
        assert!(DataKey::load_or_create(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
