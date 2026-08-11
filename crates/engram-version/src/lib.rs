//! Build and protocol identity shared by Engram binaries and health endpoints.

use std::error::Error;
use std::fmt::{Display, Formatter, Write as _};

use semver::Version;

const MAX_TIMESTAMP: u64 = 253_402_300_799;
const MAX_PROTOCOL_VERSION_BYTES: usize = 128;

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
    MalformedVersion {
        received: String,
    },
    IncompatibleMajor {
        received: String,
        supported_major: u64,
    },
}

impl ProtocolCompatibilityError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::MalformedVersion { .. } => "ENGRAM_PROTOCOL_VERSION_INVALID",
            Self::IncompatibleMajor { .. } => "ENGRAM_PROTOCOL_VERSION_MISMATCH",
        }
    }
}

impl Display for ProtocolCompatibilityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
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
        assert_eq!(info.emp_supported_versions, vec![info.emp_version]);
        assert_eq!(
            Version::parse(info.emp_version).unwrap().major,
            info.emp_compatible_major
        );
        assert_eq!(info.emp_stability, "DRAFT_NOT_RELEASED");
        assert_eq!(info.database_schema_version, 16);
        assert!(info.model_versions.is_empty());
        assert!(info.policy_versions.is_empty());
    }

    #[test]
    fn same_major_versions_are_accepted() {
        assert!(ensure_protocol_compatible("1.999.0").is_ok());
        assert!(ensure_protocol_compatible("1.0.0-draft.999+peer").is_ok());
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
