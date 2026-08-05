use std::fmt;

use blake3::Hash;
use opentelemetry::{Array, KeyValue, StringValue, Value};

use crate::{MAX_ATTRIBUTE_BYTES, MAX_OBJECT_IDS};

const PSEUDONYM_PREFIX: &str = "b3k:v1:";

/// Typed failures for tenant-safe identity attributes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IdentityError {
    Empty(&'static str),
    TooLong(&'static str),
    TooManyObjects,
}

impl fmt::Display for IdentityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty(field) => write!(formatter, "{field} must not be empty"),
            Self::TooLong(field) => {
                write!(formatter, "{field} exceeds {MAX_ATTRIBUTE_BYTES} bytes")
            }
            Self::TooManyObjects => {
                write!(
                    formatter,
                    "object_ids exceeds the {MAX_OBJECT_IDS}-item limit"
                )
            }
        }
    }
}

impl std::error::Error for IdentityError {}

/// Pseudonymized application identity suitable for default telemetry.
///
/// The raw values are consumed during construction and are never retained.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SafeIdentity {
    site_id: String,
    robot_id: Option<String>,
    object_ids: Vec<String>,
}

impl SafeIdentity {
    /// Build a safe identity using a runtime-only, 32-byte keyed-BLAKE3 key.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError`] when an identity is empty, exceeds the byte
    /// budget, or contains too many object identifiers.
    pub fn new(
        key: &[u8; 32],
        site_id: &str,
        robot_id: Option<&str>,
        object_ids: &[&str],
    ) -> Result<Self, IdentityError> {
        validate_raw("site_id", site_id)?;
        if let Some(robot) = robot_id {
            validate_raw("robot_id", robot)?;
        }
        if object_ids.len() > MAX_OBJECT_IDS {
            return Err(IdentityError::TooManyObjects);
        }
        for object_id in object_ids {
            validate_raw("object_id", object_id)?;
        }

        Ok(Self {
            site_id: pseudonym(key, "site", site_id),
            robot_id: robot_id.map(|value| pseudonym(key, "robot", value)),
            object_ids: object_ids
                .iter()
                .map(|value| pseudonym(key, "object", value))
                .collect(),
        })
    }

    #[must_use]
    pub fn site_id(&self) -> &str {
        &self.site_id
    }

    #[must_use]
    pub fn robot_id(&self) -> Option<&str> {
        self.robot_id.as_deref()
    }

    #[must_use]
    pub fn object_ids(&self) -> &[String] {
        &self.object_ids
    }

    /// Produce the identity attributes accepted by the machine-readable policy.
    #[must_use]
    pub fn span_attributes(&self) -> Vec<KeyValue> {
        let mut attributes = vec![KeyValue::new("engram.site.id_hash", self.site_id.clone())];
        if let Some(robot_id) = &self.robot_id {
            attributes.push(KeyValue::new("engram.robot.id_hash", robot_id.clone()));
        }
        if !self.object_ids.is_empty() {
            let values = self
                .object_ids
                .iter()
                .cloned()
                .map(StringValue::from)
                .collect::<Vec<_>>();
            attributes.push(KeyValue::new(
                "engram.object.id_hashes",
                Value::Array(Array::from(values)),
            ));
        }
        attributes
    }
}

fn validate_raw(field: &'static str, value: &str) -> Result<(), IdentityError> {
    if value.is_empty() {
        return Err(IdentityError::Empty(field));
    }
    if value.len() > MAX_ATTRIBUTE_BYTES {
        return Err(IdentityError::TooLong(field));
    }
    Ok(())
}

fn pseudonym(key: &[u8; 32], domain: &str, value: &str) -> String {
    let mut hasher = blake3::Hasher::new_keyed(key);
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    hasher.update(value.as_bytes());
    format!("{PSEUDONYM_PREFIX}{}", first_128_hex(hasher.finalize()))
}

fn first_128_hex(hash: Hash) -> String {
    let mut output = String::with_capacity(32);
    for byte in &hash.as_bytes()[..16] {
        use fmt::Write as _;
        write!(&mut output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_keyed_domain_separated_and_bounded() {
        let key = [7_u8; 32];
        let safe = SafeIdentity::new(&key, "site-secret", Some("same"), &["same"]).unwrap();
        assert!(safe.site_id().starts_with(PSEUDONYM_PREFIX));
        assert_eq!(safe.site_id().len(), PSEUDONYM_PREFIX.len() + 32);
        assert_ne!(safe.robot_id().unwrap(), safe.object_ids()[0]);
        assert!(!format!("{safe:?}").contains("site-secret"));
    }

    #[test]
    fn identity_rejects_unbounded_input() {
        let key = [1_u8; 32];
        let too_many = vec!["object"; MAX_OBJECT_IDS + 1];
        assert_eq!(
            SafeIdentity::new(&key, "site", None, &too_many),
            Err(IdentityError::TooManyObjects)
        );
        assert!(matches!(
            SafeIdentity::new(&key, &"x".repeat(MAX_ATTRIBUTE_BYTES + 1), None, &[]),
            Err(IdentityError::TooLong("site_id"))
        ));
    }
}
