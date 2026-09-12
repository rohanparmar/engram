//! Build and protocol identity shared by Engram binaries and health endpoints.

use std::error::Error;
use std::fmt::{Display, Formatter, Write as _};

use semver::Version;

const MAX_TIMESTAMP: u64 = 253_402_300_799;
const MAX_PROTOCOL_VERSION_BYTES: usize = 128;
const MAX_PROTOCOL_VERSION_OFFERS: usize = 32;

/// Exact unreleased EMP Sync version that authorizes runtime observations.
pub const SYNC_RUNTIME_OBSERVATION_PROTOCOL_VERSION: &str = "1.0.0-draft.2";

/// Exact unreleased EMP Sync version that authorizes the audited operator
/// Pause Evidence control path.
pub const SYNC_OPERATOR_PAUSE_PROTOCOL_VERSION: &str = "1.0.0-draft.2";

/// Returns whether one exact negotiated version authorizes runtime heartbeat
/// and Goodbye semantics. Same-major compatibility is deliberately
/// insufficient for an additive writer effect.
#[must_use]
pub fn sync_runtime_observations_enabled(selected_version: &str) -> bool {
    selected_version == SYNC_RUNTIME_OBSERVATION_PROTOCOL_VERSION
}

/// Returns whether one exact negotiated version authorizes the audited
/// operator Pause Evidence control path. Same-major compatibility is not
/// feature authority.
#[must_use]
pub fn sync_operator_pause_enabled(selected_version: &str) -> bool {
    selected_version == SYNC_OPERATOR_PAUSE_PROTOCOL_VERSION
}

/// Exact metadata for one Engram build.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuildInfo {
    pub metadata_schema_version: u32,
    pub release_version: &'static str,
    pub build_version: String,
    pub git_sha: &'static str,
    pub git_dirty: bool,
    pub build_timestamp: String,
    pub build_timestamp_unix_seconds: u64,
    pub emp_version: &'static str,
    pub emp_supported_versions: Vec<&'static str>,
    pub emp_compatible_major: u64,
    pub emp_stability: &'static str,
    pub database_schema_version: u64,
    pub model_versions: Vec<&'static str>,
    pub policy_versions: Vec<&'static str>,
}

impl BuildInfo {
    /// Return the build metadata embedded by `build.rs`.
    ///
    /// # Panics
    ///
    /// Panics only if the crate's own build script emitted an invalid numeric
    /// field. `build.rs` validates those values before compilation.
    #[must_use]
    pub fn current() -> Self {
        let git_dirty = env!("ENGRAM_GIT_DIRTY") == "1";
        let timestamp = env!("ENGRAM_BUILD_TIMESTAMP")
            .parse::<u64>()
            .expect("build.rs emits a validated Unix timestamp");
        let git_sha = env!("ENGRAM_GIT_SHA");
        Self {
            metadata_schema_version: env!("ENGRAM_VERSION_METADATA_SCHEMA")
                .parse::<u32>()
                .expect("build.rs emits a validated metadata schema version"),
            release_version: env!("ENGRAM_RELEASE_VERSION"),
            build_version: build_version(env!("ENGRAM_RELEASE_VERSION"), git_sha, git_dirty),
            git_sha,
            git_dirty,
            build_timestamp: unix_seconds_to_rfc3339(timestamp),
            build_timestamp_unix_seconds: timestamp,
            emp_version: env!("ENGRAM_EMP_VERSION"),
            emp_supported_versions: split_versions(env!("ENGRAM_EMP_SUPPORTED")),
            emp_compatible_major: env!("ENGRAM_EMP_COMPATIBLE_MAJOR")
                .parse::<u64>()
                .expect("build.rs emits a validated EMP major"),
            emp_stability: env!("ENGRAM_EMP_STABILITY"),
            database_schema_version: env!("ENGRAM_DATABASE_SCHEMA_VERSION")
                .parse::<u64>()
                .expect("build.rs emits a validated database schema version"),
            model_versions: split_versions(env!("ENGRAM_MODEL_VERSIONS")),
            policy_versions: split_versions(env!("ENGRAM_POLICY_VERSIONS")),
        }
    }

