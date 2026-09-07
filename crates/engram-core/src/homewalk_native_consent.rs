//! Consistency of supplied native consent records, never current consent authority.
//!
//! The caller must establish authentic, complete and current revocation coverage
//! separately. No result from this pure module permits import, access or dispatch.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::homewalk_native_json::{encode, material};
use crate::homewalk_native_timestamp::timestamp_micros;

mod wire;
use wire::{
    AuthorityWire as Authority, ConsentWire as Consent, CorpusWire as Corpus,
    ParticipantWire as Participant, RevocationWire as Revocation,
};

const VERSION: &str = "1.0.0";
const MAX_BYTES: usize = 64 * 1024 * 1024;
const PURPOSES: &[&str] = &[
    "BENCHMARK",
    "CAPTURE",
    "DELETION",
    "EXPORT",
    "RECONSTRUCTION",
    "REVIEW",
    "SIMULATION",
    "SUPPORT",
];
const OPERATIONS: &[&str] = &[
    "BENCHMARK_SELECTION",
    "CAPTURE",
    "EXPORT",
    "MODEL_ACCESS",
    "PROCESSING",
    "RENDERING",
    "RETRIEVAL",
    "SUPPORT_PACKAGE",
];

/// Value-free errors never disclose participant aliases, IDs or source content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeConsentError {
    ResourceLimit,
    InvalidRecord,
    UnsupportedVersion,
    ScopeMismatch,
    HashMismatch,
    AbsentConsent,
    ConsentDenied,
    ConsentExpired,
    ConsentRevoked,
    RevocationRace,
    SensitiveZoneDenied,
}

impl fmt::Display for NativeConsentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for NativeConsentError {}
type Error = NativeConsentError;

/// Closed request data, not a capability or proof of current authorization.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsentRequest {
    pub tenant_id: String,
    pub site_id: String,
    pub session_id: String,
    pub participant_ids: Vec<String>,
    pub operation: String,
    pub purpose: String,
    pub zone_id: String,
    pub planned_at_utc: String,
    pub commit_at_utc: String,
}

/// Shape and self-hash-consistent supplied records, not authentic or complete records.
///
/// ```compile_fail
/// use engram_core::homewalk_native_consent::ConsentCorpusConsistency;
/// let _: ConsentCorpusConsistency<'_> = serde_json::from_str("{}").unwrap();
/// ```
pub struct ConsentCorpusConsistency<'a> {
    exact_bytes: &'a [u8],
    raw_sha256: String,
    document: Corpus,
    consent_times: Vec<i64>,
    revocation_times: Vec<i64>,
}

impl fmt::Debug for ConsentCorpusConsistency<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsentCorpusConsistency(REDACTED)")
    }
}
impl ConsentCorpusConsistency<'_> {
    #[must_use]
    pub fn exact_bytes(&self) -> &[u8] {
        self.exact_bytes
    }
    #[must_use]
    pub fn raw_sha256_hex(&self) -> &str {
        &self.raw_sha256
    }
    #[must_use]
    pub fn tenant_id(&self) -> &str {
        &self.document.participants[0].tenant_id
    }
    #[must_use]
    pub fn site_id(&self) -> &str {
        &self.document.participants[0].site_id
    }
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.document.participants[0].session_id
    }
    #[must_use]
    pub fn participant_count(&self) -> usize {
        self.document.participants.len()
    }
    #[must_use]
    pub fn consent_count(&self) -> usize {
        self.document.consents.len()
    }
    #[must_use]
    pub fn revocation_count(&self) -> usize {
        self.document.revocations.len()
    }
    pub fn participant_ids(&self) -> impl Iterator<Item = &str> {
        self.document
            .participants
            .iter()
            .map(|p| p.participant_id.as_str())
    }
}

