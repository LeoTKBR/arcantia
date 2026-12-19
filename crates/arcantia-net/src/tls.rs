//! TLS do ARCANTIA: certificado autoassinado + fixação por fingerprint.
//!
//! Servidores comunitários não têm certificado de uma CA. Em vez disso:
//! 1. o servidor gera (uma vez) um certificado autoassinado e o persiste;
//! 2. o servidor exibe o **fingerprint** SHA-256 do certificado no log de inicialização;
//! 3. o dono do servidor divulga `endereço + fingerprint`;
//! 4. o cliente só aceita o servidor se o certificado tiver exatamente esse fingerprint.
//!
//! O launcher também aceita **confiança no primeiro uso** (TOFU, como o SSH): no primeiro
//! contato com um endereço ele usa [`CertVerification::TrustOnFirstUse`], mostra e grava o
//! fingerprint recebido e, daí em diante, usa [`CertVerification::Pinned`]. Se o certificado
//! mudar, a conexão falha com [`FingerprintMismatch`] e o launcher avisa o jogador.
//! Ver `docs/architecture.md` (seção de segurança) e `docs/adr/0012-assinatura-pos-quantica.md`.

use std::path::Path;
use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, OtherError};
use sha2::{Digest, Sha256};

use crate::{NetError, Result};

/// Algoritmo de assinatura do certificado do servidor (autenticação no handshake TLS 1.3).
///
/// - [`Self::EcdsaP256`] (padrão): clássico, certificado pequeno (~0,5 KB).
/// - [`Self::MlDsa65`]: **pós-quântico** (ML-DSA-65, FIPS 204), via `aws-lc-rs`. Certificado de
///   ~5,5 KB e assinatura de 3,3 KB por handshake. Ver `docs/adr/0012-assinatura-pos-quantica.md`.
///
/// O cliente aceita os dois (o provedor anuncia ECDSA e ML-DSA em `signature_algorithms`), então a
/// escolha é só do servidor. Como o fingerprint fixa o certificado inteiro, ele fixa também o
/// algoritmo: não há como um atacante "rebaixar" um servidor ML-DSA para ECDSA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum CertAlgorithm {
    /// ECDSA P-256 com SHA-256 (`"ecdsa-p256"` em TOML).
    #[default]
    #[serde(rename = "ecdsa-p256")]
    EcdsaP256,
    /// ML-DSA-65, nível de segurança 3 do NIST (`"ml-dsa-65"` em TOML).
    #[serde(rename = "ml-dsa-65")]
    MlDsa65,
}

impl CertAlgorithm {
    fn rcgen(self) -> &'static rcgen::SignatureAlgorithm {
        match self {
            Self::EcdsaP256 => &rcgen::PKCS_ECDSA_P256_SHA256,
            Self::MlDsa65 => &rcgen::PKCS_ML_DSA_65,
        }
    }

    /// Identifica o algoritmo de uma chave PKCS#8 já gravada. `None` se não for um dos nossos.
    fn of_key(key: &PrivatePkcs8KeyDer<'_>) -> Option<Self> {
        let pair = rcgen::KeyPair::try_from(key).ok()?;
        [Self::EcdsaP256, Self::MlDsa65]
            .into_iter()
            .find(|alg| pair.algorithm() == alg.rcgen())
    }
}

impl std::fmt::Display for CertAlgorithm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::EcdsaP256 => "ECDSA P-256",
            Self::MlDsa65 => "ML-DSA-65 (pós-quântico)",
        })
    }
}

/// Certificado + chave do servidor.
#[derive(Debug)]
pub struct ServerIdentity {
    pub cert: CertificateDer<'static>,
    pub key: PrivatePkcs8KeyDer<'static>,
}

impl ServerIdentity {
    /// Gera uma identidade nova (autoassinada, ECDSA P-256) para
    /// [`arcantia_protocol::TLS_SERVER_NAME`].
    pub fn generate() -> Result<Self> {
        Self::generate_with(CertAlgorithm::default())
    }

    /// Gera uma identidade nova (autoassinada) com o algoritmo indicado.
    pub fn generate_with(algorithm: CertAlgorithm) -> Result<Self> {
        let cert_err = |e: rcgen::Error| NetError::Certificate(e.to_string());
        let key = rcgen::KeyPair::generate_for(algorithm.rcgen()).map_err(cert_err)?;
        let cert =
            rcgen::CertificateParams::new(vec![arcantia_protocol::TLS_SERVER_NAME.to_owned()])
                .and_then(|params| params.self_signed(&key))
                .map_err(cert_err)?;
        Ok(Self {
            cert: cert.der().clone(),
            key: PrivatePkcs8KeyDer::from(key.serialize_der()),
        })
    }

