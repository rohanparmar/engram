use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

/// Maximum bytes emitted by one error or custom debug representation.
pub const MAX_SAFE_DIAGNOSTIC_BYTES: usize = 256;

pub(crate) const MAX_LOCAL_ROOT_ID_BYTES: usize = 128;
pub(crate) const MAX_LOCAL_RELATIVE_PATH_BYTES: usize = 4_096;
pub(crate) const MAX_S3_ENDPOINT_BYTES: usize = 512;
pub(crate) const MAX_S3_BUCKET_BYTES: usize = 255;
pub(crate) const MAX_S3_OBJECT_KEY_BYTES: usize = 1_024;
pub(crate) const MAX_CHANNEL_TOPIC_BYTES: usize = 4_096;
pub(crate) const MAX_MESSAGE_ENCODING_BYTES: usize = 128;
pub(crate) const MAX_AUTHORIZATION_ID_BYTES: usize = 128;
pub(crate) const MAX_DESTINATION_ID_BYTES: usize = 128;

/// A bounded field name safe to include in diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceField {
    LocalRootId,
    LocalRelativePath,
    S3Endpoint,
    S3Bucket,
    S3ObjectKey,
    ChannelTopic,
    MessageEncoding,
    AuthorizationId,
    OffSiteDestination,
}

impl Display for EvidenceField {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::LocalRootId => "local_root_id",
            Self::LocalRelativePath => "local_relative_path",
            Self::S3Endpoint => "s3_endpoint",
            Self::S3Bucket => "s3_bucket",
            Self::S3ObjectKey => "s3_object_key",
            Self::ChannelTopic => "channel_topic",
            Self::MessageEncoding => "message_encoding",
            Self::AuthorizationId => "authorization_id",
            Self::OffSiteDestination => "off_site_destination",
        })
    }
}

/// Input validation failure that never retains the rejected value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationError {
    Empty {
        field: EvidenceField,
    },
    TooLong {
        field: EvidenceField,
        maximum_bytes: usize,
        actual_bytes: usize,
    },
    InvalidCharacters {
        field: EvidenceField,
    },
    InvalidLocalPath,
    InvalidEndpoint,
    EndpointCredentialsForbidden,
    EndpointQueryForbidden,
    EndpointPathForbidden,
    UriValueForbidden {
        field: EvidenceField,
    },
}

impl Display for ValidationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty { field } => write!(formatter, "{field} must not be empty"),
            Self::TooLong {
                field,
                maximum_bytes,
                actual_bytes,
            } => write!(
                formatter,
                "{field} is {actual_bytes} bytes; maximum is {maximum_bytes}"
            ),
            Self::InvalidCharacters { field } => {
                write!(formatter, "{field} contains forbidden characters")
            }
            Self::InvalidLocalPath => formatter.write_str(
                "local_relative_path must contain only normal slash-separated components",
            ),
            Self::InvalidEndpoint => formatter
                .write_str("s3_endpoint must be an absolute http(s) origin with an authority"),
            Self::EndpointCredentialsForbidden => {
                formatter.write_str("s3_endpoint must not contain user information")
            }
            Self::EndpointQueryForbidden => {
                formatter.write_str("s3_endpoint must not contain a query or fragment")
            }
            Self::EndpointPathForbidden => {
                formatter.write_str("s3_endpoint must not contain a path")
            }
            Self::UriValueForbidden { field } => {
                write!(formatter, "{field} must not contain a URI")
            }
        }
    }
}

impl Error for ValidationError {}

#[derive(Clone, Eq, Hash, PartialEq)]
pub(crate) struct SensitiveString(String);

impl SensitiveString {
    pub(crate) fn bounded(
        value: &str,
        field: EvidenceField,
        maximum_bytes: usize,
    ) -> Result<Self, ValidationError> {
        if value.is_empty() {
            return Err(ValidationError::Empty { field });
        }
        if value.len() > maximum_bytes {
            return Err(ValidationError::TooLong {
                field,
                maximum_bytes,
                actual_bytes: value.len(),
            });
        }
        if value.chars().any(char::is_control) {
            return Err(ValidationError::InvalidCharacters { field });
        }
        Ok(Self(value.to_owned()))
    }

    pub(crate) fn identifier(
        value: &str,
        field: EvidenceField,
        maximum_bytes: usize,
    ) -> Result<Self, ValidationError> {
        let value = Self::bounded(value, field, maximum_bytes)?;
        if !value
            .0
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(ValidationError::InvalidCharacters { field });
        }
        Ok(value)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn byte_len(&self) -> usize {
        self.0.len()
    }
}

impl Debug for SensitiveString {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RedactedString")
            .field("bytes", &self.byte_len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_discard_values_and_remain_bounded() {
        let secret = "credential=do-not-log";
        let error = SensitiveString::bounded(
            &secret.repeat(MAX_LOCAL_ROOT_ID_BYTES),
            EvidenceField::LocalRootId,
            MAX_LOCAL_ROOT_ID_BYTES,
        )
        .unwrap_err();
        for rendered in [format!("{error}"), format!("{error:?}")] {
            assert!(!rendered.contains(secret));
            assert!(rendered.len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
        }
    }
}