/// Recomputed historical native receipt; its AUTHORIZED field is not Hub permission.
///
/// ```compile_fail
/// use engram_core::homewalk_native_consent::HistoricalConsentEvaluation;
/// let _: HistoricalConsentEvaluation = serde_json::from_str("{}").unwrap();
/// ```
pub struct HistoricalConsentEvaluation {
    receipt: Vec<u8>,
    receipt_sha256: String,
    participant_ids: Vec<String>,
    consent_hashes: Vec<String>,
}
impl fmt::Debug for HistoricalConsentEvaluation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HistoricalConsentEvaluation(REDACTED)")
    }
}
impl HistoricalConsentEvaluation {
    #[must_use]
    pub fn canonical_receipt_bytes(&self) -> &[u8] {
        &self.receipt
    }
    #[must_use]
    pub fn receipt_sha256_hex(&self) -> &str {
        &self.receipt_sha256
    }
    #[must_use]
    pub fn participant_ids(&self) -> &[String] {
        &self.participant_ids
    }
    #[must_use]
    pub fn selected_consent_sha256(&self) -> &[String] {
        &self.consent_hashes
    }
}

/// Parse the Engram auxiliary envelope; embedded records retain their native shape.
///
/// # Errors
/// Rejects malformed, out-of-scope, inconsistent and over-budget supplied records.
pub fn decode_consent_corpus(
    wire: &[u8],
    maximum_bytes: usize,
) -> Result<ConsentCorpusConsistency<'_>, Error> {
    require(
        maximum_bytes > 0 && !wire.is_empty() && wire.len() <= maximum_bytes.min(MAX_BYTES),
        Error::ResourceLimit,
    )?;
    // Typed decoding rejects missing/unknown/duplicate fields before hash material.
    let document: Corpus = serde_json::from_slice(wire).map_err(|_| Error::InvalidRecord)?;
    require(
        document.contract_version == "engram.homewalk-consent-corpus/v1",
        Error::UnsupportedVersion,
    )?;
    require(
        !document.participants.is_empty()
            && document.participants.len() <= 64
            && document.consents.len() <= 4096
            && document.revocations.len() <= 4096,
        Error::ResourceLimit,
    )?;
    let original = material(wire).map_err(|_| Error::InvalidRecord)?;
    let mut participants = BTreeMap::new();
    let mut aliases = BTreeSet::new();
    let scope = &document.participants[0];
    for (n, person) in document.participants.iter().enumerate() {
        validate_participant(person, scope, &original["participants"][n])?;
        require(
            participants
                .insert(person.participant_id.as_str(), person)
                .is_none()
                && aliases.insert(person.alias.value.as_str()),
            Error::InvalidRecord,
        )?;
    }
    let mut consents = BTreeMap::new();
    let mut consent_times = Vec::new();
    for (n, consent) in document.consents.iter().enumerate() {
        let person = participants
            .get(consent.participant_id.as_str())
            .ok_or(Error::AbsentConsent)?;
        validate_consent(consent, person, scope, &original["consents"][n])?;
        require(
            consents
                .insert(consent.consent_id.as_str(), consent)
                .is_none(),
            Error::InvalidRecord,
        )?;
        consent_times.push(time(&consent.effective_at_utc)?);
    }
    require(
        document
            .consents
            .iter()
            .zip(&consent_times)
            .map(|(c, t)| (*t, &c.consent_id))
            .collect::<Vec<_>>()
            .windows(2)
            .all(|v| v[0] <= v[1]),
        Error::InvalidRecord,
    )?;
    let mut revocation_times = Vec::new();
    for (n, revocation) in document.revocations.iter().enumerate() {
        let consent = consents
            .get(revocation.consent_id.as_str())
            .ok_or(Error::InvalidRecord)?;
        validate_revocation(revocation, consent, scope, &original["revocations"][n])?;
        revocation_times.push(time(&revocation.effective_at_utc)?);
    }
    // Native validation allows equal revocation IDs and equal ordering tuples.
    require(
        document
            .revocations
            .iter()
            .zip(&revocation_times)
            .map(|(r, t)| (*t, &r.revocation_id))
            .collect::<Vec<_>>()
            .windows(2)
            .all(|v| v[0] <= v[1]),
        Error::InvalidRecord,
    )?;
    Ok(ConsentCorpusConsistency {
        exact_bytes: wire,
        raw_sha256: sha(wire),
        document,
        consent_times,
        revocation_times,
    })
}

