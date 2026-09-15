"""Closed inference assertions. Shape checks cannot qualify a model or source."""

from dataclasses import dataclass
import hashlib

from engram.v1.homewalk_ingest_pb2 import (
    HomewalkCandidateAssessment,
    HomewalkSourceVerification,
    HomewalkVerifiedImportRequest,
)

from engram.homewalk_demo import (
    _decode_closed,
    _decode_receipt_profile,
    _ids,
    _opaque_id,
    _require,
    _selections,
    _uuid_v7,
    decode_import_request,
)
from engram.homewalk_operations import _canonical_artifact
from engram.homewalk_review_inputs import _preflight

ASSESSMENT_VERSION = "engram.homewalk-assessment/v1"
VERIFICATION_VERSION = "engram.homewalk-source-verification/v1"
NATIVE_PROFILE = "homewalk-fceb11b-native-verification/v1"
AA9_VERIFICATION_VERSION = "engram.homewalk-source-verification/v2"
AA9_NATIVE_PROFILE = "homewalk-aa9aad6-native-verification/v1"
APP_VERIFICATION_VERSION = "engram.homewalk-source-verification/v3"
APP_NATIVE_PROFILE = "homewalk-8f16d1b-app-verification/v1"
APP_2271D48_VERIFICATION_VERSION = "engram.homewalk-source-verification/v4"
APP_2271D48_NATIVE_PROFILE = "homewalk-2271d48-app-verification/v1"
PERSONAL_VERIFICATION_VERSION = "engram.homewalk-source-verification/v5"
PERSONAL_NATIVE_PROFILE = "homewalk-3def75f-personal-verification/v1"
PERSONAL_B830C82_VERIFICATION_VERSION = "engram.homewalk-source-verification/v6"
PERSONAL_B830C82_NATIVE_PROFILE = "homewalk-b830c82-personal-verification/v1"
PERSONAL_BOUNDED_VERIFICATION_VERSION = "engram.homewalk-source-verification/v7"
PERSONAL_BOUNDED_NATIVE_PROFILE = "homewalk-22ba9d8-personal-bounded-verification/v1"
VERIFIED_IMPORT_VERSION = "engram.homewalk-import/v2"
VERIFIED_IMPORT_RECEIPT_DOMAIN = b"ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V2\0"


def decode_verified_import_receipt(wire: bytes, expected, scope):
    """Check exact v2 wrapper correlation, not committed effects or qualification."""
    return _decode_receipt_profile(
        wire,
        expected.request.import_request,
        expected.request_sha256,
        scope,
        VERIFIED_IMPORT_VERSION,
        VERIFIED_IMPORT_RECEIPT_DOMAIN,
    )


@dataclass(frozen=True, repr=False)
class ValidatedVerifiedImportRequest:
    """Exact command identity, not source admission or a committed import."""

    original_wire: bytes
    request_sha256: bytes

    def __repr__(self):
        return f"ValidatedVerifiedImportRequest(wire_len={len(self.original_wire)}, request=<redacted>, digest=<redacted>)"

    @property
    def request(self):
        return HomewalkVerifiedImportRequest.FromString(self.original_wire)


def decode_verified_import_request(wire: bytes) -> ValidatedVerifiedImportRequest:
    """Require explicit native and inference inputs without upgrading a v1 request."""
    value = _decode_closed(wire, HomewalkVerifiedImportRequest)
    _require(value.contract_version == VERIFIED_IMPORT_VERSION, "unsupported_contract")
    _require(value.HasField("import_request"))
    request = decode_import_request(
        value.import_request.SerializeToString(deterministic=True)
    ).request
    _require(
        _uuid_v7(value.source_verification_event_id)
        and _uuid_v7(value.candidate_batch_event_id)
        and _ids(value.candidate_assessment_event_ids)
    )
    references = [
        value.source_verification_event_id,
        value.candidate_batch_event_id,
        *value.candidate_assessment_event_ids,
    ]
    _require(len(set(references)) == len(references))
    _require(all(reference in request.source_event_ids for reference in references))
    digest = hashlib.sha256(b"ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V2\0" + wire).digest()
    return ValidatedVerifiedImportRequest(bytes(wire), digest)


