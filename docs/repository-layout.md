# Repository layout

Engram starts as a modular monorepo. Directories communicate ownership and
language boundaries before they contain product logic.

| Path | Ownership |
|---|---|
| `crates/` | Rust edge kernel and deterministic core runtime |
| `python/` | Python model workers, validation, training, and evaluation |
| `adapters/` | Robot-specific adapters, including the C++ ROS 2 boundary |
| `services/` | Site deployables around the modular core |
| `ui/` | Next.js Inspector applications (target; current local UI is the zero-build Time-Travel Studio in `ui/inspector`) |
| `sdk/` | Public consumer and plugin SDKs |
| `proto/` | Hand-edited canonical EMP Protobuf sources |
| `db/` | Hand-edited database migrations and policies |
| `api/` | Hand-edited HTTP/OpenAPI contracts |
| `config/` | Hand-edited schemas and safe defaults |
| `gen/` | Generated Rust, Python, C++, and TypeScript artifacts only |
| `validators/` | Validator plugins and manifests |
| `model-plugins/` | Capability-scoped model adapters |
| `benchmarks/` | MemoryGym tracks, fixtures, and result schemas |
| `examples/` | Runnable examples and recorded demos |
| `deploy/` | Local orchestration and later site deployment assets |
| `tests/` | Cross-language, contract, integration, acceptance, and high-volume semantic property tests |
| `specs/` | Versioned public protocol and semantic specifications |
| `docs/` | Architecture, operations, decisions, and task evidence |

Generated files must be produced under `gen/<language>/`. They must never be
hand-edited or mixed into `crates/`, `python/`, `adapters/`, `sdk/`, or `ui/`.

The root `justfile` is the stable developer interface. Language-specific tools
may change behind it only when the corresponding task updates tests and the
engineering ledger.

`tests/property/` is a test-only Rust workspace boundary for randomized semantic
histories. It may depend on public Engram crates but must not become a production
API or database adapter. Its `claims/` and `beliefs/` directories own reviewed
regression fixtures and public-seam property tests; generated failure candidates
remain below `.cache/ci/property/` until a maintainer reviews and promotes the
minimized semantic JSON unchanged.

Large binary archives, video captures, 3D scene meshes, and model weights are
excluded via `.gitignore` and must never be committed directly or as split
chunks; attach release bundles to GitHub Releases or reference external
content-addressed artifacts by SHA-256 digest.
