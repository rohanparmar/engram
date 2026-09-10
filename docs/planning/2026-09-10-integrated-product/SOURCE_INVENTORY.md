# Planning source inventory and validation

Date: 10 September 2026. Scope: new specification/planning artifacts only.

## Baselines

- Local Engram main: `8488338cd957e4026722558edaf4d3eb5f3de21a`.
- Delivered implementation evidence: `3efe9691bd0848f99db1f8853d0d029eab524277`.
- Unmerged candidate: `a7d5353791de4787249bcf8d3da817b73c150025`.
- Native source comparison: `dimensionalOS/dimos@3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`.
- Native bundle historical Engram baseline: `6bffec78cd6a8323bb2131a4e43cf61929e9b77a`.

## Native bundle byte verification

Source directory: [engram_native_dimos_spec_2026-09-07 — retained archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz). All 55 files were inventoried. All 54 content entries match the supplied SHA-256 manifest; no missing or unlisted files were found. The manifest excludes itself; its current hash is recorded below independently. This was a direct read/hash/JSON inventory check, not execution of the supplied validator or upstream source audit.

The supplied tooling receipts are historical structural checks. In particular, the old validation receipt reports the manifest was not present at that earlier stage; this new check verifies the manifest now supplied without rewriting the old receipt. No hash in this document is an Event/procedure canonical hash or a qualified robot/model result.

