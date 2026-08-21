#!/usr/bin/env python3
"""Run the bounded local OpenAI-compatible Engram VLM proposer."""

from __future__ import annotations

import argparse
import json
import sys
from dataclasses import asdict
from pathlib import Path
from uuid import UUID

from engram.proposers.vlm import (
    EntityRef,
    OpenAICompatibleVlm,
    ProposalRequest,
    VlmConfig,
    VlmError,
)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--endpoint", required=True)
    parser.add_argument("--model-registry-id", type=UUID, required=True)
    parser.add_argument("--model-id", required=True)
    parser.add_argument("--model-version", required=True)
    parser.add_argument("--model-sha256", required=True)
    parser.add_argument("--vision-projector-sha256", required=True)
    parser.add_argument("--image", type=Path, required=True)
    parser.add_argument("--media-type", required=True)
    parser.add_argument("--source-event-id", type=UUID, required=True)
    parser.add_argument("--evidence-reference-ordinal", type=int, required=True)
    parser.add_argument("--context", type=Path, required=True)
    parser.add_argument("--timeout-seconds", type=int, default=30)
    arguments = parser.parse_args()
    try:
        context_bytes = _bounded_read(arguments.context, 64 * 1024)
        context = json.loads(context_bytes)
        if not isinstance(context, dict) or set(context) != {"entities", "predicates"}:
            raise VlmError("INVALID_PROPOSAL_CONTEXT")
        entities = context["entities"]
        predicates = context["predicates"]
        if not isinstance(entities, list) or not isinstance(predicates, list):
            raise VlmError("INVALID_PROPOSAL_CONTEXT")
        request = ProposalRequest(
            image=_bounded_read(arguments.image, 16 * 1024 * 1024),
            media_type=arguments.media_type,
            source_event_id=arguments.source_event_id,
            evidence_reference_ordinal=arguments.evidence_reference_ordinal,
            entities=tuple(
                EntityRef(UUID(entity["entity_id"]), entity["label"])
                for entity in entities
                if isinstance(entity, dict) and set(entity) == {"entity_id", "label"}
            ),
            predicates=tuple(predicates),
        )
        if len(request.entities) != len(entities):
            raise VlmError("INVALID_PROPOSAL_CONTEXT")
        result = OpenAICompatibleVlm(
            VlmConfig(
                endpoint=arguments.endpoint,
                model_registry_id=arguments.model_registry_id,
                model_id=arguments.model_id,
                model_version=arguments.model_version,
                model_sha256=arguments.model_sha256,
                vision_projector_sha256=arguments.vision_projector_sha256,
                timeout_seconds=arguments.timeout_seconds,
            )
        ).propose(request)
    except (KeyError, TypeError, ValueError, OSError, json.JSONDecodeError, VlmError) as error:
        code = error.code if isinstance(error, VlmError) else "INVALID_PROPOSAL_INPUT"
        print(f"vlm proposal failed: {code}", file=sys.stderr)
        return 1
    print(json.dumps(asdict(result), default=str, separators=(",", ":"), sort_keys=True))
    return 0


def _bounded_read(path: Path, limit: int) -> bytes:
    if not path.is_file() or path.stat().st_size > limit:
        raise VlmError("INVALID_PROPOSAL_INPUT")
    return path.read_bytes()


if __name__ == "__main__":
    raise SystemExit(main())
