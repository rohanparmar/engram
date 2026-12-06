//! Inspector clients authenticated by the explicitly installed operator CA
//! have the same capabilities as a local inspector operator.
use axum_server::tls_rustls::RustlsConfig;
use rustls::{
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer},
    server::WebPkiClientVerifier,
    RootCertStore, ServerConfig,
};
use std::{path::PathBuf, sync::Arc};

#[derive(Debug)]
pub struct OperatorTls {
    pub certificate: PathBuf,
    pub private_key: PathBuf,
    pub client_ca: PathBuf,
}

impl OperatorTls {
    pub fn load(&self) -> Result<RustlsConfig, String> {
        let certificate = CertificateDer::pem_file_iter(&self.certificate)
            .map_err(|_| "invalid server certificate")?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "invalid server certificate")?;
        let key =
            PrivateKeyDer::from_pem_file(&self.private_key).map_err(|_| "invalid server key")?;
        let mut roots = RootCertStore::empty();
        for ca in CertificateDer::pem_file_iter(&self.client_ca).map_err(|_| "invalid client CA")? {
            roots
                .add(ca.map_err(|_| "invalid client CA")?)
                .map_err(|_| "invalid client CA")?;
        }
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier =
            WebPkiClientVerifier::builder_with_provider(Arc::new(roots), Arc::clone(&provider))
                .build()
                .map_err(|_| "invalid client CA")?;
        let mut tls = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|_| "TLS unavailable")?
            .with_client_cert_verifier(verifier)
            .with_single_cert(certificate, key)
            .map_err(|_| "invalid TLS identity")?;
        tls.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        Ok(RustlsConfig::from_config(Arc::new(tls)))
    }
}
