use std::fmt::{self, Debug, Formatter};

use http::Uri;

use crate::bounded::{
    EvidenceField, SensitiveString, ValidationError, MAX_LOCAL_RELATIVE_PATH_BYTES,
    MAX_LOCAL_ROOT_ID_BYTES, MAX_S3_BUCKET_BYTES, MAX_S3_ENDPOINT_BYTES, MAX_S3_OBJECT_KEY_BYTES,
};

/// Stable evidence locator. No variant can contain a presigned URL.
#[derive(Clone, Eq, Hash, PartialEq)]
pub enum StableLocator {
    Local(LocalLocator),
    S3Compatible(S3CompatibleLocator),
}

impl Debug for StableLocator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local(locator) => formatter.debug_tuple("Local").field(locator).finish(),
            Self::S3Compatible(locator) => formatter
                .debug_tuple("S3Compatible")
                .field(locator)
                .finish(),
        }
    }
}

/// Logical local root plus traversal-safe, platform-independent relative path.
#[derive(Clone, Eq, Hash, PartialEq)]
pub struct LocalLocator {
    root_id: SensitiveString,
    relative_path: SensitiveString,
}

impl LocalLocator {
    /// Construct a local locator without resolving or touching the filesystem.
    ///
    /// # Errors
    ///
    /// Rejects empty or over-budget fields, non-identifier root IDs, absolute
    /// paths, backslashes, empty components, `.` and `..`, controls, and URI
    /// values.
    pub fn new(root_id: &str, relative_path: &str) -> Result<Self, ValidationError> {
        let root_id = SensitiveString::identifier(
            root_id,
            EvidenceField::LocalRootId,
            MAX_LOCAL_ROOT_ID_BYTES,
        )?;
        let relative_path = SensitiveString::bounded(
            relative_path,
            EvidenceField::LocalRelativePath,
            MAX_LOCAL_RELATIVE_PATH_BYTES,
        )?;
        validate_relative_path(relative_path.as_str())?;
        Ok(Self {
            root_id,
            relative_path,
        })
    }

    #[must_use]
    pub fn root_id(&self) -> &str {
        self.root_id.as_str()
    }

    #[must_use]
    pub fn relative_path(&self) -> &str {
        self.relative_path.as_str()
    }
}

impl Debug for LocalLocator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LocalLocator")
            .field("root_id", &self.root_id)
            .field("relative_path", &self.relative_path)
            .finish()
    }
}

/// Stable generic S3-compatible object locator.
///
/// The endpoint is only an HTTP(S) origin. Bucket and key are separate bounded
/// fields, so credentials, query capabilities, and presigned URLs are not
/// representable as the locator URI.
#[derive(Clone, Eq, Hash, PartialEq)]
pub struct S3CompatibleLocator {
    endpoint_origin: SensitiveString,
    bucket: SensitiveString,
    object_key: SensitiveString,
}

impl S3CompatibleLocator {
    /// Construct an S3-compatible stable locator without performing I/O.
    ///
    /// # Errors
    ///
    /// Rejects malformed endpoints, credentials/user information, endpoint
    /// paths, queries or fragments, invalid buckets, URI-shaped object keys,
    /// controls, and values beyond their byte budgets.
    pub fn new(
        endpoint_origin: &str,
        bucket: &str,
        object_key: &str,
    ) -> Result<Self, ValidationError> {
        let endpoint_origin = validate_endpoint(endpoint_origin)?;
        let bucket =
            SensitiveString::identifier(bucket, EvidenceField::S3Bucket, MAX_S3_BUCKET_BYTES)?;
        let object_key = SensitiveString::bounded(
            object_key,
            EvidenceField::S3ObjectKey,
            MAX_S3_OBJECT_KEY_BYTES,
        )?;
        if contains_uri_scheme(object_key.as_str()) {
            return Err(ValidationError::UriValueForbidden {
                field: EvidenceField::S3ObjectKey,
            });
        }
        Ok(Self {
            endpoint_origin,
            bucket,
            object_key,
        })
    }