    /// Carrega `cert.der`/`key.der` de `dir`, ou gera (ECDSA P-256) e grava se não existirem.
    pub fn load_or_generate(dir: &Path) -> Result<Self> {
        Self::load_or_generate_with(dir, CertAlgorithm::default())
    }

    /// Carrega `cert.der`/`key.der` de `dir`, ou gera com `preferred` e grava se não existirem.
    ///
    /// **Um certificado existente nunca é trocado**, mesmo que seja de outro algoritmo: trocar
    /// muda o fingerprint e todos os jogadores teriam de confirmar o código novo. Para migrar,
    /// o dono apaga a pasta (ver ADR 0012); compare [`Self::algorithm`] com `preferred` para avisar.
    ///
    /// Se a geração com `preferred` falhar, cai para ECDSA P-256 (registrado no log).
    pub fn load_or_generate_with(dir: &Path, preferred: CertAlgorithm) -> Result<Self> {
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
        let identity = match Self::generate_with(preferred) {
            Ok(identity) => identity,
            Err(e) if preferred != CertAlgorithm::EcdsaP256 => {
                tracing::warn!(
                    algoritmo = %preferred,
                    "não foi possível gerar o certificado ({e}); usando ECDSA P-256"
                );
                Self::generate_with(CertAlgorithm::EcdsaP256)?
            }
            Err(e) => return Err(e),
        };
        std::fs::write(&cert_path, identity.cert.as_ref())?;
        std::fs::write(&key_path, identity.key.secret_pkcs8_der())?;
        Ok(identity)
    }