/// Evaluate supplied records at explicit times, without authenticating their authority.
///
/// # Errors
/// Fails on any participant's absent, denied, expired, revoked or zone-denied grant.
pub fn evaluate_consistency(
    corpus: &ConsentCorpusConsistency<'_>,
    request: &ConsentRequest,
) -> Result<HistoricalConsentEvaluation, Error> {
    require(
        request.tenant_id == corpus.tenant_id()
            && request.site_id == corpus.site_id()
            && request.session_id == corpus.session_id(),
        Error::ScopeMismatch,
    )?;
    require(
        PURPOSES.contains(&request.purpose.as_str())
            && OPERATIONS.contains(&request.operation.as_str())
            && named(&request.zone_id, "zone:", 96, false),
        Error::InvalidRecord,
    )?;
    require(
        !request.participant_ids.is_empty() && request.participant_ids.len() <= 64,
        Error::ResourceLimit,
    )?;
    require(
        sorted_unique(&request.participant_ids),
        Error::InvalidRecord,
    )?;
    let planned = time(&request.planned_at_utc)?;
    let commit = time(&request.commit_at_utc)?;
    require(commit >= planned, Error::InvalidRecord)?;
    let mut aliases = Vec::new();
    let mut hashes = Vec::new();
    for id in &request.participant_ids {
        let participant = corpus
            .document
            .participants
            .iter()
            .find(|p| p.participant_id == *id)
            .ok_or(Error::ScopeMismatch)?;
        let consent = corpus
            .document
            .consents
            .iter()
            .zip(&corpus.consent_times)
            .rev()
            .find(|(c, t)| c.participant_id == *id && **t <= commit)
            .map(|(c, _)| c)
            .ok_or(Error::AbsentConsent)?;
        require(consent.state == "GRANTED", Error::ConsentDenied)?;
        require(
            commit < time(&consent.expires_at_utc)?.min(time(&consent.retention.expires_at_utc)?),
            Error::ConsentExpired,
        )?;
        require(
            consent.allowed_purposes.contains(&request.purpose),
            Error::ConsentDenied,
        )?;
        require(
            consent
                .sensitive_zone_rules
                .iter()
                .any(|r| r.zone_id == request.zone_id && r.decision == "ALLOW"),
            Error::SensitiveZoneDenied,
        )?;
        for (revocation, effective) in corpus
            .document
            .revocations
            .iter()
            .zip(&corpus.revocation_times)
        {
            if revocation.participant_id == *id
                && *effective <= commit
                && (revocation.scope == "ALL"
                    || revocation.revoked_purposes.contains(&request.purpose))
            {
                return Err(if *effective > planned {
                    Error::RevocationRace
                } else {
                    Error::ConsentRevoked
                });
            }
        }
        aliases.push(&participant.alias.value);
        hashes.push(consent.consent_record_sha256.clone());
    }
    hashes.sort();
    let identity = json!({"operation":request.operation,"purpose":request.purpose,"participant_ids":request.participant_ids,"consent_record_sha256":hashes,"zone_id":request.zone_id,"commit_at_utc":request.commit_at_utc});
    let operation_id = format!("consent-access-{}", &json_sha(&identity)?[..24]);
    let mut receipt = identity;
    let object = receipt.as_object_mut().ok_or(Error::InvalidRecord)?;
    object.extend(json!({"schema_version":VERSION,"status":"AUTHORIZED","authorized":true,"decision_code":"EXPLICIT_CONSENT_ACTIVE_AT_COMMIT","participant_aliases":aliases,"planned_at_utc":request.planned_at_utc,"privacy_label":"RESTRICTED","operation_id":operation_id}).as_object().ok_or(Error::InvalidRecord)?.clone());
    let receipt_sha256 = json_sha(&receipt)?;
    receipt["operation_receipt_sha256"] = receipt_sha256.clone().into();
    Ok(HistoricalConsentEvaluation {
        receipt: encode(&receipt).map_err(|_| Error::InvalidRecord)?,
        receipt_sha256,
        participant_ids: request.participant_ids.clone(),
        consent_hashes: hashes,
    })
}

