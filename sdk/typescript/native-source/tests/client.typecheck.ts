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