def decode_candidate_assessment(wire: bytes) -> HomewalkCandidateAssessment:
    """Decode explicit numerical inputs without manufacturing missing confidence."""
    value = _decode_closed(wire, HomewalkCandidateAssessment)
    _require(value.contract_version == ASSESSMENT_VERSION, "unsupported_contract")
    _require(
        _uuid_v7(value.candidate_batch_event_id)
        and len(value.candidate_batch_sha256) == 32
        and len(value.candidate_sha256) == 32
        and _opaque_id(value.external_candidate_id)
        and _uuid_v7(value.model_binding_event_id)
        and _uuid_v7(value.canonical_model_id)
        and _opaque_id(value.proposer_version)
        and value.HasField("initial_confidence_ppm")
        and value.initial_confidence_ppm <= 1_000_000
    )
    _require(
        value.HasField("probability_tolerance_ppm")
        and value.probability_tolerance_ppm <= 1
        and 1 <= len(value.identity_distribution) <= 256
    )
    previous = b""
    total = 0
    canonical_total = 0.0
    for index, candidate in enumerate(value.identity_distribution):
        _require(candidate.HasField("probability_ppm") and candidate.probability_ppm <= 1_000_000)
        if index == 0:
            _require(candidate.WhichOneof("candidate") == "new_entity" and candidate.new_entity)
        else:
            _require(
                candidate.WhichOneof("candidate") == "known_entity_id"
                and _uuid_v7(candidate.known_entity_id)
                and previous < candidate.known_entity_id
            )
            previous = candidate.known_entity_id
        total += candidate.probability_ppm
        # Deliberately ordered binary64 addition, matching IdentityHypothesis.
        # Python's compensated sum() is not the canonical Rust owner's sum.
        canonical_total += candidate.probability_ppm / 1_000_000.0
    _require(
        abs(total - 1_000_000) <= value.probability_tolerance_ppm
        and abs(canonical_total - 1.0) <= value.probability_tolerance_ppm / 1_000_000.0
    )
    if value.calibration_status == 1:
        _require(
            not value.calibration_domain
            and not value.HasField("calibration_profile")
            and not value.HasField("calibration_evaluation_receipt")
        )
    else:
        _require(
            value.calibration_status == 2
            and _opaque_id(value.calibration_domain)
            and value.HasField("calibration_profile")
            and value.HasField("calibration_evaluation_receipt")
        )
        _canonical_artifact(value.calibration_profile)
        _selections([value.calibration_evaluation_receipt])
    return value


def decode_source_verification(wire: bytes) -> HomewalkSourceVerification:
    """Decode a native producer assertion, not a qualified verification result."""
    return _decode_verification_profile(wire, VERIFICATION_VERSION, NATIVE_PROFILE)


def decode_aa9_source_verification(wire: bytes) -> HomewalkSourceVerification:
    """Decode only explicit aa9 assertion shape, not native execution or permission."""
    return _decode_verification_profile(wire, AA9_VERIFICATION_VERSION, AA9_NATIVE_PROFILE)


def decode_app_source_verification(wire: bytes) -> HomewalkSourceVerification:
    """Decode the explicit unsigned app assertion; installed provenance is separate."""
    value = _decode_verification_profile(wire, APP_VERIFICATION_VERSION, APP_NATIVE_PROFILE)
    _require(value.authentication == 1)  # Native NOT_CONFIGURED, not bridge provenance.
    return value


def decode_app_2271d48_source_verification(wire: bytes) -> HomewalkSourceVerification:
    """Decode only the explicit unsigned 2271d48 pairing, without source authority."""
    value = _decode_verification_profile(
        wire, APP_2271D48_VERIFICATION_VERSION, APP_2271D48_NATIVE_PROFILE
    )
    _require(value.authentication == 1)  # Native NOT_CONFIGURED; not export provenance.
    return value