fn validate_participant(p: &Participant, first: &Participant, value: &Value) -> Result<(), Error> {
    versions(&p.schema_version, &p.participant_record_version)?;
    same_scope(
        (&p.tenant_id, &p.site_id, &p.session_id, &p.participant_id),
        first,
    )?;
    require(
        p.consent_inference_prohibited
            && ["REQUIRED", "OPTIONAL"].contains(&p.consent_requirement.as_str())
            && ["CONFIDENTIAL", "RESTRICTED"].contains(&p.privacy_label.as_str())
            && [
                "RECORDER",
                "PARTICIPANT",
                "AUTHORIZED_REPRESENTATIVE",
                "BYSTANDER",
            ]
            .contains(&p.role.as_str()),
        Error::InvalidRecord,
    )?;
    require(
        ["APPLICABLE", "DEGRADED", "NOT_APPLICABLE"].contains(&p.applicability.as_str())
            && if p.applicability == "DEGRADED" {
                p.degraded_state.as_str().is_some_and(|s| length(s, 1, 256))
            } else {
                p.degraded_state.is_null()
            },
        Error::InvalidRecord,
    )?;
    // This field is schema-only in the native validator: lowercase z and UTC
    // year spill are permitted, unlike fields passed through native parse_utc.
    let schema_date = p.created_at_utc.strip_suffix('z').map(|v| format!("{v}Z"));
    timestamp_micros(schema_date.as_deref().unwrap_or(&p.created_at_utc))
        .map_err(|_| Error::InvalidRecord)?;
    lineage(&p.parent_lineage_sha256, 1)?;
    let alias = &p.alias;
    require(
        alias.scope == "SESSION"
            && [
                "PARTICIPANT_CHOSEN",
                "OPERATOR_ENTERED",
                "AUTHORIZED_REPRESENTATIVE_ENTERED",
            ]
            .contains(&alias.source.as_str())
            && alias_value(&alias.value),
        Error::InvalidRecord,
    )?;
    let identity = json!({"tenant_id":p.tenant_id,"site_id":p.site_id,"session_id":p.session_id,"participant_id":p.participant_id,"alias":alias.value});
    check_hash(
        &alias.alias_sha256,
        &prefixed_json(b"homewalk-participant-alias\0v1\0", &identity)?,
    )?;
    check_hash(
        &p.participant_record_sha256,
        &json_sha(&without(value, &["participant_record_sha256"]))?,
    )
}

fn validate_consent(
    c: &Consent,
    person: &Participant,
    scope: &Participant,
    value: &Value,
) -> Result<(), Error> {
    versions(&c.schema_version, &c.consent_record_version)?;
    same_scope(
        (&c.tenant_id, &c.site_id, &c.session_id, &c.participant_id),
        scope,
    )?;
    require(
        c.applicability == "APPLICABLE"
            && c.degraded_state.is_null()
            && c.privacy_label == "RESTRICTED"
            && ["GRANTED", "DENIED"].contains(&c.state.as_str())
            && named(&c.consent_id, "consent:", 96, false),
        Error::InvalidRecord,
    )?;
    check_hash(
        &c.participant_record_sha256,
        &person.participant_record_sha256,
    )?;
    string_set(&c.allowed_purposes, PURPOSES, 1, 8)?;
    string_set(
        &c.recording_modalities,
        &["AUDIO", "DEPTH", "MOTION", "RGB_VIDEO", "SPATIAL"],
        1,
        5,
    )?;
    lineage(&c.parent_lineage_sha256, 1)?;
    authority(
        &c.authority,
        &c.participant_id,
        &c.site_id,
        &c.effective_at_utc,
        "EXPLICIT_CONSENT",
    )?;
    require(
        !c.sensitive_zone_rules.is_empty() && c.sensitive_zone_rules.len() <= 256,
        Error::ResourceLimit,
    )?;
    require(
        c.sensitive_zone_rules
            .windows(2)
            .all(|v| v[0].zone_id < v[1].zone_id),
        Error::InvalidRecord,
    )?;
    for z in &c.sensitive_zone_rules {
        require(
            named(&z.zone_id, "zone:", 96, false)
                && ["ALLOW", "DENY"].contains(&z.decision.as_str())
                && length(&z.reason, 1, 256),
            Error::InvalidRecord,
        )?;
    }
    let effective = time(&c.effective_at_utc)?;
    let expires = time(&c.expires_at_utc)?;
    require(
        effective < expires
            && time(&c.retention.expires_at_utc)? <= expires
            && time(&c.created_at_utc)? >= effective,
        Error::InvalidRecord,
    )?;
    require(
        ["DELETE", "REVIEW", "LEGAL_HOLD"].contains(&c.retention.action.as_str())
            && named(&c.retention.policy_id, "", 64, true),
        Error::InvalidRecord,
    )?;
    check_hash(
        &c.consent_record_sha256,
        &json_sha(&without(
            value,
            &["consent_record_sha256", "operation_receipt_sha256"],
        ))?,
    )?;
    check_hash(
        &c.operation_receipt_sha256,
        &joined(
            b"homewalk-explicit-consent\0v1\0",
            &[
                &c.consent_record_sha256,
                &c.authority.verification_receipt_sha256,
            ],
        ),
    )
}

