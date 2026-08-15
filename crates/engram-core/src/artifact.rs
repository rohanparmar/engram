//! Shared bounded validation for Draft artifact-version assertions.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{Display, Formatter};

use crate::proto::ArtifactVersion;

const MAX_ARTIFACT_VERSIONS: usize = 256;
const MAX_TOKEN_BYTES: usize = 256;

/// A value-free failure at an artifact-version collection boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ArtifactVersionError {
    /// The collection exceeds the bounded Draft profile.
    TooManyItems,
    /// A required artifact name or version is malformed.
    InvalidToken,
    /// A content hash is not exactly 32 bytes.
    InvalidDigest,
    /// One artifact name appears more than once.
    DuplicateName,
}

impl Display for ArtifactVersionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::TooManyItems => "artifact-version collection exceeds its bound",
            Self::InvalidToken => "artifact version contains an invalid token",
            Self::InvalidDigest => "artifact version contains an invalid digest",
            Self::DuplicateName => "artifact-version collection repeats a name",
        })
    }
}

impl Error for ArtifactVersionError {}

/// Validates one bounded collection of uniquely named artifact versions.
///
/// # Errors
///
/// Rejects more than 256 entries, duplicate names, empty or oversized
/// non-visible ASCII tokens, and content hashes that are not exactly 32 bytes.
pub fn validate_artifact_versions(
    versions: &[ArtifactVersion],
) -> Result<(), ArtifactVersionError> {
    if versions.len() > MAX_ARTIFACT_VERSIONS {
        return Err(ArtifactVersionError::TooManyItems);
    }

    let mut names = BTreeSet::new();
    for artifact in versions {
        validate_token(&artifact.name)?;
        validate_token(&artifact.version)?;
        if artifact.content_hash.len() != 32 {
            return Err(ArtifactVersionError::InvalidDigest);
        }
        if !names.insert(artifact.name.as_str()) {
            return Err(ArtifactVersionError::DuplicateName);
        }
    }
    Ok(())
}

/// Validates and returns an artifact-version collection in canonical name order.
///
/// # Errors
///
/// Returns [`ArtifactVersionError`] for the same invalid inputs as
/// [`validate_artifact_versions`]. Input order is not authoritative.
pub fn canonicalize_artifact_versions(
    mut versions: Vec<ArtifactVersion>,
) -> Result<Vec<ArtifactVersion>, ArtifactVersionError> {
    validate_artifact_versions(&versions)?;
    versions.sort_unstable_by(|left, right| left.name.cmp(&right.name));
    Ok(versions)
}

fn validate_token(value: &str) -> Result<(), ArtifactVersionError> {
    if value.is_empty()
        || value.len() > MAX_TOKEN_BYTES
        || !value.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    {
        Err(ArtifactVersionError::InvalidToken)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(name: &str, digest_byte: u8) -> ArtifactVersion {
        ArtifactVersion {
            name: name.to_owned(),
            version: "1.0.0-draft.1".to_owned(),
            content_hash: vec![digest_byte; 32],
        }
    }

    #[test]
    fn valid_input_is_canonicalized_by_name() {
        let canonical = canonicalize_artifact_versions(vec![
            artifact("schema/zeta", 2),
            artifact("model/alpha", 1),
        ])
        .unwrap();

        assert_eq!(
            canonical
                .iter()
                .map(|value| value.name.as_str())
                .collect::<Vec<_>>(),
            ["model/alpha", "schema/zeta"]
        );
    }

    #[test]
    fn maximum_collection_and_token_bounds_are_inclusive() {
        let maximum = (0..MAX_ARTIFACT_VERSIONS)
            .map(|index| artifact(&format!("model/{index:03}"), 1))
            .collect::<Vec<_>>();
        assert_eq!(validate_artifact_versions(&maximum), Ok(()));

        let maximum_token = "a".repeat(MAX_TOKEN_BYTES);
        let mut maximum_version = artifact(&maximum_token, 1);
        maximum_version.version = maximum_token;
        assert_eq!(validate_artifact_versions(&[maximum_version]), Ok(()));
    }

    #[test]
    fn token_boundaries_fail_closed() {
        for (name, version) in [
            (String::new(), "1".to_owned()),
            ("model/alpha".to_owned(), String::new()),
            ("a".repeat(MAX_TOKEN_BYTES + 1), "1".to_owned()),
            ("model/alpha".to_owned(), "v".repeat(MAX_TOKEN_BYTES + 1)),
            ("model/alpha".to_owned(), "1.0.0 draft".to_owned()),
            ("model/alpha".to_owned(), "1.0.0-é".to_owned()),
        ] {
            let mut invalid = artifact(&name, 1);
            invalid.version = version;
            assert_eq!(
                validate_artifact_versions(&[invalid]),
                Err(ArtifactVersionError::InvalidToken)
            );
        }
    }

    #[test]
    fn exclusive_collection_and_digest_bounds_fail_closed() {
        let too_many = (0..=MAX_ARTIFACT_VERSIONS)
            .map(|index| artifact(&format!("model/{index:03}"), 1))
            .collect::<Vec<_>>();
        assert_eq!(
            validate_artifact_versions(&too_many),
            Err(ArtifactVersionError::TooManyItems)
        );

        for digest_length in [31, 33] {
            let mut invalid = artifact("model/alpha", 1);
            invalid.content_hash = vec![1; digest_length];
            assert_eq!(
                validate_artifact_versions(&[invalid]),
                Err(ArtifactVersionError::InvalidDigest)
            );
        }
    }

    #[test]
    fn malformed_or_duplicate_assertions_fail_closed() {
        let duplicate = artifact("model/alpha", 2);
        assert_eq!(
            validate_artifact_versions(&[artifact("model/alpha", 1), duplicate]),
            Err(ArtifactVersionError::DuplicateName)
        );

        assert_eq!(
            validate_artifact_versions(&[artifact("model alpha", 1)]),
            Err(ArtifactVersionError::InvalidToken)
        );
    }
}
