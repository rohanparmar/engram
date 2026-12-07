# Portable planning references

The original eight planning documents are retained byte-for-byte in the original planning archive (`docs/campaigns/native-runtime/sources/planning-original-20260910.tar.gz`). Their original SHA-256 hashes and byte sizes are recorded in the planning manifest (`docs/campaigns/native-runtime/sources/planning-original-20260910.manifest.json`).

The complete 55-file supplied Native/DimOS specification bundle is retained byte-for-byte in the native specification archive (`docs/campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz`), including its own original manifest. All member hashes and the archive hash are recorded in the native bundle manifest (`docs/campaigns/native-runtime/sources/native-dimos-spec-20260907.manifest.json`).

Repository references now use relative Markdown links. A reference labeled “archive” downloads the archive; its accompanying `member` identifies the original file inside it. Such links do not pretend to open individual archive members. Historical source paths in prose remain provenance, not portable links.

Every archive member was compared byte-for-byte against its original before any link edits. Archive member names are relative to the original source directory; archive metadata is normalized, while file bytes are unchanged. PRODUCT_SPEC.md and DELIVERY_PLAN.md were unchanged, including their SHA-256 hashes. Other edits only repair links and add this portability note; historical acceptance statements are not refreshed by archiving.

These archives preserve planning/specification material, not the DimOS source checkout or LFS model/data/scene payloads. Retention does not approve redistribution rights, promote proposed contracts, or prove implementation, hardware or model qualification. See portability provenance (`docs/campaigns/native-runtime/sources/PORTABILITY_PROVENANCE.json`) for the exact changed files and archive identities.

The strict MkDocs build subsequently identified11 links outside its documentation
root. References in the inventory/current-state audit and new RFC/task report
now point to the already-pushed `9e93795` GitHub source revision. Original planning
bytes remain archived; PRODUCT_SPEC.md and DELIVERY_PLAN.md are still unchanged.
This corrects site portability without weakening strict link checks.