fn validate_revocation(
    r: &Revocation,
    consent: &Consent,
    scope: &Participant,
    value: &Value,
) -> Result<(), Error> {
    versions(&r.schema_version, &r.revocation_record_version)?;
    same_scope(
        (&r.tenant_id, &r.site_id, &r.session_id, &r.participant_id),
        scope,
    )?;
    require(
        r.applicability == "APPLICABLE"
            && r.degraded_state.is_null()
            && r.privacy_label == "RESTRICTED"
            && r.participant_id == consent.participant_id
            && named(&r.revocation_id, "revocation:", 96, false)
            && named(&r.consent_id, "consent:", 96, false)
            && length(&r.reason, 1, 512),
        Error::InvalidRecord,
    )?;
    check_hash(&r.consent_record_sha256, &consent.consent_record_sha256)?;
    require(
        r.block_operations
            .iter()
            .map(String::as_str)
            .eq(OPERATIONS.iter().copied()),
        Error::InvalidRecord,
    )?;
    require(
        ["ALL", "PURPOSES"].contains(&r.scope.as_str()),
        Error::InvalidRecord,
    )?;
    string_set(
        &r.revoked_purposes,
        PURPOSES,
        usize::from(r.scope == "PURPOSES"),
        if r.scope == "ALL" { 0 } else { 8 },
    )?;
    lineage(&r.parent_lineage_sha256, 2)?;
    authority(
        &r.authority,
        &r.participant_id,
        &r.site_id,
        &r.effective_at_utc,
        "EXPLICIT_REVOCATION",
    )?;
    let effective = time(&r.effective_at_utc)?;
    require(
        effective >= time(&consent.effective_at_utc)?
            && time(&r.created_at_utc)? >= effective
            && time(&r.deletion_workflow.requested_at_utc)? >= effective,
        Error::InvalidRecord,
    )?;
    let ns = &r.effective_session_time_ns;
    let valid_ns = ns.as_u64().is_some_and(|n| n <= 9_223_372_036_854_775_000)
        || (ns.is_f64()
            && ns
                .as_f64()
                .is_some_and(|n| n >= 0.0 && n.fract() == 0.0 && n < 9_223_372_036_854_775_808.0));
    require(valid_ns, Error::InvalidRecord)?;
    require(
        r.audit.mode == "APPEND_ONLY"
            && digest(&r.audit.prior_audit_head_sha256)
            && r.deletion_workflow.scope == "PARTICIPANT_EVIDENCE"
            && r.deletion_workflow.state == "QUEUED",
        Error::InvalidRecord,
    )?;
    validate_revocation_hashes(r, value)
}

