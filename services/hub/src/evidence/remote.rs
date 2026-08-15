//! Bounded remote MCAP evidence reads.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::http::header::{ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_LENGTH};
use axum::http::{Method, Request, StatusCode, Uri};
use engram_evidence::{S3CompatibleLocator, StableLocator};
use engram_mcap_adapter::{AdapterByteSha256, IndexLimits, RawMcapIndex, WholeObjectMcapIndexer};
use http_body_util::{BodyExt, Empty};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use rustls::{ClientConfig, RootCertStore};
use tokio::sync::Semaphore;

use super::{
    map_index_error, EvidenceCatalogError, ExpectedMcapObject, McapIndexSource, ReadCapability,
};

type HttpsClient = Client<HttpsConnector<HttpConnector>, Empty<Bytes>>;

/// HTTPS-only whole-object reader for query-authenticated presigned S3 GETs.
///
/// Callers supply the exact trust anchors for their object-store endpoint. The
/// source accepts one path-style request, never follows redirects or retries,
/// and returns an MCAP index only after final size and SHA-256 verification.
#[derive(Clone)]
pub struct PresignedGetSource {
    client: HttpsClient,
    limits: IndexLimits,
    whole_request_timeout: Duration,
    admission: Arc<Semaphore>,
}

impl PresignedGetSource {
    /// Builds a presigned HTTPS source with caller-owned trust anchors.
    ///
    /// # Errors
    ///
    /// Rejects an empty root store, a zero timeout, or an unusable TLS
    /// protocol configuration before any request can be dispatched.
    pub fn new(
        roots: RootCertStore,
        limits: IndexLimits,
        whole_request_timeout: Duration,
    ) -> Result<Self, EvidenceCatalogError> {
        if roots.is_empty() || whole_request_timeout.is_zero() {
            return Err(EvidenceCatalogError::InvalidSource);
        }
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|_| EvidenceCatalogError::InvalidSource)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connector = HttpsConnectorBuilder::new()
            .with_tls_config(tls)
            .https_only()
            .enable_http1()
            .build();
        let mut builder = Client::builder(TokioExecutor::new());
        builder.retry_canceled_requests(false);
        Ok(Self {
            client: builder.build(connector),
            limits,
            whole_request_timeout,
            admission: Arc::new(Semaphore::new(1)),
        })
    }

    async fn fetch(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected: ExpectedMcapObject,
    ) -> Result<RawMcapIndex, EvidenceCatalogError> {
        let StableLocator::S3Compatible(s3_locator) = locator else {
            return Err(EvidenceCatalogError::UnsupportedSource);
        };
        let ReadCapability::Presigned(capability) = capability else {
            return Err(EvidenceCatalogError::UnsupportedSource);
        };
        let admission = self
            .admission
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;

        let preflight = capability.validate_for_s3_get_at(locator, unix_seconds()?)?;
        let checked_uri = preflight
            .request_uri_at(unix_seconds()?)?
            .parse::<Uri>()
            .map_err(|_| EvidenceCatalogError::InvalidCapability)?;
        if checked_uri.path() != canonical_path_style_path(s3_locator) {
            return Err(EvidenceCatalogError::InvalidCapability);
        }

        let request_uri = preflight.request_uri_at(unix_seconds()?)?;
        let request = Request::builder()
            .method(Method::GET)
            .uri(request_uri)
            .header(ACCEPT_ENCODING, "identity")
            .body(Empty::<Bytes>::new())
            .map_err(|_| EvidenceCatalogError::InvalidCapability)?;
        let response = self
            .client
            .request(request)
            .await
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        validate_status(response.status())?;
        validate_content_encoding(response.headers())?;
        let declared_file_bytes = declared_content_length(response.headers())?;
        let expected_digest = AdapterByteSha256::from_bytes(*expected.content().as_bytes());
        let mut indexer = WholeObjectMcapIndexer::new(
            expected.file_bytes(),
            declared_file_bytes,
            expected_digest,
            &self.limits,
        )
        .map_err(|error| map_index_error(&error))?;

        let mut body = response.into_body();
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
            if let Some(data) = frame.data_ref() {
                indexer
                    .push(data)
                    .map_err(|error| map_index_error(&error))?;
            }
        }
        tokio::task::spawn_blocking(move || {
            let _admission = admission;
            indexer.finish()
        })
        .await
        .map_err(|_| EvidenceCatalogError::StorageUnavailable)?
        .map_err(|error| map_index_error(&error))
    }
}

