//! TLS do HLMP: certificado autoassinado + fixação por fingerprint.
//!
//! Servidores comunitários não têm certificado de uma CA. Em vez disso:
//! 1. o servidor gera (uma vez) um certificado autoassinado e o persiste;
//! 2. o servidor exibe o **fingerprint** SHA-256 do certificado no log de inicialização;
//! 3. o dono do servidor divulga `endereço + fingerprint`;
//! 4. o cliente só aceita o servidor se o certificado tiver exatamente esse fingerprint.

use std::path::Path;
use std::sync::Arc;

use rustls::DigitallySignedStruct;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use sha2::{Digest, Sha256};

use crate::{NetError, Result};

/// Certificado + chave do servidor.
#[derive(Debug)]
pub struct ServerIdentity {
    pub cert: CertificateDer<'static>,
    pub key: PrivatePkcs8KeyDer<'static>,
}

impl ServerIdentity {
    /// Gera uma identidade nova (autoassinada) para [`hlmp_protocol::TLS_SERVER_NAME`].
    pub fn generate() -> Result<Self> {
        let certified =
            rcgen::generate_simple_self_signed(vec![hlmp_protocol::TLS_SERVER_NAME.to_owned()])
                .map_err(|e| NetError::Certificate(e.to_string()))?;
        Ok(Self {
            cert: certified.cert.der().clone(),
            key: PrivatePkcs8KeyDer::from(certified.signing_key.serialize_der()),
        })
    }

    /// Carrega `cert.der`/`key.der` de `dir`, ou gera e grava se não existirem.
    pub fn load_or_generate(dir: &Path) -> Result<Self> {
        let cert_path = dir.join("cert.der");
        let key_path = dir.join("key.der");
        if cert_path.exists() && key_path.exists() {
            let cert = std::fs::read(&cert_path)?;
            let key = std::fs::read(&key_path)?;
            return Ok(Self {
                cert: CertificateDer::from(cert),
                key: PrivatePkcs8KeyDer::from(key),
            });
        }
        std::fs::create_dir_all(dir)?;
        let identity = Self::generate()?;
        std::fs::write(&cert_path, identity.cert.as_ref())?;
        std::fs::write(&key_path, identity.key.secret_pkcs8_der())?;
        Ok(identity)
    }

    pub fn fingerprint(&self) -> String {
        fingerprint(&self.cert)
    }

    pub(crate) fn key_der(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(self.key.clone_key())
    }
}

/// SHA-256 do certificado em hexadecimal minúsculo (64 caracteres).
pub fn fingerprint(cert: &CertificateDer<'_>) -> String {
    hex::encode(Sha256::digest(cert.as_ref()))
}

/// Normaliza um fingerprint digitado pelo usuário (aceita `:`/espaços e maiúsculas).
pub fn normalize_fingerprint(input: &str) -> Option<String> {
    let clean: String = input
        .chars()
        .filter(|c| !matches!(c, ':' | ' ' | '-'))
        .collect::<String>()
        .to_ascii_lowercase();
    (clean.len() == 64 && clean.chars().all(|c| c.is_ascii_hexdigit())).then_some(clean)
}

/// Como o cliente valida o certificado do servidor.
#[derive(Debug, Clone)]
pub enum CertVerification {
    /// Aceita apenas o certificado com este fingerprint SHA-256 (hex). **Padrão em produção.**
    Pinned(String),
    /// Aceita qualquer certificado. **Somente desenvolvimento/testes locais**: permite
    /// ataques man-in-the-middle.
    InsecureAcceptAny,
}

/// Provedor criptográfico. Usamos `ring` (build simples no Windows, sem CMake/NASM).
/// O rustls o marcou como obsoleto por não ter troca de chaves pós-quântica; migrar para
/// `aws-lc-rs` está registrado em `docs/adr/0002-transporte-quic.md`.
#[allow(deprecated)]
pub(crate) fn crypto_provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

#[derive(Debug)]
pub(crate) struct FingerprintVerifier {
    mode: CertVerification,
    provider: Arc<CryptoProvider>,
}

impl FingerprintVerifier {
    pub(crate) fn new(mode: CertVerification) -> Self {
        Self {
            mode,
            provider: crypto_provider(),
        }
    }
}

impl ServerCertVerifier for FingerprintVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        match &self.mode {
            CertVerification::InsecureAcceptAny => Ok(ServerCertVerified::assertion()),
            CertVerification::Pinned(expected) => {
                let actual = fingerprint(end_entity);
                if normalize_fingerprint(expected).as_deref() == Some(actual.as_str()) {
                    Ok(ServerCertVerified::assertion())
                } else {
                    Err(rustls::Error::General(format!(
                        "fingerprint do servidor não confere (recebido {actual})"
                    )))
                }
            }
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_normalization() {
        let fp = "AB:".repeat(32);
        assert_eq!(normalize_fingerprint(&fp).unwrap(), "ab".repeat(32));
        assert!(normalize_fingerprint("abc").is_none());
    }

    #[test]
    fn identity_persists() {
        let dir = std::env::temp_dir().join(format!("hlmp-tls-test-{}", std::process::id()));
        let a = ServerIdentity::load_or_generate(&dir).unwrap();
        let b = ServerIdentity::load_or_generate(&dir).unwrap();
        assert_eq!(a.fingerprint(), b.fingerprint());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