fn validate_revocation_hashes(r: &Revocation, value: &Value) -> Result<(), Error> {
    let mut event = without(
        value,
        &["revocation_record_sha256", "operation_receipt_sha256"],
    );
    event["audit"] = without(&event["audit"], &["event_sha256", "new_audit_head_sha256"]);
    event["deletion_workflow"] = without(
        &event["deletion_workflow"],
        &["deletion_request_id", "request_receipt_sha256"],
    );
    check_hash(
        &r.audit.event_sha256,
        &prefixed_json(b"homewalk-consent-revocation-event\0v1\0", &event)?,
    )?;
    check_hash(
        &r.audit.new_audit_head_sha256,
        &joined(
            b"homewalk-consent-audit-head\0v1\0",
            &[&r.audit.prior_audit_head_sha256, &r.audit.event_sha256],
        ),
    )?;
    let deletion = format!(
        "deletion:sha256:{}",
        joined(
            b"homewalk-consent-deletion-request\0v1\0",
            &[&r.audit.event_sha256]
        )
    );
    require(
        r.deletion_workflow.deletion_request_id == deletion,
        Error::HashMismatch,
    )?;
    check_hash(
        &r.deletion_workflow.request_receipt_sha256,
        &joined(
            b"homewalk-deletion-queue\0v1\0",
            &[&deletion, &r.participant_id],
        ),
    )?;
    check_hash(
        &r.revocation_record_sha256,
        &json_sha(&without(
            value,
            &["revocation_record_sha256", "operation_receipt_sha256"],
        ))?,
    )?;
    check_hash(
        &r.operation_receipt_sha256,
        &joined(
            b"homewalk-consent-revocation\0v1\0",
            &[
                &r.revocation_record_sha256,
                &r.deletion_workflow.request_receipt_sha256,
            ],
        ),
    )
}

fn authority(
    a: &Authority,
    participant: &str,
    site: &str,
    effective: &str,
    assertion: &str,
) -> Result<(), Error> {
    require(
        a.assertion_type == assertion
            && digest(&a.evidence_sha256)
            && digest(&a.verification_receipt_sha256),
        Error::InvalidRecord,
    )?;
    validate_authority_identity(
        &a.authority_id,
        &a.basis,
        &a.attestation_method,
        participant,
        site,
    )?;
    require(
        time(&a.asserted_at_utc)? <= time(effective)?,
        Error::InvalidRecord,
    )
}

