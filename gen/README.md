# Generated artifacts

Language bindings and other generated outputs are written below this directory.
They are reproducible artifacts and must never be hand-edited.

`manifest.sha256` covers every generated language file. `just proto` recreates
the four language directories and the manifest from the locked BSR generators;
`just proto-check` proves a second generation is byte-identical and rejects
manual edits or outputs outside `gen/{rust,python,cpp,typescript}`.

Generated code references language runtimes but does not package them. Matching
runtime dependency selection belongs to the consuming workspace and later SDK
tasks. The M0-004 gate performs dependency-free syntax parsing for Rust, Python,
Python stubs, and TypeScript plus structural C++ include checks; it does not
claim runtime imports or linkage. Do not place handwritten module glue inside a
generator output directory: `clean: true` intentionally removes it.
