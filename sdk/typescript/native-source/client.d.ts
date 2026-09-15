/**
 * Local draft HTTP response types, sourced from api/openapi.yaml components:
 * NativeIdentityExplanation, NativeIdentityCheck, NativeMeasurementExplanation,
 * NativeMeasurementSource, NativeMeasurementCandidate, NativeMeasurementArtifact,
 * NativeMeasurementArtifacts, NativeMeasurementRegion, NativeMeasurementInterval,
 * and ExactInspectorTime. These are HTTP JSON types, not protobuf bindings.
 *
 * Strings retain canonical UUID/hash/decimal wire values. Runtime validators enforce
 * lexical, byte, array and numeric bounds; TypeScript structural types cannot enforce
 * those limits or prohibit extra properties on already-bound objects.
 */
export interface ExactInspectorTime {
  seconds: string;
  nanos: number;
  rfc3339: string;
}

interface IdentityCandidate {
  candidate_id: string;
  external_identity_id: string;
}

export type NativeIdentityCheck = IdentityCandidate &
  (
    | {
        status: "CURRENT";
        observed_entity_id: string;
        resolved_entity_id: string;
        hypothesis_id: string;
        /** Equal to hypothesis_id after runtime validation. */
        review_hypothesis_id: string;
      }
    | {
        status: "NO_LONGER_CURRENT" | "REJECTED" | "UNRESOLVED";
        observed_entity_id: null;
        resolved_entity_id: null;
        hypothesis_id: null;
        review_hypothesis_id: string | null;
      }
    | {
        status: "UNAVAILABLE";
        observed_entity_id: null;
        resolved_entity_id: null;
        hypothesis_id: null;
        review_hypothesis_id: null;
      }
  );

export interface NativeIdentityExplanation {
  contract_version: "engram.native-identity-explanation/draft-v1";
  import_id: string;
  checked_at: ExactInspectorTime;
  canonical_observations_available: false;
  identity_checks: NativeIdentityCheck[];
}

export type NativeMeasurementArtifactKind =
  | "HOMEWALK_ARTIFACT_KIND_CLOCK_QUALIFICATION"
  | "HOMEWALK_ARTIFACT_KIND_FRAME_QUALIFICATION"
  | "HOMEWALK_ARTIFACT_KIND_WORLD_PROFILE";

export interface NativeMeasurementArtifact<
  Kind extends NativeMeasurementArtifactKind = NativeMeasurementArtifactKind,
> {
  kind: Kind;
  hash_profile: "HOMEWALK_HASH_PROFILE_SHA256_EXACT_BYTES";
  artifact: { name: string; version: string; content_hash: string };
}

export interface NativeMeasurementArtifacts {
  clock: NativeMeasurementArtifact<"HOMEWALK_ARTIFACT_KIND_CLOCK_QUALIFICATION">;
  frame: NativeMeasurementArtifact<"HOMEWALK_ARTIFACT_KIND_FRAME_QUALIFICATION">;
  quality: NativeMeasurementArtifact<"HOMEWALK_ARTIFACT_KIND_WORLD_PROFILE">;
}

export interface NativeMeasurementCandidate {
  source_session_id: string;
  source_package_sha256: string;
  /** Positive canonical uint64 decimal string; never a JS number. */
  imported_revision: string;
  candidate_batch_event_id: string;
  candidate_batch_sha256: string;
  external_candidate_id: string;
  candidate_sha256: string;
}

export interface NativeMeasurementRegion {
  coordinate_frame: string;
  min_x_m: number;
  min_y_m: number;
  min_z_m: number;
  max_x_m: number;
  max_y_m: number;
  max_z_m: number;
}

export interface NativeMeasurementInterval {
  start: ExactInspectorTime;
  end: ExactInspectorTime | null;
}

export interface NativeMeasurementSource {
  event_id: string;
  actor_id: string;
  event_wire_sha256: string;
  measurement_contract_version: "engram.homewalk-observation-measurement/v1";
  candidate: NativeMeasurementCandidate;
  source_evidence: { event_id: string; evidence_ref_ordinal: number }[];
  source_frame: string;
  measured_at: ExactInspectorTime;
  measurement_valid_time: NativeMeasurementInterval;
  /** Unknown is null; explicit zero is the string "0". */
  clock_uncertainty_ns: string | null;
  subject_bounds: NativeMeasurementRegion | null;
  reference_bounds: NativeMeasurementRegion | null;
  subject_error_bound_m: number | null;
  reference_error_bound_m: number | null;
  clock_qualification: NativeMeasurementArtifacts["clock"];
  frame_qualification: NativeMeasurementArtifacts["frame"];
  quality_profile: NativeMeasurementArtifacts["quality"];
}