    /// Algoritmo de assinatura da chave desta identidade (`None` se não reconhecido).
    pub fn algorithm(&self) -> Option<CertAlgorithm> {
        CertAlgorithm::of_key(&self.key)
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
    /// Primeiro contato com um servidor ainda sem fingerprint salvo: aceita o certificado e o
    /// chamador **deve** gravar o fingerprint recebido e usar [`Self::Pinned`] dali em diante.
    /// Só o portal de contas do launcher usa este modo (ver docs do módulo).
    TrustOnFirstUse,
    /// Aceita qualquer certificado. **Somente desenvolvimento/testes locais**: permite
    /// ataques man-in-the-middle.
    InsecureAcceptAny,
}

impl CertVerification {
    /// `Pinned` se houver fingerprint válido salvo; senão, primeiro contato (TOFU).
    pub fn pinned_or_first_use(saved: Option<&str>) -> Self {
        match saved.and_then(normalize_fingerprint) {
            Some(fp) => Self::Pinned(fp),
            None => Self::TrustOnFirstUse,
        }
    }
}

/// O certificado apresentado pelo servidor não é o esperado.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("o certificado do servidor mudou (esperado {expected}, recebido {actual})")]
pub struct FingerprintMismatch {
    pub expected: String,
    pub actual: String,
}

impl FingerprintMismatch {
    /// Procura um `FingerprintMismatch` dentro de um erro de IO do TLS (tokio-rustls embrulha o
    /// `rustls::Error` em `io::Error`).
    pub fn from_io(err: &std::io::Error) -> Option<Self> {
        let inner = err.get_ref()?.downcast_ref::<rustls::Error>()?;
        match inner {
            rustls::Error::InvalidCertificate(CertificateError::Other(OtherError(e))) => {
                e.downcast_ref::<Self>().cloned()
            }
            _ => None,
        }
    }
}

/// Configuração TLS 1.3 de servidor com o certificado do ARCANTIA.
pub(crate) fn server_tls_config(
    identity: &ServerIdentity,
    alpn: &[u8],
) -> Result<rustls::ServerConfig> {
    let mut tls = rustls::ServerConfig::builder_with_provider(crypto_provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(vec![identity.cert.clone()], identity.key_der())?;
    tls.alpn_protocols = vec![alpn.to_vec()];
    Ok(tls)
}

/// Configuração TLS 1.3 de cliente com a política de verificação indicada.
pub(crate) fn client_tls_config(
    verification: CertVerification,
    alpn: &[u8],
) -> Result<rustls::ClientConfig> {
    let mut tls = rustls::ClientConfig::builder_with_provider(crypto_provider())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(FingerprintVerifier::new(verification)))
        .with_no_client_auth();
    tls.alpn_protocols = vec![alpn.to_vec()];
    Ok(tls)
}

/// Grupo de troca de chaves exigido: **X25519MLKEM768** (híbrido clássico + pós-quântico,
/// ML-KEM-768 do FIPS 203). Cliente e servidor são nossos, então não há negociação para
/// algoritmos só clássicos: um par sem ML-KEM simplesmente não conecta.
///
/// Protege contra "colher agora, decifrar depois" (tráfego gravado hoje e quebrado por um
/// computador quântico no futuro). A autenticação do servidor continua por assinatura ECDSA
/// (ou ML-DSA, ver [`CertAlgorithm`]) + fingerprint fixado; ver `docs/adr/0008-criptografia.md`.
pub const KX_GROUP: &str = "X25519MLKEM768";

/// Provedor criptográfico: `aws-lc-rs` restrito ao grupo híbrido pós-quântico.
pub(crate) fn crypto_provider() -> Arc<CryptoProvider> {
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    provider.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768];
    Arc::new(provider)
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
            CertVerification::InsecureAcceptAny | CertVerification::TrustOnFirstUse => {
                Ok(ServerCertVerified::assertion())
            }
            CertVerification::Pinned(expected) => {
                let actual = fingerprint(end_entity);
                let expected = normalize_fingerprint(expected).unwrap_or_else(|| expected.clone());
                if expected == actual {
                    Ok(ServerCertVerified::assertion())
                } else {
                    Err(rustls::Error::InvalidCertificate(CertificateError::Other(
                        OtherError(Arc::new(FingerprintMismatch { expected, actual })),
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
    fn provider_is_post_quantum_only() {
        let p = crypto_provider();
        let names: Vec<String> = p
            .kx_groups
            .iter()
            .map(|g| format!("{:?}", g.name()))
            .collect();
        assert_eq!(names, vec![KX_GROUP.to_owned()]);
    }

    #[test]
    fn identity_persists() {
        let dir = std::env::temp_dir().join(format!("arcantia-tls-test-{}", std::process::id()));
        let a = ServerIdentity::load_or_generate(&dir).unwrap();
        let b = ServerIdentity::load_or_generate(&dir).unwrap();
        assert_eq!(a.fingerprint(), b.fingerprint());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cert_algorithm_detection_and_names() {
        let ecdsa = ServerIdentity::generate().unwrap();
        assert_eq!(ecdsa.algorithm(), Some(CertAlgorithm::EcdsaP256));
        let ml_dsa = ServerIdentity::generate_with(CertAlgorithm::MlDsa65).unwrap();
        assert_eq!(ml_dsa.algorithm(), Some(CertAlgorithm::MlDsa65));
        // Certificado ML-DSA-65: chave pública de 1952 bytes + assinatura de 3309 bytes.
        assert!(ml_dsa.cert.len() > 5000, "{} bytes", ml_dsa.cert.len());

        // Nomes usados na configuração (TOML) do servidor.
        use serde::Deserialize;
        use serde::de::IntoDeserializer;
        let parse = |s: &str| {
            CertAlgorithm::deserialize(s.into_deserializer()
                as serde::de::value::StrDeserializer<'_, serde::de::value::Error>)
        };
        assert_eq!(parse("ecdsa-p256").unwrap(), CertAlgorithm::EcdsaP256);
        assert_eq!(parse("ml-dsa-65").unwrap(), CertAlgorithm::MlDsa65);
        assert!(parse("rsa").is_err());
    }

    #[test]
    fn existing_certificate_is_never_replaced() {
        let dir = std::env::temp_dir().join(format!("arcantia-tls-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let old = ServerIdentity::load_or_generate(&dir).unwrap();
        let again = ServerIdentity::load_or_generate_with(&dir, CertAlgorithm::MlDsa65).unwrap();
        assert_eq!(old.fingerprint(), again.fingerprint());
        assert_eq!(again.algorithm(), Some(CertAlgorithm::EcdsaP256));
        let _ = std::fs::remove_dir_all(&dir);

        let fresh = ServerIdentity::load_or_generate_with(&dir, CertAlgorithm::MlDsa65).unwrap();
        assert_eq!(fresh.algorithm(), Some(CertAlgorithm::MlDsa65));
        let reloaded = ServerIdentity::load_or_generate(&dir).unwrap();
        assert_eq!(reloaded.fingerprint(), fresh.fingerprint());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Clientes já anunciam ML-DSA: um servidor que migre não exige atualizar o launcher/mod.
    #[test]
    fn client_offers_ml_dsa_and_ecdsa() {
        let schemes =
            FingerprintVerifier::new(CertVerification::TrustOnFirstUse).supported_verify_schemes();
        assert!(schemes.contains(&rustls::SignatureScheme::ML_DSA_65));
        assert!(schemes.contains(&rustls::SignatureScheme::ECDSA_NISTP256_SHA256));
    }

    /// Verificador que registra o esquema de assinatura usado pelo servidor no handshake.
    #[derive(Debug)]
    struct Recording {
        inner: FingerprintVerifier,
        seen: std::sync::Mutex<Vec<rustls::SignatureScheme>>,
    }

    impl ServerCertVerifier for Recording {
        fn verify_server_cert(
            &self,
            end_entity: &CertificateDer<'_>,
            intermediates: &[CertificateDer<'_>],
            server_name: &ServerName<'_>,
            ocsp: &[u8],
            now: UnixTime,
        ) -> std::result::Result<ServerCertVerified, rustls::Error> {
            self.inner
                .verify_server_cert(end_entity, intermediates, server_name, ocsp, now)
        }
        fn verify_tls12_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &DigitallySignedStruct,
        ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
            self.inner.verify_tls12_signature(message, cert, dss)
        }
        fn verify_tls13_signature(
            &self,
            message: &[u8],
            cert: &CertificateDer<'_>,
            dss: &DigitallySignedStruct,
        ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
            self.seen.lock().unwrap().push(dss.scheme);
            self.inner.verify_tls13_signature(message, cert, dss)
        }
        fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
            self.inner.supported_verify_schemes()
        }
    }

    /// Handshake TLS 1.3 real (TCP em memória, como o portal de contas) com cada algoritmo.
    #[tokio::test]
    async fn tls_handshake_signs_with_configured_algorithm() {
        for (alg, scheme) in [
            (
                CertAlgorithm::EcdsaP256,
                rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            ),
            (CertAlgorithm::MlDsa65, rustls::SignatureScheme::ML_DSA_65),
        ] {
            let identity = ServerIdentity::generate_with(alg).unwrap();
            let server = server_tls_config(&identity, b"teste").unwrap();
            let recording = Arc::new(Recording {
                inner: FingerprintVerifier::new(CertVerification::Pinned(identity.fingerprint())),
                seen: std::sync::Mutex::new(Vec::new()),
            });
            let mut client = rustls::ClientConfig::builder_with_provider(crypto_provider())
                .with_protocol_versions(&[&rustls::version::TLS13])
                .unwrap()
                .dangerous()
                .with_custom_certificate_verifier(recording.clone())
                .with_no_client_auth();
            client.alpn_protocols = vec![b"teste".to_vec()];

            let (a, b) = tokio::io::duplex(64 * 1024);
            let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server));
            let connector = tokio_rustls::TlsConnector::from(Arc::new(client));
            let name = ServerName::try_from(arcantia_protocol::TLS_SERVER_NAME).unwrap();
            let (s, c) = tokio::join!(acceptor.accept(a), connector.connect(name, b));
            let (_s, c) = (s.unwrap(), c.unwrap());
            assert_eq!(*recording.seen.lock().unwrap(), vec![scheme], "{alg}");
            let group = c.get_ref().1.negotiated_key_exchange_group().unwrap();
            assert_eq!(format!("{:?}", group.name()), KX_GROUP);
        }
    }

    /// Handshake QUIC real (quinn em localhost) com certificado ML-DSA: o certificado de ~5,5 KB
    /// + assinatura de 3,3 KB passam do limite antiamplificação (3x os 1200 bytes do Initial do
    /// cliente) e exigem idas e voltas extras, mas a conexão precisa fechar normalmente.
    #[tokio::test]
    async fn quic_handshake_with_ml_dsa_and_pinning() {
        let identity = ServerIdentity::generate_with(CertAlgorithm::MlDsa65).unwrap();
        let server = crate::endpoint::server(([127, 0, 0, 1], 0).into(), &identity).unwrap();
        let addr = server.local_addr().unwrap();
        let accept = tokio::spawn(async move {
            let conn = server.accept().await.unwrap().await.unwrap();
            conn.closed().await;
        });

        let pinned = CertVerification::Pinned(identity.fingerprint());
        let client = crate::endpoint::client(pinned, addr).unwrap();
        let conn = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            client
                .connect(addr, arcantia_protocol::TLS_SERVER_NAME)
                .unwrap(),
        )
        .await
        .expect("handshake QUIC com ML-DSA não terminou em 10 s")
        .unwrap();
        conn.close(0u32.into(), b"ok");
        accept.await.unwrap();

        // Fingerprint errado continua sendo recusado.
        let wrong =
            crate::endpoint::client(CertVerification::Pinned("00".repeat(32)), addr).unwrap();
        let other = ServerIdentity::generate_with(CertAlgorithm::MlDsa65).unwrap();
        let server = crate::endpoint::server(([127, 0, 0, 1], 0).into(), &other).unwrap();
        let addr = server.local_addr().unwrap();
        tokio::spawn(async move {
            if let Some(incoming) = server.accept().await {
                let _ = incoming.await;
            }
        });
        let result = wrong
            .connect(addr, arcantia_protocol::TLS_SERVER_NAME)
            .unwrap()
            .await;
        assert!(result.is_err());
    }
}
