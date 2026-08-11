use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use crate::bounded::{
    EvidenceField, SensitiveString, ValidationError, MAX_AUTHORIZATION_ID_BYTES,
    MAX_DESTINATION_ID_BYTES,
};
use crate::{ContentSha256, PrivacyClass, ProvisionalReadPlan};

/// Opaque bounded identifier for an off-site routing destination.
#[derive(Clone, Eq, Hash, PartialEq)]
pub struct OffSiteDestination(SensitiveString);

impl OffSiteDestination {
    /// Construct a logical destination ID, never a URI.
    ///
    /// # Errors
    ///
    /// Returns [`ValidationError`] for empty, non-identifier, or over-budget
    /// values.
    pub fn new(value: &str) -> Result<Self, ValidationError> {
        SensitiveString::identifier(
            value,
            EvidenceField::OffSiteDestination,
            MAX_DESTINATION_ID_BYTES,
        )
        .map(Self)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl Debug for OffSiteDestination {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OffSiteDestination")
            .field("id", &self.0)
            .finish()
    }
}

/// Requested routing boundary for a provisional read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RoutingTarget {
    OnSite,
    OffSite(OffSiteDestination),
}

/// Explicit authorization facts required for exactly one off-site target and
/// content identity.
///
/// This object is intentionally not `Default`. The candidate does not verify a
/// policy signature, freshness, actor, or purpose; a future authorization
/// boundary must do so before constructing it.
#[derive(Clone, Eq, PartialEq)]
pub struct ExplicitOffSiteAuthorization {
    authorization_id: SensitiveString,
    destination: OffSiteDestination,
    content: ContentSha256,
    maximum_privacy: PrivacyClass,
}

impl ExplicitOffSiteAuthorization {
    /// Record explicit, already-verified authorization facts.
    ///
    /// # Errors
    ///
    /// Returns [`ValidationError`] for an empty, non-identifier, or over-budget
    /// authorization ID.
    pub fn new(
        authorization_id: &str,
        destination: OffSiteDestination,
        content: ContentSha256,
        maximum_privacy: PrivacyClass,
    ) -> Result<Self, ValidationError> {
        Ok(Self {
            authorization_id: SensitiveString::identifier(
                authorization_id,
                EvidenceField::AuthorizationId,
                MAX_AUTHORIZATION_ID_BYTES,
            )?,
            destination,
            content,
            maximum_privacy,
        })
    }

    #[must_use]
    pub fn authorization_id(&self) -> &str {
        self.authorization_id.as_str()
    }
}

impl Debug for ExplicitOffSiteAuthorization {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ExplicitOffSiteAuthorization")
            .field("authorization_id", &self.authorization_id)
            .field("destination", &self.destination)
            .field("content", &self.content)
            .field("maximum_privacy", &self.maximum_privacy)
            .finish()
    }
}

/// Pure default-deny routing policy.
#[derive(Clone, Copy, Debug, Default)]
pub struct RoutePolicy;

impl RoutePolicy {
    /// Authorize a plan before a future storage adapter performs any I/O.
    ///
    /// On-site reads need no off-site authorization. Every off-site read must
    /// supply an explicit object matching the exact destination, content hash,
    /// and a privacy ceiling at least as strict as the plan.
    ///
    /// # Errors
    ///
    /// Returns [`RoutingError`] before producing [`AuthorizedReadPlan`] when an
    /// off-site authorization is missing or mismatched.
    pub fn authorize(
        plan: ProvisionalReadPlan,
        target: RoutingTarget,
        authorization: Option<&ExplicitOffSiteAuthorization>,
    ) -> Result<AuthorizedReadPlan, RoutingError> {
        match &target {
            RoutingTarget::OnSite => Ok(AuthorizedReadPlan {
                plan,
                target,
                authorization_id: None,
            }),
            RoutingTarget::OffSite(destination) => {
                let authorization =
                    authorization.ok_or(RoutingError::ExplicitAuthorizationRequired)?;
                if authorization.destination != *destination {
                    return Err(RoutingError::DestinationMismatch);
                }
                if authorization.content != plan.expected_content() {
                    return Err(RoutingError::ContentIdentityMismatch);
                }
                if !plan.privacy().is_within(authorization.maximum_privacy) {
                    return Err(RoutingError::PrivacyClassDenied);
                }
                Ok(AuthorizedReadPlan {
                    plan,
                    target,
                    authorization_id: Some(authorization.authorization_id.clone()),
                })
            }
        }
    }
}

/// A plan that passed the pure routing gate and may be handed to future I/O.
///
/// Fields are private so this proof object can only be produced by
/// [`RoutePolicy::authorize`].
#[derive(Clone, Eq, PartialEq)]
pub struct AuthorizedReadPlan {
    plan: ProvisionalReadPlan,
    target: RoutingTarget,
    authorization_id: Option<SensitiveString>,
}

impl Debug for AuthorizedReadPlan {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let target_kind = match &self.target {
            RoutingTarget::OnSite => "on-site",
            RoutingTarget::OffSite(_) => "off-site",
        };
        formatter
            .debug_struct("AuthorizedReadPlan")
            .field("target_kind", &target_kind)
            .field("privacy", &self.plan.privacy())
            .field("authorization_present", &self.authorization_id.is_some())
            .finish()
    }
}

impl AuthorizedReadPlan {
    #[must_use]
    pub const fn plan(&self) -> &ProvisionalReadPlan {
        &self.plan
    }

    #[must_use]
    pub const fn target(&self) -> &RoutingTarget {
        &self.target
    }

    #[must_use]
    pub fn authorization_id(&self) -> Option<&str> {
        self.authorization_id.as_ref().map(SensitiveString::as_str)
    }
}

