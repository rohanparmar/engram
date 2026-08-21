# Local OpenAI-compatible VLM proposer

This bounded plugin turns one selected local image into at most one typed Engram
Claim proposal. The caller supplies an exact admitted source Event, Evidence
reference ordinal, Entity catalog, and predicate allowlist. The plugin accepts
only a loopback `http://.../v1/chat/completions` endpoint and emits
`engram.vlm-proposal-batch/v1` with disposition `PROPOSED_ONLY`.

The current observed fixture uses:

| Artifact | Exact identity | SHA-256 |
|---|---|---|
| llama.cpp runtime archive | `b10567`, `llama-b10567-bin-macos-arm64.tar.gz` | `eaaf50a46f0d3733c6a8bf7a7053ae08ca9289dfbdf502a4bc21b13c58f38548` |
| SmolVLM model | `ggml-org/SmolVLM-500M-Instruct-GGUF@72e986006ef53e37cdd3f6d4241c90b0f01df376`, `SmolVLM-500M-Instruct-Q8_0.gguf` | `9d4612de6a42214499e301494a3ecc2be0abdd9de44e663bda63f1152fad1bf4` |
| Vision projector | same repository and revision, `mmproj-SmolVLM-500M-Instruct-Q8_0.gguf` | `d1eb8b6b23979205fdf63703ed10f788131a3f812c7b1f72e0119d5d81295150` |

The observed runtime is the official llama.cpp
[`b10567` GitHub pre-release](https://github.com/ggml-org/llama.cpp/releases/tag/b10567)
at commit
[`d7fa69b7de2186b16c1024572273130d631038d7`](https://github.com/ggml-org/llama.cpp/commit/d7fa69b7de2186b16c1024572273130d631038d7).
The exact official
[`llama-b10567-bin-macos-arm64.tar.gz`](https://github.com/ggml-org/llama.cpp/releases/download/b10567/llama-b10567-bin-macos-arm64.tar.gz)
asset came from that release. Its immutable
[source tree](https://github.com/ggml-org/llama.cpp/tree/d7fa69b7de2186b16c1024572273130d631038d7)
uses the
[MIT license](https://github.com/ggml-org/llama.cpp/blob/d7fa69b7de2186b16c1024572273130d631038d7/LICENSE),
which permits redistribution when its copyright and permission notices are
retained; the official archive includes `llama-b10567/LICENSE`. Engram keeps
the archive ignored and does not redistribute it. Any future redistribution
must preserve that notice and complete review of applicable third-party
notices; upstream does not provide an exhaustive binary SBOM/notice mapping.

The model and projector are Apache-2.0 according to the
[original model card](https://huggingface.co/HuggingFaceTB/SmolVLM-500M-Instruct)
and the [official llama.cpp conversion](https://huggingface.co/ggml-org/SmolVLM-500M-Instruct-GGUF).
Weights and runtime binaries remain in the ignored `.cache/` tree; they are not
redistributed by Engram.

These model weights and this plugin are **unsupported by default**. The hashes
and license links above establish identity and permit review; they do not
authorize activation or redistribution. Before activation, a site-specific
human must approve the exact model license text and intended use. The plugin
also requires the legal, maintainer, publisher, digest, provenance,
compatibility, capability, isolation, and security review described in
`docs/security/threat-model.md`.

Start the verified local runtime after downloading and hash-checking those
artifacts and completing that human activation gate:

```bash
.cache/vlm/llama-b10567/llama-b10567/llama-server \
  --model .cache/vlm/models/smolvlm-500m-72e986006ef53e37cdd3f6d4241c90b0f01df376/SmolVLM-500M-Instruct-Q8_0.gguf \
  --mmproj .cache/vlm/models/smolvlm-500m-72e986006ef53e37cdd3f6d4241c90b0f01df376/mmproj-SmolVLM-500M-Instruct-Q8_0.gguf \
  --host 127.0.0.1 --port 18082 --ctx-size 4096
```

Then run the checked-in image and Entity context:

```bash
PYTHONPATH=python ./scripts/mise.sh exec -- uv run --frozen \
  python model-plugins/openai-compatible/propose.py \
  --endpoint http://127.0.0.1:18082/v1/chat/completions \
  --model-registry-id 019c8f20-0000-7000-8000-000000000010 \
  --model-id smolvlm-local \
  --model-version 72e986006ef53e37cdd3f6d4241c90b0f01df376+llama.cpp-b10567 \
  --model-sha256 9d4612de6a42214499e301494a3ecc2be0abdd9de44e663bda63f1152fad1bf4 \
  --vision-projector-sha256 d1eb8b6b23979205fdf63703ed10f788131a3f812c7b1f72e0119d5d81295150 \
  --image demo/fixtures/vlm/red-mug-on-blue-table.png \
  --media-type image/png \
  --source-event-id 019c8f20-0000-7000-8000-000000000020 \
  --evidence-reference-ordinal 0 \
  --context demo/fixtures/vlm/context.json \
  --timeout-seconds 120
```

The observed output is retained in
`tests/fixtures/model/smolvlm-red-mug-proposal.json`. The tiny model reported
the visible relation `blue table supports red ceramic mug` with confidence
`1` part per million. Engram preserves that uncalibrated value; it does not
inflate confidence or materialize a Belief.

`strict` in the llama.cpp request is not trusted as enforcement. Engram parses
and bounds the response again, permits only supplied Entity IDs and predicates,
rejects unknown fields or repeated propositions, and allows one repair retry.
The successful attempt's effective prompt hash and normalized admitted-output
hash are recorded. The Rust boundary requires every model, artifact, input,
prompt, schema, Event, Evidence, Entity, and predicate identity to match a
trusted request contract, then recomputes the output hash. Run the offline
contract suite with `just vlm-proposer-test`.