    #[must_use]
    pub fn endpoint_origin(&self) -> &str {
        self.endpoint_origin.as_str()
    }

    #[must_use]
    pub fn bucket(&self) -> &str {
        self.bucket.as_str()
    }

    #[must_use]
    pub fn object_key(&self) -> &str {
        self.object_key.as_str()
    }
}

impl Debug for S3CompatibleLocator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("S3CompatibleLocator")
            .field("endpoint_origin", &self.endpoint_origin)
            .field("bucket", &self.bucket)
            .field("object_key", &self.object_key)
            .finish()
    }
}

fn validate_relative_path(path: &str) -> Result<(), ValidationError> {
    if path.starts_with('/') || path.contains('\\') || contains_uri_scheme(path) {
        return Err(if contains_uri_scheme(path) {
            ValidationError::UriValueForbidden {
                field: EvidenceField::LocalRelativePath,
            }
        } else {
            ValidationError::InvalidLocalPath
        });
    }
    if path
        .split('/')
        .any(|part| part.is_empty() || matches!(part, "." | ".."))
    {
        return Err(ValidationError::InvalidLocalPath);
    }
    Ok(())
}

fn validate_endpoint(endpoint: &str) -> Result<SensitiveString, ValidationError> {
    SensitiveString::bounded(endpoint, EvidenceField::S3Endpoint, MAX_S3_ENDPOINT_BYTES)?;
    let uri = endpoint
        .parse::<Uri>()
        .map_err(|_| ValidationError::InvalidEndpoint)?;
    if !matches!(uri.scheme_str(), Some("http" | "https"))
        || uri.authority().is_none()
        || uri.host().is_none_or(str::is_empty)
    {
        return Err(ValidationError::InvalidEndpoint);
    }
    let authority = uri
        .authority()
        .expect("validated endpoint has an authority")
        .as_str();
    if authority.contains('@') || authority.contains('%') {
        return Err(ValidationError::EndpointCredentialsForbidden);
    }
    if uri.query().is_some() || endpoint.contains('#') {
        return Err(ValidationError::EndpointQueryForbidden);
    }
    if !matches!(uri.path(), "" | "/") {
        return Err(ValidationError::EndpointPathForbidden);
    }
    let scheme = uri.scheme_str().expect("validated endpoint has a scheme");
    SensitiveString::bounded(
        &format!("{scheme}://{authority}"),
        EvidenceField::S3Endpoint,
        MAX_S3_ENDPOINT_BYTES,
    )
}