/// Default-deny off-site routing failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoutingError {
    ExplicitAuthorizationRequired,
    DestinationMismatch,
    ContentIdentityMismatch,
    PrivacyClassDenied,
}

impl Display for RoutingError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ExplicitAuthorizationRequired => {
                "off-site routing requires explicit authorization"
            }
            Self::DestinationMismatch => "off-site authorization destination mismatch",
            Self::ContentIdentityMismatch => "off-site authorization content mismatch",
            Self::PrivacyClassDenied => "off-site authorization privacy ceiling exceeded",
        })
    }
}

impl Error for RoutingError {}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::{LocalLocator, ProvisionalReadExtent, StableLocator, MAX_SAFE_DIAGNOSTIC_BYTES};

    fn plan(privacy: PrivacyClass, bytes: &[u8]) -> ProvisionalReadPlan {
        ProvisionalReadPlan::new(
            StableLocator::Local(LocalLocator::new("site-root", "private/evidence.mcap").unwrap()),
            ContentSha256::digest(bytes),
            ProvisionalReadExtent::WholeObject,
            privacy,
        )
    }

    #[test]
    fn off_site_is_denied_before_io_without_explicit_authorization() {
        let destination = OffSiteDestination::new("cloud-primary").unwrap();
        let io_calls = Cell::new(0_u32);
        for privacy in [
            PrivacyClass::Public,
            PrivacyClass::SiteInternal,
            PrivacyClass::Personal,
            PrivacyClass::SensitivePersonal,
            PrivacyClass::RestrictedOperational,
            PrivacyClass::SafetyCritical,
        ] {
            let result = RoutePolicy::authorize(
                plan(privacy, b"evidence"),
                RoutingTarget::OffSite(destination.clone()),
                None,
            )
            .inspect(|_| {
                io_calls.set(io_calls.get() + 1);
            });
            assert_eq!(result, Err(RoutingError::ExplicitAuthorizationRequired));
        }
        assert_eq!(io_calls.get(), 0);
    }

    #[test]
    fn off_site_authorization_is_exact_and_privacy_bounded() {
        let destination = OffSiteDestination::new("cloud-primary").unwrap();
        let other_destination = OffSiteDestination::new("cloud-secondary").unwrap();
        let content = ContentSha256::digest(b"evidence");
        let authorization = ExplicitOffSiteAuthorization::new(
            "decision-sensitive-id",
            destination.clone(),
            content,
            PrivacyClass::SensitivePersonal,
        )
        .unwrap();

        let permitted = RoutePolicy::authorize(
            plan(PrivacyClass::SensitivePersonal, b"evidence"),
            RoutingTarget::OffSite(destination.clone()),
            Some(&authorization),
        )
        .unwrap();
        assert_eq!(permitted.authorization_id(), Some("decision-sensitive-id"));

        assert_eq!(
            RoutePolicy::authorize(
                plan(PrivacyClass::SafetyCritical, b"evidence"),
                RoutingTarget::OffSite(destination.clone()),
                Some(&authorization),
            ),
            Err(RoutingError::PrivacyClassDenied)
        );
        assert_eq!(
            RoutePolicy::authorize(
                plan(PrivacyClass::Public, b"tampered"),
                RoutingTarget::OffSite(destination),
                Some(&authorization),
            ),
            Err(RoutingError::ContentIdentityMismatch)
        );
        assert_eq!(
            RoutePolicy::authorize(
                plan(PrivacyClass::Public, b"evidence"),
                RoutingTarget::OffSite(other_destination),
                Some(&authorization),
            ),
            Err(RoutingError::DestinationMismatch)
        );

        let debug = format!("{authorization:?}");
        assert!(!debug.contains("decision-sensitive-id"));
        assert!(!debug.contains("cloud-primary"));
        assert!(debug.len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
        let authorized_debug = format!("{permitted:?}");
        assert!(!authorized_debug.contains("decision-sensitive-id"));
        assert!(!authorized_debug.contains("cloud-primary"));
        assert!(authorized_debug.len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
    }

    #[test]
    fn on_site_needs_no_off_site_authorization() {
        let authorized = RoutePolicy::authorize(
            plan(PrivacyClass::SafetyCritical, b"evidence"),
            RoutingTarget::OnSite,
            None,
        )
        .unwrap();
        assert_eq!(authorized.target(), &RoutingTarget::OnSite);
        assert_eq!(authorized.authorization_id(), None);
    }

    #[test]
    fn routing_identifier_budgets_are_exact_and_redacted() {
        let destination_id = "d".repeat(MAX_DESTINATION_ID_BYTES);
        let destination = OffSiteDestination::new(&destination_id).unwrap();
        assert!(matches!(
            OffSiteDestination::new(&format!("{destination_id}d")),
            Err(ValidationError::TooLong {
                field: EvidenceField::OffSiteDestination,
                ..
            })
        ));

        let authorization_id = "a".repeat(MAX_AUTHORIZATION_ID_BYTES);
        let authorization = ExplicitOffSiteAuthorization::new(
            &authorization_id,
            destination.clone(),
            ContentSha256::digest(b"evidence"),
            PrivacyClass::Public,
        )
        .unwrap();
        assert!(matches!(
            ExplicitOffSiteAuthorization::new(
                &format!("{authorization_id}a"),
                destination,
                ContentSha256::digest(b"evidence"),
                PrivacyClass::Public,
            ),
            Err(ValidationError::TooLong {
                field: EvidenceField::AuthorizationId,
                ..
            })
        ));

        let debug = format!("{authorization:?}");
        assert!(!debug.contains(&destination_id));
        assert!(!debug.contains(&authorization_id));
        assert!(debug.len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
    }
}