def _decode_verification_profile(
    wire: bytes, version: str, profile: str, roles=tuple(range(1, 11))
) -> HomewalkSourceVerification:
    value = _decode_closed(wire, HomewalkSourceVerification)
    _require(
        value.contract_version == version and value.native_profile == profile,
        "unsupported_contract",
    )
    _require(_opaque_id(value.source_session_id) and value.imported_revision > 0)
    _require(value.HasField("verifier_artifact") and value.HasField("export_policy"))
    _canonical_artifact(value.verifier_artifact)
    _canonical_artifact(value.export_policy)
    _require(
        all(
            len(digest) == 32
            for digest in (
                value.archive_sha256,
                value.manifest_self_sha256,
                value.index_self_sha256,
                value.logical_root_sha256,
                value.content_merkle_root_sha256,
                value.final_merkle_root_sha256,
                value.tree_sha256,
                value.seal_receipt_sha256,
                value.verification_receipt_sha256,
            )
        )
        and value.archive_byte_count > 0
        and value.authentication in (1, 2)
        and list(value.verified_aspects) == [1, 2, 3, 4]
        and len(value.documents) == len(roles)
    )
    seen = set()
    for role, document in zip(roles, value.documents, strict=True):
        _require(
            document.role == role
            and document.HasField("source")
            and len(document.exact_sha256) == 32
            and document.byte_count > 0
        )
        _selections([document.source])
        key = (document.source.event_id, document.source.evidence_ref_ordinal)
        _require(key not in seen)
        seen.add(key)
    archive = value.documents[0]
    _require(
        archive.exact_sha256 == value.archive_sha256
        and archive.byte_count == value.archive_byte_count
    )
    _selections([member.source for member in value.members])
    members = {}
    documents = {
        (document.source.event_id, document.source.evidence_ref_ordinal): (
            document.exact_sha256,
            document.byte_count,
        )
        for document in value.documents
    }
    for member in value.members:
        _require(
            member.HasField("source")
            and _opaque_id(member.manifest_artifact_id)
            and len(member.exact_sha256) == 32
            and member.byte_count > 0
        )
        identity = (member.exact_sha256, member.byte_count)
        _require(members.setdefault(member.manifest_artifact_id, identity) == identity)
        key = (member.source.event_id, member.source.evidence_ref_ordinal)
        _require(key not in documents or documents[key] == identity)
    return value


def decode_personal_source_verification(wire: bytes) -> HomewalkSourceVerification:
    """Decode only the personal pair; installed policy and current permission are separate."""
    return _decode_personal_verification(
        wire, PERSONAL_VERIFICATION_VERSION, PERSONAL_NATIVE_PROFILE
    )


def decode_personal_b830c82_source_verification(wire: bytes) -> HomewalkSourceVerification:
    """Decode only the exact b830 personal pair; this grants no runtime authority."""
    return _decode_personal_verification(
        wire, PERSONAL_B830C82_VERIFICATION_VERSION, PERSONAL_B830C82_NATIVE_PROFILE
    )


def decode_personal_bounded_source_verification(wire: bytes) -> HomewalkSourceVerification:
    """Decode the exact bounded pair; installed policy and current authority remain separate."""
    return _decode_personal_verification(
        wire, PERSONAL_BOUNDED_VERIFICATION_VERSION, PERSONAL_BOUNDED_NATIVE_PROFILE
    )


def _decode_personal_verification(wire: bytes, version: str, profile: str):
    _preflight(wire, "personal_verification")
    value = _decode_verification_profile(
        wire,
        version,
        profile,
        (1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13),
    )
    _require(value.authentication == 1)
    return value


def decode_import_verification(wire: bytes, expected: ValidatedVerifiedImportRequest):
    """Check exact import/producer-assertion bindings, not admitted actor or truth."""
    value = decode_source_verification(wire)
    request = expected.request.import_request
    _require(
        value.source_session_id == request.source_session_id
        and value.imported_revision == request.imported_revision
        and value.archive_sha256 == request.source_package_sha256
        and value.documents[1].exact_sha256 == request.source_manifest_sha256
        and [member.source for member in value.members] == list(request.source_evidence)
        and all(
            document.source.event_id in request.source_event_ids for document in value.documents
        ),
        "digest_conflict",
    )
    return value
