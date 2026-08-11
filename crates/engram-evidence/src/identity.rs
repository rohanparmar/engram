use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use sha2::{Digest, Sha256};

/// Exact SHA-256 identity of immutable evidence bytes.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct ContentSha256([u8; 32]);

impl ContentSha256 {
    /// Hash the complete content using SHA-256.
    #[must_use]
    pub fn digest(content: impl AsRef<[u8]>) -> Self {
        Self(Sha256::digest(content).into())
    }

    /// Construct an identity from an exact 32-byte digest.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Parse a digest without truncation or padding.
    ///
    /// # Errors
    ///
    /// Returns [`HashError::InvalidLength`] unless `bytes` contains exactly 32
    /// bytes.
    pub fn try_from_slice(bytes: &[u8]) -> Result<Self, HashError> {
        let digest: [u8; 32] = bytes.try_into().map_err(|_| HashError::InvalidLength {
            actual: bytes.len(),
        })?;
        Ok(Self(digest))
    }

    /// Return the exact digest bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Verify complete content against this identity.
    ///
    /// # Errors
    ///
    /// Returns [`HashError::Mismatch`] when the recomputed digest differs.
    pub fn verify(&self, content: impl AsRef<[u8]>) -> Result<(), HashError> {
        let actual = Self::digest(content);
        if actual == *self {
            Ok(())
        } else {
            Err(HashError::Mismatch {
                expected: *self,
                actual,
            })
        }
    }
}

impl Debug for ContentSha256 {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("ContentSha256([REDACTED])")
    }
}

/// SHA-256 identity validation failure.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum HashError {
    InvalidLength {
        actual: usize,
    },
    Mismatch {
        expected: ContentSha256,
        actual: ContentSha256,
    },
}

impl Debug for HashError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { actual } => formatter
                .debug_struct("InvalidLength")
                .field("expected", &32)
                .field("actual", actual)
                .finish(),
            Self::Mismatch { .. } => formatter.write_str("HashMismatch([REDACTED])"),
        }
    }
}

impl Display for HashError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLength { actual } => {
                write!(
                    formatter,
                    "SHA-256 identity requires 32 bytes; received {actual}"
                )
            }
            Self::Mismatch { .. } => formatter.write_str("evidence SHA-256 mismatch"),
        }
    }
}

impl Error for HashError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_SAFE_DIAGNOSTIC_BYTES;

    #[test]
    fn known_sha256_vector_and_mismatch_are_exact() {
        let expected = ContentSha256::from_bytes([
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
            0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
            0xf2, 0x00, 0x15, 0xad,
        ]);
        assert_eq!(ContentSha256::digest(b"abc"), expected);
        assert_eq!(expected.verify(b"abc"), Ok(()));

        let error = expected.verify(b"abd").unwrap_err();
        assert!(matches!(error, HashError::Mismatch { .. }));
        assert!(!format!("{error:?}").contains("ba7816"));
        assert!(format!("{error:?}").len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
    }

    #[test]
    fn digest_length_is_never_coerced() {
        for length in [0, 1, 31, 33, 64, 4_096] {
            let bytes = vec![0x5a; length];
            assert_eq!(
                ContentSha256::try_from_slice(&bytes),
                Err(HashError::InvalidLength { actual: length })
            );
        }
        assert!(ContentSha256::try_from_slice(&[0; 32]).is_ok());
    }
}