export interface NativeMeasurementExplanation {
  contract_version: "engram.native-measurement-explanation/draft-v1";
  import_id: string;
  checked_at: ExactInspectorTime;
  canonical_observations_available: false;
  validator_version: string;
  request_sha256: string;
  world_profile_sha256: string;
  source_policy_sha256: string;
  installed_measurement_artifacts: NativeMeasurementArtifacts;
  candidates: {
    candidate_id: string;
    verdict: "SUPPORT" | "CONTRADICT" | "UNKNOWN";
    /** Retained uppercase owner reason codes; no client qualification inference. */
    reasons: string[];
  }[];
  measurement_sources: NativeMeasurementSource[];
}

/** Throws on invalid responses or import mismatch; returns the validated input. */
export function validateNativeIdentityReport(
  payload: unknown,
  expectedImport?: string | null,
): NativeIdentityExplanation;
/** Throws on invalid responses or import mismatch; returns the validated input. */
export function validateNativeMeasurementReport(
  payload: unknown,
  expectedImport?: string | null,
): NativeMeasurementExplanation;
/** Loopback-only read. Capability stays in its header; rejects redirects and oversized bodies. */
export function openNativeIdentityReport(
  apiBase: string,
  importId: string,
  capability: string,
  fetcher?: typeof globalThis.fetch,
  signal?: AbortSignal | null,
): Promise<NativeIdentityExplanation>;
/** Same current-authority transport contract as the identity read. */
export function openNativeMeasurementReport(
  apiBase: string,
  importId: string,
  capability: string,
  fetcher?: typeof globalThis.fetch,
  signal?: AbortSignal | null,
): Promise<NativeMeasurementExplanation>;

/** Canonical attributed teaching; neither a Belief nor a physical observation. */
export interface NativeHumanTeaching {
  contract_version: "engram.native-human-teaching-read/draft-v1";
  import_id: string;
  assertion_event_id: string;
  claim_id: string;
  subject_entity_id: string;
  predicate: "normal_location";
  place_entity_id: string;
  claim_status: "PROPOSED";
  proposer_type: "HUMAN";
  source_event_id: string;
  proposed_by_actor_id: string;
  valid_from: ExactInspectorTime;
  valid_until: ExactInspectorTime | null;
  recorded_at: ExactInspectorTime;
  initial_confidence: number;
  /** Exact binary64 bits, including the sign of zero after JSON number serialization. */
  initial_confidence_ieee754_hex: string;
  independently_observed: false;
  source_evidence: {
    event_id: string;
    reference_ordinal: number;
    evidence_path: string;
  }[];
}
export function validateNativeHumanTeaching(
  payload: unknown,
  expectedImport?: string | null,
  expectedAssertion?: string | null,
): NativeHumanTeaching;
/** A fresh authorized loopback read on every invocation; no retained answer or credential cache. */
export function readNativeHumanTeaching(
  apiBase: string,
  importId: string,
  assertionId: string,
  capability: string,
  fetcher?: typeof globalThis.fetch,
  signal?: AbortSignal | null,
): Promise<NativeHumanTeaching>;

/** Exact current, import-scoped MCAP selector metadata; no private source locator. */
export interface NativeSourceEvidence {
  contract_version: "engram.native-source-evidence/draft-v1";
  import_id: string;
  checked_at: ExactInspectorTime;
  canonical_observations_available: false;
  semantic_media_decoded: false;
  request_sha256: string;
  source_policy_sha256: string;
  event_id: string;
  event_wire_sha256: string;
  /** Canonical decimal zero through 255. */
  reference_ordinal: string;
  evidence_id: string;
  selector_profile: "mcap-log-time-channel-order-half-open-v0";
  content_sha256: string;
  file_bytes: string;
  privacy_class:
    | "PUBLIC"
    | "SITE_INTERNAL"
    | "PERSONAL"
    | "SENSITIVE_PERSONAL"
    | "RESTRICTED_OPERATIONAL"
    | "SAFETY_CRITICAL";
  topic: string;
  selection: {
    start_time_ns: string | null;
    end_time_exclusive_ns: string | null;
    frame_start: string | null;
    frame_end_exclusive: string | null;
  };
  messages: {
    message_ordinal: string;
    channel_message_ordinal: string;
    channel_id: string;
    log_time_ns: string;
    publish_time_ns: string;
  }[];
}

export function validateNativeSourceEvidence(
  payload: unknown,
  expected?: {
    import_id: string;
    event_id: string;
    reference_ordinal: string;
  } | null,
): NativeSourceEvidence;
/** Separate MemoryRead and evidence credentials, header-only; exact selector correlation. */
export function readNativeSourceEvidence(
  apiBase: string,
  importId: string,
  eventId: string,
  referenceOrdinal: string,
  memoryCapability: string,
  evidenceCapability: string,
  fetcher?: typeof globalThis.fetch,
  signal?: AbortSignal | null,
): Promise<NativeSourceEvidence>;