    /// Serialize the stable CLI contract without requiring a JSON runtime.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut output = String::new();
        output.push('{');
        write!(
            output,
            "\"metadata_schema_version\":{},",
            self.metadata_schema_version
        )
        .expect("writing to String cannot fail");
        write_json_field(&mut output, "release_version", self.release_version);
        output.push(',');
        write_json_field(&mut output, "build_version", &self.build_version);
        output.push(',');
        write_json_field(&mut output, "git_sha", self.git_sha);
        write!(output, ",\"git_dirty\":{},", self.git_dirty)
            .expect("writing to String cannot fail");
        write_json_field(&mut output, "build_timestamp", &self.build_timestamp);
        write!(
            output,
            ",\"build_timestamp_unix_seconds\":{},\"emp\":{{",
            self.build_timestamp_unix_seconds
        )
        .expect("writing to String cannot fail");
        write_json_field(&mut output, "current", self.emp_version);
        output.push_str(",\"supported\":");
        write_json_array(&mut output, &self.emp_supported_versions);
        write!(
            output,
            ",\"compatible_major\":{},",
            self.emp_compatible_major
        )
        .expect("writing to String cannot fail");
        write_json_field(&mut output, "stability", self.emp_stability);
        write!(
            output,
            "}},\"database_schema_version\":{},\"model_versions\":",
            self.database_schema_version
        )
        .expect("writing to String cannot fail");
        write_json_array(&mut output, &self.model_versions);
        output.push_str(",\"policy_versions\":");
        write_json_array(&mut output, &self.policy_versions);
        output.push('}');
        output
    }
}

/// A protocol version was malformed or belongs to an incompatible major.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProtocolCompatibilityError {
    EmptyVersionOffer,
    MalformedVersion {
        received: String,
    },
    IncompatibleMajor {
        received: String,
        supported_major: u64,
    },
    NoMutuallySupportedVersion {
        supported_major: u64,
    },
    TooManyOfferedVersions {
        received: usize,
        maximum: usize,
    },
    DuplicateOfferedVersion {
        received: String,
    },
    BuildMetadataNotAllowed {
        received: String,
    },
}

impl ProtocolCompatibilityError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::EmptyVersionOffer
            | Self::MalformedVersion { .. }
            | Self::TooManyOfferedVersions { .. }
            | Self::DuplicateOfferedVersion { .. }
            | Self::BuildMetadataNotAllowed { .. } => "ENGRAM_PROTOCOL_VERSION_INVALID",
            Self::IncompatibleMajor { .. } | Self::NoMutuallySupportedVersion { .. } => {
                "ENGRAM_PROTOCOL_VERSION_MISMATCH"
            }
        }
    }

    /// Return the allocated EMP `EngramErrorCode` value name for a `SyncError`.
    #[must_use]
    pub const fn engram_error_code_name(&self) -> &'static str {
        match self {
            Self::IncompatibleMajor { .. } | Self::NoMutuallySupportedVersion { .. } => {
                "ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH"
            }
            Self::EmptyVersionOffer
            | Self::MalformedVersion { .. }
            | Self::TooManyOfferedVersions { .. }
            | Self::DuplicateOfferedVersion { .. }
            | Self::BuildMetadataNotAllowed { .. } => "ENGRAM_ERROR_CODE_INVALID_ARGUMENT",
        }
    }
}

impl Display for ProtocolCompatibilityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyVersionOffer => write!(
                formatter,
                "{}: both protocol version offer sets must contain at least one value",
                self.code()
            ),
            Self::MalformedVersion { received } => {
                write!(formatter, "{}: invalid SemVer {received:?}", self.code())
            }
            Self::IncompatibleMajor {
                received,
                supported_major,
            } => write!(
                formatter,
                "{}: protocol {received} has incompatible major; this build accepts major {supported_major}",
                self.code()
            ),
            Self::NoMutuallySupportedVersion { supported_major } => write!(
                formatter,
                "{}: no exact mutually supported protocol version in major {supported_major}",
                self.code()
            ),
            Self::TooManyOfferedVersions { received, maximum } => write!(
                formatter,
                "{}: protocol offer count {received} exceeds maximum {maximum}",
                self.code()
            ),
            Self::DuplicateOfferedVersion { received } => write!(
                formatter,
                "{}: duplicate protocol version offer {received:?}",
                self.code()
            ),
            Self::BuildMetadataNotAllowed { received } => write!(
                formatter,
                "{}: protocol negotiation forbids SemVer build metadata in {received:?}",
                self.code()
            ),
        }
    }
}

impl Error for ProtocolCompatibilityError {}