impl McapIndexSource for PresignedGetSource {
    async fn index(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected: ExpectedMcapObject,
    ) -> Result<RawMcapIndex, EvidenceCatalogError> {
        tokio::time::timeout(
            self.whole_request_timeout,
            self.fetch(locator, capability, expected),
        )
        .await
        .map_err(|_| EvidenceCatalogError::StorageUnavailable)?
    }
}

fn unix_seconds() -> Result<u64, EvidenceCatalogError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| EvidenceCatalogError::StorageUnavailable)
}

fn canonical_path_style_path(locator: &S3CompatibleLocator) -> String {
    let mut path = String::with_capacity(locator.bucket().len() + locator.object_key().len() + 2);
    path.push('/');
    encode_path_bytes(&mut path, locator.bucket().as_bytes(), false);
    path.push('/');
    encode_path_bytes(&mut path, locator.object_key().as_bytes(), true);
    path
}

fn encode_path_bytes(output: &mut String, input: &[u8], preserve_slash: bool) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &byte in input {
        if byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~')
            || (preserve_slash && byte == b'/')
        {
            output.push(char::from(byte));
        } else {
            output.push('%');
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
}

fn validate_status(status: StatusCode) -> Result<(), EvidenceCatalogError> {
    if status == StatusCode::OK {
        Ok(())
    } else if status.is_redirection()
        || matches!(
            status,
            StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE
        )
    {
        Err(EvidenceCatalogError::InvalidSource)
    } else if status == StatusCode::NOT_FOUND {
        Err(EvidenceCatalogError::NotFound)
    } else {
        Err(EvidenceCatalogError::StorageUnavailable)
    }
}

fn validate_content_encoding(headers: &axum::http::HeaderMap) -> Result<(), EvidenceCatalogError> {
    let mut values = headers.get_all(CONTENT_ENCODING).iter();
    let Some(value) = values.next() else {
        return Ok(());
    };
    if values.next().is_some() || !value.as_bytes().eq_ignore_ascii_case(b"identity") {
        return Err(EvidenceCatalogError::InvalidSource);
    }
    Ok(())
}

fn declared_content_length(
    headers: &axum::http::HeaderMap,
) -> Result<Option<u64>, EvidenceCatalogError> {
    let mut values = headers.get_all(CONTENT_LENGTH).iter();
    let Some(value) = values.next() else {
        return Ok(None);
    };
    if values.next().is_some() {
        return Err(EvidenceCatalogError::InvalidSource);
    }
    let raw = value
        .to_str()
        .map_err(|_| EvidenceCatalogError::InvalidSource)?;
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(EvidenceCatalogError::InvalidSource);
    }
    raw.parse::<u64>()
        .map(Some)
        .map_err(|_| EvidenceCatalogError::InvalidSource)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn path_style_binding_uses_aws_uri_encoding_without_rewriting_slashes() {
        let locator = S3CompatibleLocator::new(
            "https://objects.example",
            "bucket-name",
            "folder/literal %2F/雪.mcap",
        )
        .unwrap();
        assert_eq!(
            canonical_path_style_path(&locator),
            "/bucket-name/folder/literal%20%252F/%E9%9B%AA.mcap"
        );
    }

    #[test]
    fn duplicate_and_malformed_content_lengths_fail_closed() {
        let mut duplicate = axum::http::HeaderMap::new();
        duplicate.append(CONTENT_LENGTH, HeaderValue::from_static("10"));
        duplicate.append(CONTENT_LENGTH, HeaderValue::from_static("10"));
        assert_eq!(
            declared_content_length(&duplicate),
            Err(EvidenceCatalogError::InvalidSource)
        );

        let mut malformed = axum::http::HeaderMap::new();
        malformed.insert(CONTENT_LENGTH, HeaderValue::from_static("ten"));
        assert_eq!(
            declared_content_length(&malformed),
            Err(EvidenceCatalogError::InvalidSource)
        );
    }
}