| Native source file | Bytes | SHA-256 |
|---|---:|---|
| [CAPABILITY_CATALOG.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `CAPABILITY_CATALOG.md`) | 97826 | `b32308c792fdf8cca96fdadee0e62565474309e04aeb3c4741eee584accaf394` |
| [CODING_AGENT_START_HERE.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `CODING_AGENT_START_HERE.md`) | 5294 | `a2162cd1b9046335aa5908b357a333bc146564f45c3dafe1630298c0b50f709e` |
| [MANIFEST.sha256.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `MANIFEST.sha256.json`) | 5682 | `968b467356c4c4b11685a7c851c879c6ef6b9cbb1692185ee8f9c560bce83a33` |
| [MASTER_SPEC.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `MASTER_SPEC.md`) | 77921 | `e85e91e9c82855e503fc28c24e94a86bd1833f641b5c8cc65f331a914c07d650` |
| [README.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `README.md`) | 3917 | `9df73123d3aa62ff43840932615c02f9a95b776cf6c866c6df6b9602af581161` |
| [SOURCES.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `SOURCES.md`) | 9225 | `4027641a3fd56429b91873e65ff2fb230c37d7b000dc99086c82d3b6f8fc0550` |
| [acceptance/scenarios.jsonl — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `acceptance/scenarios.jsonl`) | 34541 | `765d0b8636cbe673e1c0dfca37079130a9a9f68b82cb046d0d78ae280aeef57c` |
| [baseline.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `baseline.json`) | 975 | `a158854b1eb4bad6c1c926e786c714ff3074b131d8f562b04727732b90afae6a` |
| [capabilities.jsonl — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `capabilities.jsonl`) | 162002 | `345b3e2fbd82dc957c8d57ed56fd4f7bdedf64a042383aabde6326f09923cc4b` |
| [dependency_register.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `dependency_register.json`) | 3655 | `92454ce55cb50f9c1096eebae124e61527ecb83a221b500ddf8a6a7ae16ef581` |
| [docs/01_SCOPE_AND_AUDIT.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/01_SCOPE_AND_AUDIT.md`) | 6180 | `806c6089e820d0d79e9b7051b8c5f9ac14aa682554083d1e4b3f8bc1f88635a0` |
| [docs/02_ARCHITECTURE.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/02_ARCHITECTURE.md`) | 6855 | `3e2f91c683532b50a799b6d4aad7d04b9d5807c436061b629d65d86eb21cc2db` |
| [docs/03_RUNTIME_IO.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/03_RUNTIME_IO.md`) | 7169 | `94b08f7fcf463ea0eeeb821e3dd8a3437a51a1d8a9883ec409f2b4f9f952ce68` |
| [docs/04_SENSING_PERCEPTION_MAPPING.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/04_SENSING_PERCEPTION_MAPPING.md`) | 6250 | `32cca65d7617fe016ff057f17b5a69deaf9b9990fd638c1c0ed673cbd3a6e15f` |
| [docs/05_CONTROL_NAVIGATION_MANIPULATION.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/05_CONTROL_NAVIGATION_MANIPULATION.md`) | 7460 | `95708f5313cfdc76eb2bf5cdf173ebc16b7eeefee1946434202ae08b694795fd` |
| [docs/06_MEMORY_AGENTS_DATA.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/06_MEMORY_AGENTS_DATA.md`) | 7135 | `6e8b1765e24f3e5143c5520c9f3405ec044c89e48735ec757c7160aabab35b85` |
| [docs/07_WEB_TELEOP_FLEET.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/07_WEB_TELEOP_FLEET.md`) | 6552 | `d0039536cb8295644fed9ac3cf410aff86cea79d18b08d812d58868b197a1945` |
| [docs/08_HARDWARE_SIMULATION.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/08_HARDWARE_SIMULATION.md`) | 5539 | `4355f95c9f47e9cfdb7d686f4f2570c37da10435395795e4a411c43e2b03f2c2` |
| [docs/09_INTERFACES.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/09_INTERFACES.md`) | 7639 | `50bbccac3489cbcd0a8b82aa375172c250f362cec72f78fa09c713a913ba00b8` |
| [docs/10_ACCEPTANCE.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/10_ACCEPTANCE.md`) | 5415 | `684ba87d7e8144aef095939a21c432eb1644a3675edffd6bafb90741a2dc25b0` |
| [docs/11_EXECUTION_PLAN.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/11_EXECUTION_PLAN.md`) | 5614 | `3817cacb049cf00abea7e9193a3b72a07b8d92a70d54853106bc629e66c9bc3a` |
| [docs/12_LICENSE_SECURITY_OPERATIONS.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `docs/12_LICENSE_SECURITY_OPERATIONS.md`) | 4810 | `5dd49b1022f99e3d856cba47efa23fcee1624846cea26f7cc46ff5ab8b2fd09a` |
| [evidence/bundle_validation.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `evidence/bundle_validation.json`) | 1036 | `7df6f3466f047ae3acaf80ee1df6da14ff567857757a491e52a36efd381c6346` |
| [evidence/tooling_tests.txt — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `evidence/tooling_tests.txt`) | 1191 | `90cc3a9f65e2df11ab00851fb6676682735090c2673d7a3c703bfb14e630cb47` |
| [examples/APPLICATION_RECIPES.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `examples/APPLICATION_RECIPES.md`) | 3584 | `bef135f15e280ce0b0c0c4008b66d0da463907fa7bc8df5ac3bfd5e9068dcb4b` |
| [examples/invalid_effect_module.example.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `examples/invalid_effect_module.example.json`) | 1050 | `b50060967c0738f37da2ad9bfbbefcca72a1aa129b599492273dba76a9b7b851` |
| [examples/module_manifest.example.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `examples/module_manifest.example.json`) | 1051 | `a422610632a5f90c9ff884e1a5a3703f101dd4d50afc468793346b495c3c07ab` |
| [parity/REGISTRY_INDEX.md — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `parity/REGISTRY_INDEX.md`) | 28650 | `0df333df33f0f3d3fc41a7cedd1a696c7c9da9d90b9e8940d95187e31db16e42` |
| [parity/hardware_matrix.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `parity/hardware_matrix.json`) | 23487 | `568fb4e1f0fa8944e8f3cd388ffab6f9ddd88315a4b9ea4ad734bc0254ae6373` |
| [parity/registry_parity.jsonl — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `parity/registry_parity.jsonl`) | 723555 | `7a414d2be35b0e89548400f64437ee139f92e1f3a50b749b1513d6af9527d514` |
| [parity/registry_seed.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `parity/registry_seed.json`) | 8761 | `ccdef2e6f4451e5296d17d66daa5a041714e74f50949d49e62a7bd6e1abc9a62` |
| [parity/source_coverage_rules.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `parity/source_coverage_rules.json`) | 3417 | `a57377632bc508465822c38dbfa4b0ada50a2e21b6a1a3c27effbc2177b964ae` |
| [parity/source_dispositions.example.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `parity/source_dispositions.example.json`) | 162 | `c41503e79f930b56c01aa7cedff4a6121ca269eb63843c0e9d8dbf09c76399a7` |
| [schemas/ApplicationManifest.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/ApplicationManifest.schema.json`) | 4490 | `a058fa9bffe89970e4b1b993450226895d4bc28d3582ed8308674e70f1bf68c4` |
| [schemas/CommandEnvelope.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/CommandEnvelope.schema.json`) | 2726 | `f928bd7d451c203defb14bf221b734ce9472f155a931466b5b4e62bee123698e` |
| [schemas/CommandReceipt.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/CommandReceipt.schema.json`) | 3266 | `76979c87ac4c40b4ab8ef21cff723a16a7b14ad954744575ddc3e0f5f0c39e44` |
| [schemas/ControlLease.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/ControlLease.schema.json`) | 2872 | `667b7d8b3c30c150251d0c2af9adc70bb6eb45b9d9eb87a0c58c609ae16aa20f` |
| [schemas/DatasetManifest.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/DatasetManifest.schema.json`) | 3423 | `ca98909d0f5c8ec248571b0c00f14d541173934d79b05e36ac7d30abd0c5776a` |
| [schemas/MapArtifact.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/MapArtifact.schema.json`) | 3488 | `0123cbe249afe41a58cca9a123169021995e21cf5dd2acf391ee27210954c6c4` |
| [schemas/ModelArtifact.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/ModelArtifact.schema.json`) | 3070 | `5819c5a8b9f8649c6c7602cfb7b93b6c419371be339c840be13d33712abcae05` |
| [schemas/ModuleManifest.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/ModuleManifest.schema.json`) | 5010 | `6391228fba5433c0ec9c96d0d4f428690e4062d7aa9951ddda705857b93db52b` |
| [schemas/QualificationReceipt.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/QualificationReceipt.schema.json`) | 3569 | `312515275f9086453eaab57a75b1613b277570638858c3cd7e9c5231d777c245` |
| [schemas/README_INDEX.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/README_INDEX.json`) | 786 | `189991ffed3e5a8bba5131d7611dd01391499c1a342e73b5c75ea8e201518036` |
| [schemas/SampleHeader.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/SampleHeader.schema.json`) | 3592 | `ea2852f236194a916d20ba18bf826b357c4afbeb07d4f305d7a5d8c87310d305` |
| [schemas/ScenePackage.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/ScenePackage.schema.json`) | 5196 | `bd519f0048ee8c122a8f4ab9eb4eb708ac8972f5a1f8279715106d526a4a4c1b` |
| [schemas/SkillManifest.schema.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/SkillManifest.schema.json`) | 2518 | `4e43b5d9b1faed2c6b4274b23e81d6bf7a9207023b2802e4af0d2981cf22a58e` |
| [schemas/openapi.native-draft.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `schemas/openapi.native-draft.json`) | 85217 | `f8aff6802f04d5b7ed16ab5bf67a4e0eab5a8f82b7e75f1b79758940eb694a95` |
| [source_register.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `source_register.json`) | 21420 | `22edb0d8c2d7c2bd58e8788ab5af4860b5271186c37a9c7ad86ba30d2cf25c09` |
| [tasks/agent_tasks.jsonl — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `tasks/agent_tasks.jsonl`) | 523080 | `dc64f4ad36ac91217839d6d7484bb9004a57e1ec219d7a1018d4427417d143c8` |
| [tasks/build_order.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `tasks/build_order.json`) | 4614 | `667a5562d39eb3b477d390b3106f1533f7dddad52991812f6c1455d253ae288d` |
| [tasks/lanes.json — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `tasks/lanes.json`) | 759 | `f153cb0549e2f7d1c6743e4ab75eb87163f76074552e5031a64e2c87ad1715e2` |
| [tools/audit_upstream.py — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `tools/audit_upstream.py`) | 7094 | `c9998c20a72d5d54f1c310da32cd588ddeedbaf35a0673fa02b294b236508907` |
| [tools/requirements.txt — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `tools/requirements.txt`) | 20 | `4046ca1e3a64f4ea791fb4fb3d8566242086ff1c8e2431e2c349e1052ffc6ba0` |
| [tools/test_tooling.py — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `tools/test_tooling.py`) | 2706 | `0a6106977dc95db8b70e2d2f80e9fe2d8c1114803f1c2c881e2204bdf875ccb8` |
| [tools/validate_bundle.py — archive](../../campaigns/native-runtime/sources/native-dimos-spec-20260907.tar.gz) (member `tools/validate_bundle.py`) | 7789 | `67aa5f9f1be42093c6c27f3c7879206584987a7b2a00aef340406b95cf90c4f8` |