/// Check native authority identity consistency, never delegation or use permission.
///
/// `participant` and `site` come from an already validated native corpus. This
/// checks the same closed basis/method vocabulary, native ID scope and SELF
/// relationship used by native consent/revocation records, even without records.
/// It authenticates no signer, attestation, legal authority or current consent.
///
/// # Errors
/// Returns a value-free error for an unsupported vocabulary, invalid scoped
/// authority ID or inconsistent SELF/representative relationship.
pub fn validate_authority_identity(
    authority_id: &str,
    basis: &str,
    attestation_method: &str,
    participant: &str,
    site: &str,
) -> Result<(), NativeConsentError> {
    require(
        [
            "IN_APP_CONFIRMATION",
            "SIGNED_FORM",
            "FORMAL_RECORDED_ATTESTATION",
        ]
        .contains(&attestation_method)
            && [
                "SELF",
                "AUTHORIZED_REPRESENTATIVE",
                "GUARDIAN",
                "LEGAL_ORDER",
            ]
            .contains(&basis),
        Error::InvalidRecord,
    )?;
    require(
        scoped(authority_id, "participant")
            .is_some_and(|(parent, _)| site.rsplit(':').next() == Some(parent)),
        Error::ScopeMismatch,
    )?;
    require(
        (basis == "SELF") == (authority_id == participant),
        Error::InvalidRecord,
    )
}
fn same_scope(
    (tenant, site, session, participant): (&str, &str, &str, &str),
    first: &Participant,
) -> Result<(), Error> {
    let (_, site_value) = scoped(site, "site").ok_or(Error::ScopeMismatch)?;
    require(
        tenant == first.tenant_id
            && site == first.site_id
            && session == first.session_id
            && tenant.strip_prefix("tenant:").is_some_and(|v| {
                v.len() >= 3
                    && v.len() <= 64
                    && v.as_bytes()[0].is_ascii_alphanumeric()
                    && v.bytes().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c)
                    })
            })
            && scoped(session, "session").is_some_and(|(parent, _)| parent == site_value)
            && scoped(participant, "participant").is_some_and(|(parent, _)| parent == site_value),
        Error::ScopeMismatch,
    )
}
fn scoped<'a>(value: &'a str, kind: &str) -> Option<(&'a str, &'a str)> {
    let mut parts = value.split(':');
    if parts.next()? != "hw" || parts.next()? != "v2" || parts.next()? != kind {
        return None;
    }
    let parent = parts.next()?;
    let value = parts.next()?;
    if parts.next().is_some()
        || !hex32(parent)
        || !hex32(value)
        || value.bytes().all(|c| c == b'0')
        || (kind == "site") != parent.bytes().all(|c| c == b'0')
    {
        return None;
    }
    Some((parent, value))
}
fn hex32(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn named(value: &str, prefix: &str, max: usize, underscore: bool) -> bool {
    value.strip_prefix(prefix).is_some_and(|v| {
        v.len() >= 3
            && v.len() <= max
            && v.as_bytes()[0].is_ascii_lowercase()
            && v.bytes().all(|c| {
                c.is_ascii_lowercase()
                    || c.is_ascii_digit()
                    || b".-".contains(&c)
                    || (underscore && c == b'_')
            })
    })
}
fn alias_value(value: &str) -> bool {
    value.len() >= 3
        && value.len() <= 64
        && value.as_bytes()[0].is_ascii_lowercase()
        && value.as_bytes()[value.len() - 1].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
fn length(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.chars().count())
}
fn sorted_unique(values: &[String]) -> bool {
    values.windows(2).all(|v| v[0] < v[1])
}
fn lineage(values: &[String], min: usize) -> Result<(), Error> {
    require(
        values.len() >= min && values.len() <= 128,
        Error::ResourceLimit,
    )?;
    require(
        sorted_unique(values) && values.iter().all(|v| digest(v)),
        Error::InvalidRecord,
    )
}
fn string_set(values: &[String], allowed: &[&str], min: usize, max: usize) -> Result<(), Error> {
    require(
        values.len() >= min && values.len() <= max,
        Error::ResourceLimit,
    )?;
    require(
        sorted_unique(values) && values.iter().all(|v| allowed.contains(&v.as_str())),
        Error::InvalidRecord,
    )
}
fn versions(schema: &str, record: &str) -> Result<(), Error> {
    require(
        schema == VERSION && record == VERSION,
        Error::UnsupportedVersion,
    )
}
fn time(value: &str) -> Result<i64, Error> {
    let value = timestamp_micros(value).map_err(|_| Error::InvalidRecord)?;
    require(
        (-62_135_596_800_000_000..=253_402_300_799_999_999).contains(&value),
        Error::InvalidRecord,
    )?;
    Ok(value)
}
fn require(valid: bool, error: Error) -> Result<(), Error> {
    if valid {
        Ok(())
    } else {
        Err(error)
    }
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn json_sha(value: &Value) -> Result<String, Error> {
    Ok(sha(&encode(value).map_err(|_| Error::InvalidRecord)?))
}
fn prefixed_json(prefix: &[u8], value: &Value) -> Result<String, Error> {
    let mut hash = Sha256::new();
    hash.update(prefix);
    hash.update(encode(value).map_err(|_| Error::InvalidRecord)?);
    Ok(format!("{:x}", hash.finalize()))
}
fn joined(prefix: &[u8], fields: &[&str]) -> String {
    let mut hash = Sha256::new();
    hash.update(prefix);
    for (n, field) in fields.iter().enumerate() {
        if n > 0 {
            hash.update(b"\0");
        }
        hash.update(field.as_bytes());
    }
    format!("{:x}", hash.finalize())
}
fn without(value: &Value, keys: &[&str]) -> Value {
    let mut value = value.clone();
    if let Some(object) = value.as_object_mut() {
        for key in keys {
            object.remove(*key);
        }
    }
    value
}
fn check_hash(actual: &str, expected: &str) -> Result<(), Error> {
    require(digest(actual) && actual == expected, Error::HashMismatch)
}
