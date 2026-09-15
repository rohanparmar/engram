import {
  openNativeIdentityReport,
  openNativeMeasurementReport,
  validateNativeIdentityReport,
  validateNativeMeasurementReport,
} from "../client.js";

declare const input: unknown;
const identity = validateNativeIdentityReport(input);
const measurement = validateNativeMeasurementReport(input, "import");
const identityRead: Promise<typeof identity> = openNativeIdentityReport(
  "http://localhost",
  "import",
  "capability",
);
const measurementRead: Promise<typeof measurement> =
  openNativeMeasurementReport(
    "http://localhost",
    "import",
    "capability",
    fetch,
    null,
  );
void identityRead;
void measurementRead;
const uncertainty: string | null =
  measurement.measurement_sources[0]!.clock_uncertainty_ns;
const revision: string =
  measurement.measurement_sources[0]!.candidate.imported_revision;
const canonical: false = measurement.canonical_observations_available;
void uncertainty;
void revision;
void canonical;
for (const check of identity.identity_checks) {
  if (check.status === "CURRENT") {
    const entity: string = check.resolved_entity_id;
    void entity;
  } else {
    const entity: null = check.resolved_entity_id;
    void entity;
  }
}
// @ts-expect-error exact uint64 wire values cannot be replaced by JS numbers
measurement.measurement_sources[0]!.clock_uncertainty_ns = 0;
// @ts-expect-error source explanations cannot claim canonical observations
measurement.canonical_observations_available = true;
// @ts-expect-error closed response has no authority field
measurement.authority_evaluated;
// @ts-expect-error explicit null is required rather than missing uncertainty
measurement.measurement_sources[0]!.clock_uncertainty_ns = undefined;
// @ts-expect-error public SDK does not expose UI rendering
import { renderNativeMeasurementReport } from "../client.js";

import {
  readNativeSourceEvidence,
  validateNativeSourceEvidence,
  readNativeHumanTeaching,
  validateNativeHumanTeaching,
} from "../client.js";
const teaching = validateNativeHumanTeaching(input);
const teachingRead: Promise<typeof teaching> = readNativeHumanTeaching(
  "http://127.0.0.1",
  "import",
  "assertion",
  "capability",
);
void teachingRead;
// @ts-expect-error a retained HUMAN teaching is not independent observation
teaching.independently_observed = true;
// @ts-expect-error native human teaching does not promote a Claim to a Belief
teaching.claim_status = "VERIFIED";
const evidence = validateNativeSourceEvidence(input);
const evidenceRead: Promise<typeof evidence> = readNativeSourceEvidence(
  "http://127.0.0.1",
  "import",
  "event",
  "0",
  "memory-capability",
  "evidence-capability",
);
void evidenceRead;
const ordinal: string = evidence.reference_ordinal;
const decoded: false = evidence.semantic_media_decoded;
const end: string | null = evidence.selection.end_time_exclusive_ns;
void ordinal;
void decoded;
void end;
// @ts-expect-error exact uint64 values never become JS numbers
evidence.messages[0]!.log_time_ns = 123;
// @ts-expect-error private source locators are not exposed
evidence.locator;