## Existing Engram sources preserved

These are the principal prior normative/planning inputs. All remain at their original paths. This inventory records supplied bytes; linked task reports and branch-specific evidence are cited in the companion current-state audit.

| Prior source | SHA-256 |
|---|---|
| [AGENTS.md](https://github.com/rohanparmar/engram/blob/9e93795/AGENTS.md) | `16e71af2ff687fd05b3dff55eaafbdf0f27d0c49f47cf04ee5f844c1fb34b0fe` |
| [Engram_Product_Spec_v1.0.md](https://github.com/rohanparmar/engram/blob/9e93795/Engram_Product_Spec_v1.0.md) | `d8782427a06463906bcadc0ca296aeb765be49e0e46fc48320a5f1359ccaf5c2` |
| [Engram_Requirements_v1.0.yaml](https://github.com/rohanparmar/engram/blob/9e93795/Engram_Requirements_v1.0.yaml) | `d71ac039d487aa8b448d57f5de6fc70e38c0e988d1eb9b17aaa2a40e87bfdd57` |
| [Engram_Agent_Task_Graph_v1.0.yaml](https://github.com/rohanparmar/engram/blob/9e93795/Engram_Agent_Task_Graph_v1.0.yaml) | `e05cd77b6bbda314a03e3e7e73850bb2d8e1aedbd8668bd5d4ceca1a83addf5b` |
| [docs/glossary.md](../../glossary.md) | `2ad740b7d722ca368b012c3363973b39431a889e51cfbf09cdb41daf41221b94` |
| [docs/agents/domain.md](../../agents/domain.md) | `f734147e9eaf0b2e50b96c23a0f0a66769437972247d5fb7db704e29874fa2e4` |
| [docs/agents/issue-tracker.md](../../agents/issue-tracker.md) | `5201c5435bd4c8cdfd67707f433cda67d6061229e115e2bcf4392976e3e567d4` |
| [docs/campaigns/persistent-memory/APPROVALS.md](../../campaigns/persistent-memory/APPROVALS.md) | `4001650d7a5b1a59dfe116b5c65a0eb50c1b97437c7b49bcf9b3ff78430e4bd4` |
| [docs/campaigns/persistent-memory/RECONCILIATION.md](../../campaigns/persistent-memory/RECONCILIATION.md) | `307f10f4071129dccb0c6ff3dec91cc5ef394a7833f8f35e58c2f99bc3801bb4` |
| [docs/campaigns/persistent-memory/REQUIREMENT_DELTA_3efe969.md](../../campaigns/persistent-memory/REQUIREMENT_DELTA_3efe969.md) | `6a613a10c540e92a7eec056c262dd8e4b537152575780b1efb3e900c0b867050` |
| [docs/campaigns/persistent-memory/HOMEWALK_HANDOFF.json](../../campaigns/persistent-memory/HOMEWALK_HANDOFF.json) | `d390f7f55c3f6e80380b14d2748b5651fd0d8b3672de8074ea0fe5879a4f2511` |
| [docs/task-reports/E-03-native-gate-3efe969.md](../../task-reports/E-03-native-gate-3efe969.md) | `8da1c7f7ff92dcbc3adf769eb9df513b0cf9319724012d3b4dc7c886318257ee` |
| [docs/campaigns/persistent-memory/sources/ACCEPTANCE_MATRIX.md](../../campaigns/persistent-memory/sources/ACCEPTANCE_MATRIX.md) | `0d2dff0f0da6dc4a4bb4414d28ede505a291ce92e2dd4239ddcb1901c8f272ad` |
| [docs/campaigns/persistent-memory/sources/BUILD_ORDER.md](../../campaigns/persistent-memory/sources/BUILD_ORDER.md) | `0a3a63654af59321fbffb0ccf133884c33e1bdda0a48389eb483a1f28eb82098` |
| [docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl](../../campaigns/persistent-memory/sources/DEMO_TASKS.jsonl) | `134d24b982dcf28cbe35e73fb887bb856dc867f59997025519a0c447054ce446` |
| [docs/campaigns/persistent-memory/sources/IMPLEMENTATION_SPEC.md](../../campaigns/persistent-memory/sources/IMPLEMENTATION_SPEC.md) | `1400afc684bc7a8afb97caf8457856c848890a4a1421a9dbcff91392d16f015e` |
| [docs/campaigns/persistent-memory/sources/INTERFACES.md](../../campaigns/persistent-memory/sources/INTERFACES.md) | `e14230d4c6d8bc6d476bdd9bea359bd634ce7485556387667a6b55f55241e6b1` |
| [docs/campaigns/persistent-memory/sources/MANIFEST.json](../../campaigns/persistent-memory/sources/MANIFEST.json) | `c22584dcd6237d2210060b3bcd764d1903e9c144b48dbba16737e0044fa5a146` |
| [docs/campaigns/persistent-memory/sources/README.md](../../campaigns/persistent-memory/sources/README.md) | `a66b78cbcee6d50db46053577d1ad26f3ae1dfb1e37d83f357a0e5b6ddf17b8a` |
| [docs/campaigns/persistent-memory/sources/SOURCE_AUDIT.md](../../campaigns/persistent-memory/sources/SOURCE_AUDIT.md) | `e1cee7f8382d0c77736b1bd8a87f3f4ad04138adbe9ec85a9339084e2644dba3` |
| [docs/campaigns/persistent-memory/sources/TASK_SCHEMA.json](../../campaigns/persistent-memory/sources/TASK_SCHEMA.json) | `48be3e7345d679edf20918a21e71c2988a75ff2ebb002efcd4f7998abb9bc5c5` |
| [docs/campaigns/persistent-memory/sources/VALIDATION_REPORT.json](../../campaigns/persistent-memory/sources/VALIDATION_REPORT.json) | `6372fd0b0bc86b0f4e47ab4962df921fd56aa895c117c87819cf8be7bb323487` |
| [docs/campaigns/persistent-memory/sources/validate_demo_bundle.py](../../campaigns/persistent-memory/sources/validate_demo_bundle.py) | `dc1213f662a6b61542afa7bb0cbf6cf296cd539cd1203c93fd1955c3e704dd5c` |

## Reading coverage and source confidence

- Native bundle: all 55 files read by the native requirements reviewer, including full narrative, all capability/task/scenario/registry rows, hardware/source/dependency registers, schemas/OpenAPI, examples and tooling source. The main document body and twelve chapter files are equivalent after removing blank lines/separators; the companion native analysis records that check.
- Previous Homewalk build-out: full implementation specification, acceptance matrix, interfaces and all 304 implementation/acceptance clauses across 52 tasks were read; all A01–A20 cases are retained.
- Canonical Engram: all 57 requirements, all 172 task identities/statuses/milestone memberships, original milestone gates, locked decisions and relevant architecture, safety, authorization and domain sections were reconciled. This is not a new line-by-line audit of all 11,192 lines of original prose or every task implementation block.
- Current implementation: local git/main/candidate identities, source seams and durable reports were inspected. No new product test result or remote branch freshness is inferred.
- External upstream/vendor/API/license assertions are treated as claims in the supplied frozen specification, not newly verified current facts. Full source census and per-artifact review remain R0 obligations; no legal clearance or physical support is claimed here.

## Planning validation boundary

Performed during preparation: read-only file/git inventory; SHA-256 equality for the complete supplied bundle; JSON/JSONL counts and direct dependency inspection; all-source-ID coverage checks in the new crosswalks; independent document reviews; local link/path and additive-diff checks at finalization.

Not run: supplied bundle validator/tool tests, upstream census, `just fmt`, `just lint`, `just test`, database/persistence/runtime/model/physics/hardware suites. No product implementation was changed; these planning documents do not create a new implementation acceptance receipt. Historical passing/failing test results are explicitly attributed to their original revisions.

No original document, code, accepted schema, generated binding, migration, dependency or task status is modified by this inventory. It is a new Markdown artifact; no implementation scripts were added.

### Final observed planning checks

- Eight new Markdown documents; all 115 local Markdown link targets resolve.
- The native analysis contains every one of the 206 capability IDs, 225 task IDs and 57 scenario IDs; no missing IDs in those coverage checks.
- The previous-build-out crosswalk contains all 52 campaign task IDs and 57 canonical requirement IDs; the source campaign contains 304 implementation/acceptance clauses. Canonical task coverage is represented by exhaustive milestone ranges rather than 172 repeated rows.
- All 54 supplied content hashes still match at final validation. The 55th file is the manifest itself, independently recorded above.
- Independent review hashes match the final product specification and delivery plan. The seven recorded review findings are closed at those exact hashes.
- `git diff HEAD --name-only` reports no tracked changes; HEAD remains `8488338`. Only the new planning directory is untracked. Nothing was staged or committed.
- These checks validate planning provenance, coverage and document consistency. They do not validate the proposed implementation, forecast accuracy, devices or product behavior.

## Portable source retention

Original planning bytes and the complete supplied native bundle are retained in verified archives. See [portability and original hashes](PORTABILITY.md); archive links above name their exact member paths.