/// Reject malformed versions and protocol majors this build cannot interpret.
///
/// # Errors
///
/// Returns [`ProtocolCompatibilityError::MalformedVersion`] for non-SemVer
/// input or [`ProtocolCompatibilityError::IncompatibleMajor`] when the peer
/// major differs from the configured EMP compatibility major.
pub fn ensure_protocol_compatible(peer: &str) -> Result<Version, ProtocolCompatibilityError> {
    if peer.is_empty() || peer.len() > MAX_PROTOCOL_VERSION_BYTES || !peer.is_ascii() {
        return Err(ProtocolCompatibilityError::MalformedVersion {
            received: bounded_diagnostic(peer),
        });
    }
    let parsed =
        Version::parse(peer).map_err(|_| ProtocolCompatibilityError::MalformedVersion {
            received: bounded_diagnostic(peer),
        })?;
    let supported_major = BuildInfo::current().emp_compatible_major;
    if parsed.major != supported_major {
        return Err(ProtocolCompatibilityError::IncompatibleMajor {
            received: peer.to_owned(),
            supported_major,
        });
    }
    Ok(parsed)
}

/// Select the highest exact version both peers advertise within one compatible
/// major. Same-major versions that are not explicitly advertised locally are
/// not selected.
///
/// # Errors
///
/// Returns a typed invalid-version error for empty, malformed, or unbounded offers and
/// a version-mismatch error when the two bounded sets have no exact member in
/// common.
pub fn select_protocol_version(
    local_supported: &[&str],
    peer_supported: &[&str],
    compatible_major: u64,
) -> Result<Version, ProtocolCompatibilityError> {
    if local_supported.is_empty() || peer_supported.is_empty() {
        return Err(ProtocolCompatibilityError::EmptyVersionOffer);
    }
    if local_supported.len() > MAX_PROTOCOL_VERSION_OFFERS
        || peer_supported.len() > MAX_PROTOCOL_VERSION_OFFERS
    {
        return Err(ProtocolCompatibilityError::TooManyOfferedVersions {
            received: local_supported.len().max(peer_supported.len()),
            maximum: MAX_PROTOCOL_VERSION_OFFERS,
        });
    }

    let mut local_versions = Vec::with_capacity(local_supported.len());
    for local in local_supported {
        let parsed = parse_protocol_version(local)?;
        reject_protocol_build_metadata(local, &parsed)?;
        if local_versions.iter().any(|(value, _)| value == local) {
            return Err(ProtocolCompatibilityError::DuplicateOfferedVersion {
                received: (*local).to_owned(),
            });
        }
        local_versions.push((*local, parsed));
    }

    let mut seen_peer = Vec::with_capacity(peer_supported.len());
    let mut selected: Option<Version> = None;
    for peer in peer_supported {
        let parsed = parse_protocol_version(peer)?;
        reject_protocol_build_metadata(peer, &parsed)?;
        if seen_peer.contains(peer) {
            return Err(ProtocolCompatibilityError::DuplicateOfferedVersion {
                received: (*peer).to_owned(),
            });
        }
        seen_peer.push(*peer);
        if parsed.major != compatible_major
            || !local_versions.iter().any(|(local, _)| local == peer)
        {
            continue;
        }
        if selected.as_ref().is_none_or(|current| parsed > *current) {
            selected = Some(parsed);
        }
    }
    selected.ok_or(ProtocolCompatibilityError::NoMutuallySupportedVersion {
        supported_major: compatible_major,
    })
}

/// Negotiate against the exact EMP versions embedded in this build.
///
/// # Errors
///
/// Returns [`ProtocolCompatibilityError`] when the peer offer is invalid,
/// unbounded, or has no exact intersection with this build.
pub fn negotiate_protocol_version(
    peer_supported: &[&str],
) -> Result<Version, ProtocolCompatibilityError> {
    let info = BuildInfo::current();
    select_protocol_version(
        &info.emp_supported_versions,
        peer_supported,
        info.emp_compatible_major,
    )
}

fn parse_protocol_version(peer: &str) -> Result<Version, ProtocolCompatibilityError> {
    if peer.is_empty() || peer.len() > MAX_PROTOCOL_VERSION_BYTES || !peer.is_ascii() {
        return Err(ProtocolCompatibilityError::MalformedVersion {
            received: bounded_diagnostic(peer),
        });
    }
    Version::parse(peer).map_err(|_| ProtocolCompatibilityError::MalformedVersion {
        received: bounded_diagnostic(peer),
    })
}

fn reject_protocol_build_metadata(
    value: &str,
    parsed: &Version,
) -> Result<(), ProtocolCompatibilityError> {
    if parsed.build.is_empty() {
        Ok(())
    } else {
        Err(ProtocolCompatibilityError::BuildMetadataNotAllowed {
            received: value.to_owned(),
        })
    }
}

fn bounded_diagnostic(value: &str) -> String {
    const MAX_DIAGNOSTIC_CHARACTERS: usize = 80;
    let mut characters = value.chars();
    let mut bounded: String = characters
        .by_ref()
        .take(MAX_DIAGNOSTIC_CHARACTERS)
        .collect();
    if characters.next().is_some() {
        bounded.push('…');
    }
    bounded
}