fn contains_uri_scheme(value: &str) -> bool {
    value.contains("://")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_SAFE_DIAGNOSTIC_BYTES;

    #[test]
    fn local_paths_are_bounded_traversal_safe_and_redacted() {
        let root = "private-camera-root";
        let path = "alice/home/camera-password=secret/session.mcap";
        let locator = LocalLocator::new(root, path).unwrap();
        let rendered = format!("{locator:?}");
        assert!(!rendered.contains(root));
        assert!(!rendered.contains(path));
        assert!(!rendered.contains("secret"));
        assert!(rendered.len() <= MAX_SAFE_DIAGNOSTIC_BYTES);

        for hostile in [
            "/absolute/evidence.mcap",
            "../escape.mcap",
            "safe/../../escape.mcap",
            "safe//empty.mcap",
            "safe/./dot.mcap",
            "C:\\secret\\evidence.mcap",
            "file://user:password@host/private.mcap?token=secret",
        ] {
            let error = LocalLocator::new(root, hostile).unwrap_err();
            let diagnostics = format!("{error:?} {error}");
            assert!(!diagnostics.contains(hostile));
            assert!(!diagnostics.contains("password"));
            assert!(!diagnostics.contains("token=secret"));
            assert!(format!("{error:?}").len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
            assert!(format!("{error}").len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
        }
    }

    #[test]
    fn s3_locator_never_persists_presigned_or_credential_uri() {
        let endpoint = "https://objects.private.example:9443";
        let bucket = "patient-evidence";
        let key = "person/alice/camera.mcap?literal-key-component";
        let locator = S3CompatibleLocator::new(endpoint, bucket, key).unwrap();
        assert_eq!(locator.endpoint_origin(), endpoint);
        assert_eq!(locator.bucket(), bucket);
        assert_eq!(locator.object_key(), key);

        let rendered = format!("{locator:?}");
        for secret in [endpoint, bucket, key, "alice", "literal-key-component"] {
            assert!(!rendered.contains(secret));
        }
        assert!(rendered.len() <= MAX_SAFE_DIAGNOSTIC_BYTES);

        for hostile_endpoint in [
            "https://access:secret@objects.example",
            "https://objects.example/private/path",
            "https://objects.example?X-Amz-Credential=private&X-Amz-Signature=secret",
            "https://objects.example/#token=secret",
            "s3://access:secret@objects.example/bucket/key?signature=secret",
        ] {
            let error =
                S3CompatibleLocator::new(hostile_endpoint, bucket, "safe.mcap").unwrap_err();
            let diagnostics = format!("{error:?} {error}");
            assert!(!diagnostics.contains(hostile_endpoint));
            assert!(!diagnostics.contains("access"));
            assert!(!diagnostics.contains("signature=secret"));
            assert!(format!("{error:?}").len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
            assert!(format!("{error}").len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
        }

        let presigned_as_key =
            "https://objects.example/bucket/key?X-Amz-Credential=private&X-Amz-Signature=secret";
        let error = S3CompatibleLocator::new(endpoint, bucket, presigned_as_key).unwrap_err();
        let diagnostics = format!("{error:?} {error}");
        assert!(!diagnostics.contains(presigned_as_key));
        assert!(!diagnostics.contains("private"));
        assert!(!diagnostics.contains("secret"));
    }

    #[test]
    fn locator_limits_accept_boundary_and_reject_next_byte() {
        let root = "r".repeat(MAX_LOCAL_ROOT_ID_BYTES);
        assert!(LocalLocator::new(&root, "evidence.mcap").is_ok());
        assert!(matches!(
            LocalLocator::new(&format!("{root}r"), "evidence.mcap"),
            Err(ValidationError::TooLong {
                field: EvidenceField::LocalRootId,
                ..
            })
        ));

        let path = "a".repeat(MAX_LOCAL_RELATIVE_PATH_BYTES);
        assert!(LocalLocator::new("root", &path).is_ok());
        assert!(matches!(
            LocalLocator::new("root", &format!("{path}a")),
            Err(ValidationError::TooLong {
                field: EvidenceField::LocalRelativePath,
                ..
            })
        ));

        let key = "k".repeat(MAX_S3_OBJECT_KEY_BYTES);
        assert!(S3CompatibleLocator::new("http://127.0.0.1:9000", "bucket", &key).is_ok());
        assert!(matches!(
            S3CompatibleLocator::new("http://127.0.0.1:9000", "bucket", &format!("{key}k")),
            Err(ValidationError::TooLong {
                field: EvidenceField::S3ObjectKey,
                ..
            })
        ));

        let bucket = "b".repeat(MAX_S3_BUCKET_BYTES);
        assert!(S3CompatibleLocator::new("https://objects.example", &bucket, "key").is_ok());
        assert!(matches!(
            S3CompatibleLocator::new("https://objects.example", &format!("{bucket}b"), "key",),
            Err(ValidationError::TooLong {
                field: EvidenceField::S3Bucket,
                ..
            })
        ));

        let long_endpoint = format!("https://{}", "e".repeat(MAX_S3_ENDPOINT_BYTES));
        assert!(matches!(
            S3CompatibleLocator::new(&long_endpoint, "bucket", "key"),
            Err(ValidationError::TooLong {
                field: EvidenceField::S3Endpoint,
                ..
            })
        ));
    }
}