fn split_versions(value: &'static str) -> Vec<&'static str> {
    if value.is_empty() {
        Vec::new()
    } else {
        value.split(',').collect()
    }
}

fn build_version(release: &str, git_sha: &str, dirty: bool) -> String {
    let mut version = format!("{release}+g{}", &git_sha[..12]);
    if dirty {
        version.push_str(".dirty");
    }
    version
}

fn write_json_string(output: &mut String, value: &str) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{08}' => output.push_str("\\b"),
            '\u{0c}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character.is_control() => {
                write!(output, "\\u{:04x}", u32::from(character))
                    .expect("writing to String cannot fail");
            }
            character => output.push(character),
        }
    }
    output.push('"');
}

fn write_json_field(output: &mut String, name: &str, value: &str) {
    write_json_string(output, name);
    output.push(':');
    write_json_string(output, value);
}

fn write_json_array(output: &mut String, values: &[&str]) {
    output.push('[');
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        write_json_string(output, value);
    }
    output.push(']');
}

fn unix_seconds_to_rfc3339(timestamp: u64) -> String {
    assert!(
        timestamp <= MAX_TIMESTAMP,
        "build timestamp exceeds year 9999"
    );
    let days = i64::try_from(timestamp / 86_400).expect("bounded timestamp fits i64");
    let seconds = timestamp % 86_400;
    let hour = seconds / 3_600;
    let minute = (seconds % 3_600) / 60;
    let second = seconds % 60;

    // Howard Hinnant's civil-from-days transform, shifted from the Unix epoch.
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_metadata_is_internally_consistent() {
        let info = BuildInfo::current();
        assert_eq!(
            Version::parse(info.release_version).unwrap().build.as_str(),
            ""
        );
        assert!(info.build_version.starts_with(info.release_version));
        assert!(info.build_version.contains(&info.git_sha[..12]));
        assert_eq!(
            info.build_version.strip_suffix(".dirty").is_some(),
            info.git_dirty
        );
        assert_eq!(
            info.emp_supported_versions,
            vec![info.emp_version, "1.0.0-draft.1"]
        );
        assert_eq!(
            Version::parse(info.emp_version).unwrap().major,
            info.emp_compatible_major
        );
        assert_eq!(info.emp_stability, "DRAFT_NOT_RELEASED");
        assert_eq!(info.database_schema_version, 41);
        assert!(info.model_versions.is_empty());
        assert!(info.policy_versions.is_empty());
    }

    #[test]
    fn same_major_versions_are_accepted() {
        assert!(ensure_protocol_compatible("1.999.0").is_ok());
        assert!(ensure_protocol_compatible("1.0.0-draft.999+peer").is_ok());
    }

    #[test]
    fn negotiation_selects_the_highest_exact_mutual_version() {
        let selected = select_protocol_version(
            &["1.0.0-draft.1", "1.1.0-draft.2", "1.2.0-draft.1"],
            &["1.0.0-draft.1", "1.1.0-draft.2", "2.0.0"],
            1,
        )
        .unwrap();
        assert_eq!(selected, Version::parse("1.1.0-draft.2").unwrap());
    }

    #[test]
    fn runtime_observations_require_the_exact_draft_version() {
        assert!(sync_runtime_observations_enabled("1.0.0-draft.2"));
        assert!(!sync_runtime_observations_enabled("1.0.0-draft.1"));
        assert!(!sync_runtime_observations_enabled("1.0.0"));
        assert!(!sync_runtime_observations_enabled("1.1.0-draft.2"));
    }

    #[test]
    fn operator_pause_requires_its_exact_draft_version() {
        assert!(sync_operator_pause_enabled("1.0.0-draft.2"));
        assert!(!sync_operator_pause_enabled("1.0.0-draft.1"));
        assert!(!sync_operator_pause_enabled("1.0.0"));
        assert!(!sync_operator_pause_enabled("1.1.0-draft.2"));
    }

    #[test]
    fn negotiation_is_exact_not_merely_same_major() {
        let error =
            select_protocol_version(&["1.0.0-draft.1"], &["1.999.0", "2.0.0"], 1).unwrap_err();
        assert_eq!(error.code(), "ENGRAM_PROTOCOL_VERSION_MISMATCH");
        assert!(matches!(
            error,
            ProtocolCompatibilityError::NoMutuallySupportedVersion { supported_major: 1 }
        ));
        assert_eq!(
            error.engram_error_code_name(),
            "ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH"
        );
    }

    #[test]
    fn negotiation_rejects_malformed_or_unbounded_offers() {
        for error in [
            select_protocol_version(&[], &["1.0.0"], 1).unwrap_err(),
            select_protocol_version(&["1.0.0"], &[], 1).unwrap_err(),
        ] {
            assert_eq!(error.code(), "ENGRAM_PROTOCOL_VERSION_INVALID");
            assert_eq!(
                error.engram_error_code_name(),
                "ENGRAM_ERROR_CODE_INVALID_ARGUMENT"
            );
            assert!(matches!(
                error,
                ProtocolCompatibilityError::EmptyVersionOffer
            ));
        }

        let malformed = select_protocol_version(&["1.0.0"], &["01.0.0"], 1).unwrap_err();
        assert_eq!(malformed.code(), "ENGRAM_PROTOCOL_VERSION_INVALID");
        assert_eq!(
            malformed.engram_error_code_name(),
            "ENGRAM_ERROR_CODE_INVALID_ARGUMENT"
        );

        let offers = vec!["1.0.0"; MAX_PROTOCOL_VERSION_OFFERS + 1];
        let unbounded = select_protocol_version(&["1.0.0"], &offers, 1).unwrap_err();
        assert_eq!(unbounded.code(), "ENGRAM_PROTOCOL_VERSION_INVALID");
        assert!(matches!(
            unbounded,
            ProtocolCompatibilityError::TooManyOfferedVersions { .. }
        ));

        let duplicate = select_protocol_version(&["1.0.0"], &["1.0.0", "1.0.0"], 1).unwrap_err();
        assert_eq!(duplicate.code(), "ENGRAM_PROTOCOL_VERSION_INVALID");
        assert!(matches!(
            duplicate,
            ProtocolCompatibilityError::DuplicateOfferedVersion { .. }
        ));

        let build_metadata = select_protocol_version(&["1.0.0"], &["1.0.0+peer"], 1).unwrap_err();
        assert_eq!(build_metadata.code(), "ENGRAM_PROTOCOL_VERSION_INVALID");
        assert!(matches!(
            build_metadata,
            ProtocolCompatibilityError::BuildMetadataNotAllowed { .. }
        ));

        let oversized_core =
            select_protocol_version(&["1.0.0"], &["18446744073709551616.0.0"], 1).unwrap_err();
        assert!(matches!(
            oversized_core,
            ProtocolCompatibilityError::MalformedVersion { .. }
        ));
    }

    #[test]
    fn current_build_negotiates_only_an_advertised_supported_version() {
        let info = BuildInfo::current();
        let selected = negotiate_protocol_version(&[info.emp_version]).unwrap();
        assert_eq!(selected, Version::parse(info.emp_version).unwrap());
        assert!(negotiate_protocol_version(&[]).is_err());
    }

    #[test]
    fn incompatible_major_has_a_typed_failure() {
        let error = ensure_protocol_compatible("2.0.0").unwrap_err();
        assert_eq!(error.code(), "ENGRAM_PROTOCOL_VERSION_MISMATCH");
        assert!(matches!(
            error,
            ProtocolCompatibilityError::IncompatibleMajor {
                supported_major: 1,
                ..
            }
        ));
    }

    #[test]
    fn malformed_protocol_version_has_a_typed_failure() {
        let error = ensure_protocol_compatible("01.0.0").unwrap_err();
        assert_eq!(error.code(), "ENGRAM_PROTOCOL_VERSION_INVALID");
    }

    #[test]
    fn oversized_protocol_diagnostic_is_bounded() {
        let error = ensure_protocol_compatible(&"x".repeat(10_000)).unwrap_err();
        assert_eq!(error.code(), "ENGRAM_PROTOCOL_VERSION_INVALID");
        assert!(error.to_string().len() < 160);
    }

    #[test]
    fn timestamp_conversion_handles_boundaries() {
        assert_eq!(unix_seconds_to_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(unix_seconds_to_rfc3339(951_827_696), "2000-02-29T12:34:56Z");
        assert_eq!(
            unix_seconds_to_rfc3339(MAX_TIMESTAMP),
            "9999-12-31T23:59:59Z"
        );
    }

    #[test]
    fn json_contract_contains_every_identity_boundary() {
        let json = BuildInfo::current().to_json();
        for key in [
            "\"release_version\"",
            "\"build_version\"",
            "\"git_sha\"",
            "\"git_dirty\"",
            "\"build_timestamp\"",
            "\"emp\"",
            "\"database_schema_version\"",
            "\"model_versions\"",
            "\"policy_versions\"",
        ] {
            assert!(json.contains(key), "missing JSON key {key}");
        }
    }
}
