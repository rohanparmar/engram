"""Ergonomic high-level Python SDK wrapping Rust PyO3 `_engram_native` or hardened `PythonFallbackKernel`."""

from __future__ import annotations

import datetime as _dt
import json
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from ._native import get_native_kernel_class
from .crypto import canonical_json, hash_canonical, valid_hex_digest
from .kernel import (
    DEGRADED_ORDER,
    PythonFallbackKernel,
    normalize_degraded_mode,
    normalize_risk_class,
)

_KNOWN_DEGRADED_INPUTS = frozenset(
    {
        "NORMAL",
        "OFFLINE_READY",
        "CAUTION",
        "VERIFY_ONLY",
        "ABSTAIN_PROTECTED",
        "SAFE_STOP_MEMORY",
        "FAIL_CLOSED",
    }
)


def _to_ns(ts: int | float | _dt.datetime | None) -> int | None:
    if ts is None:
        return None
    if isinstance(ts, _dt.datetime):
        return int(ts.timestamp() * 1_000_000_000)
    if isinstance(ts, float):
        return int(ts * 1_000_000_000) if ts < 1e12 else int(ts)
    return int(ts)


def _validate_and_reduce_validators(
    validators: list[dict[str, Any]] | None,
    base_mode: str,
) -> tuple[str, list[dict[str, Any]]]:
    """Strictly validate validator findings and compute monotonic DegradedMode floor (#9)."""
    mode = normalize_degraded_mode(base_mode)
    if not validators:
        return mode, []
    if not isinstance(validators, list):
        raise ValueError("validators must be a list of finding objects")

    cleaned: list[dict[str, Any]] = []
    for idx, finding in enumerate(validators):
        if not isinstance(finding, dict):
            raise ValueError(f"validators[{idx}] must be a dict")
        raw_mode = finding.get("degraded_mode")
        passed = finding.get("passed")
        if not isinstance(raw_mode, str) or raw_mode.strip().upper() not in _KNOWN_DEGRADED_INPUTS:
            raise ValueError(f"validators[{idx}] has missing or invalid degraded_mode: {raw_mode!r}")
        if not isinstance(passed, bool):
            raise ValueError(f"validators[{idx}] must include boolean `passed`")
        norm = normalize_degraded_mode(raw_mode)
        if not passed and DEGRADED_ORDER[norm] < DEGRADED_ORDER["CAUTION"]:
            norm = "CAUTION"
        if DEGRADED_ORDER[norm] > DEGRADED_ORDER[mode]:
            mode = norm
        cleaned.append(
            {
                "tier": str(finding.get("tier") or ""),
                "name": str(finding.get("name") or f"validator_{idx}"),
                "passed": passed,
                "degraded_mode": norm,
                "reasons": [str(r) for r in (finding.get("reasons") or [])],
            }
        )
    return mode, cleaned


class EngramClient:
    """Ergonomic embedded Engram client for Physical AI memory & authorization.

    Automatically uses Astra's compiled Rust PyO3 `_engram_native.NativeKernel` when
    installed, falling back cleanly to the hardened `PythonFallbackKernel` with identical
    fail-closed safety parity.
    """

    def __init__(
        self,
        db_path: str | Path | None = None,
        policy_cedar: str | None = None,
        robot_id: str = "yam-arm-01",
        *,
        backend: str = "auto",
    ) -> None:
        self.db_path = str(db_path) if db_path is not None else None
        self.robot_id = robot_id
        self._policy_cedar = policy_cedar
        self._decisions_cache: list[dict[str, Any]] = []

        native_cls = (
            get_native_kernel_class(include_workspace_build=(backend == "rust"))
            if backend in ("auto", "rust")
            else None
        )
        if backend == "rust" and native_cls is None:
            raise RuntimeError(
                "Requested backend='rust', but `_engram_native.NativeKernel` is not installed."
            )

        if native_cls is not None:
            self._kernel: Any = native_cls(
                db_path=self.db_path,
                policy_cedar=policy_cedar,
                robot_id=robot_id,
            )
            self.kernel_kind = "rust-pyo3"
        else:
            self._kernel = PythonFallbackKernel(
                db_path=self.db_path,
                policy_cedar=policy_cedar,
                robot_id=robot_id,
            )
            self.kernel_kind = "python-fallback"

    @property
    def raw_kernel(self) -> Any:
        return self._kernel

    def close(self) -> None:
        close_fn = getattr(self._kernel, "close", None)
        if callable(close_fn):
            close_fn()

    def __enter__(self) -> EngramClient:
        return self

    def __exit__(self, exc_type: Any, exc: Any, tb: Any) -> None:
        self.close()

    # -----------------------------------------------------------------------
    # Live Robot Control State (portable across Rust PyO3 & Python fallback)
    # -----------------------------------------------------------------------

    def set_estop(
        self,
        active: bool,
        *,
        robot_id: str | None = None,
        world_time_ns: int | float | _dt.datetime | None = None,
    ) -> None:
        """Record live hardware E-stop state inside the kernel."""
        rid = robot_id or self.robot_id
        wt = _to_ns(world_time_ns)
        if hasattr(self._kernel, "set_estop"):
            self._kernel.set_estop(bool(active), robot_id=rid, world_time_ns=wt)
            return
        self.register_predicate("EStopActive", {"type": "boolean"})
        self.observe(rid, "EStopActive", bool(active), robot_id=rid, world_time_ns=wt or time.time_ns())

    def set_guard_mode(
        self,
        mode: str,
        *,
        robot_id: str | None = None,
        world_time_ns: int | float | _dt.datetime | None = None,
    ) -> None:
        """Install live robot degraded-mode floor inside the kernel."""
        rid = robot_id or self.robot_id
        norm = normalize_degraded_mode(mode)
        wt = _to_ns(world_time_ns)
        if hasattr(self._kernel, "set_guard_mode"):
            self._kernel.set_guard_mode(norm, robot_id=rid, world_time_ns=wt)
            return
        self.register_predicate("GuardMode", {"type": "string"})
        self.observe(rid, "GuardMode", norm, robot_id=rid, world_time_ns=wt or time.time_ns())

    def set_manifest(
        self,
        digest: str,
        *,
        robot_id: str | None = None,
        world_time_ns: int | float | _dt.datetime | None = None,
    ) -> None:
        """Pin active robot manifest 64-hex digest inside the kernel."""
        if not valid_hex_digest(digest):
            raise ValueError("manifest digest must be a valid 64-character hex digest")
        rid = robot_id or self.robot_id
        wt = _to_ns(world_time_ns)
        if hasattr(self._kernel, "set_manifest"):
            self._kernel.set_manifest(digest, robot_id=rid, world_time_ns=wt)
            return
        self.register_predicate("ManifestDigest", {"type": "string"})
        self.observe(rid, "ManifestDigest", digest, robot_id=rid, world_time_ns=wt or time.time_ns())

    # -----------------------------------------------------------------------
    # Predicates, Observations, Corrections & Queries
    # -----------------------------------------------------------------------

    def register_predicate(self, name: str, schema: dict[str, Any] | str) -> None:
        schema_str = schema if isinstance(schema, str) else canonical_json(schema)
        self._kernel.register_predicate(name, schema_str)

    def observe(
        self,
        entity_id: str,
        predicate: str,
        value: Any,
        *,
        robot_id: str | None = None,
        confidence: float = 1.0,
        world_time_ns: int | float | _dt.datetime | None = None,
        evidence_hash: str | None = None,
        zone: str | None = None,
        metadata: dict[str, Any] | None = None,
    ) -> dict[str, Any]:
        wt = _to_ns(world_time_ns)
        if wt is None:
            wt = time.time_ns()
        raw = self._kernel.append_observation(
            entity_id,
            predicate,
            canonical_json(value),
            robot_id or self.robot_id,
            float(confidence),
            int(wt),
            evidence_hash,
            zone,
            canonical_json(metadata) if metadata is not None else None,
        )
        return dict(json.loads(raw))

    def correct(
        self,
        entity_id: str,
        predicate: str,
        value: Any,
        *,
        authority_id: str,
        reason: str,
        world_time_ns: int | float | _dt.datetime | None = None,
        supersedes_event_id: str | None = None,
    ) -> dict[str, Any]:
        wt = _to_ns(world_time_ns)
        if wt is None:
            wt = time.time_ns()
        raw = self._kernel.correct_belief(
            entity_id,
            predicate,
            canonical_json(value),
            authority_id,
            reason,
            int(wt),
            supersedes_event_id,
        )
        return dict(json.loads(raw))

    def query(
        self,
        entity_id: str,
        predicate: str,
        *,
        world_at: int | float | _dt.datetime | None = None,
        recorded_as_of: int | float | _dt.datetime | None = None,
    ) -> dict[str, Any]:
        raw = self._kernel.query_belief(
            entity_id,
            predicate,
            _to_ns(world_at),
            _to_ns(recorded_as_of),
        )
        return dict(json.loads(raw))

    def list_events(
        self, *, limit: int = 500, entity_id: str | None = None
    ) -> list[dict[str, Any]]:
        raw = self._kernel.list_events(int(limit), entity_id)
        return list(json.loads(raw))

    def list_decisions(self, *, limit: int = 500) -> list[dict[str, Any]]:
        if hasattr(self._kernel, "list_decisions"):
            return list(self._kernel.list_decisions(limit=limit))
        return list(self._decisions_cache[-limit:])

    # -----------------------------------------------------------------------
    # Live Executable Authorization vs Non-Executable Simulation (#2, #9)
    # -----------------------------------------------------------------------

    def authorize(
        self,
        action: str,
        *,
        target_entity: str | None = None,
        entity_id: str | None = None,
        predicate: str = "ProtectedObject",
        zone: str | None = None,
        risk_class: str | None = None,
        risk: str | None = None,
        robot_id: str | None = None,
        degraded_mode: str = "NORMAL",
        estop_active: bool | None = None,
        hardware_estop: bool = False,
        safety_verdict: str = "CLEAR",
        action_bytes_hex: str | None = None,
        frame_hashes: list[str] | None = None,
        manifest_digest: str | None = None,
        validators: list[dict[str, Any]] | None = None,
        policy_override: str | None = None,
        world_time_ns: int | float | _dt.datetime | None = None,
        record_time_ns: int | float | _dt.datetime | None = None,
        lease_ttl_ms: int | None = None,
        decision_id: str | None = None,
        persist: bool = True,
        preview_vla: bool = False,
        context: dict[str, Any] | None = None,
        metadata: dict[str, Any] | None = None,
    ) -> dict[str, Any]:
        # #2: Live executable authorization strictly forbids policy_override and historical record cuts
        if policy_override is not None:
            raise ValueError("policy_override is forbidden on live authorize(); use simulate()")
        if record_time_ns is not None:
            raise ValueError("record_time_ns is forbidden on live authorize(); use simulate()")

        resolved_entity = target_entity or entity_id or zone or "workspace"
        resolved_risk = normalize_risk_class(risk_class if risk_class is not None else risk)
        # #9: Strictly validate findings and propagate monotonic degraded floor BEFORE dispatch to Rust!
        effective_mode, cleaned_validators = _validate_and_reduce_validators(
            validators, degraded_mode
        )
        wt = _to_ns(world_time_ns)
        if wt is None:
            wt = time.time_ns()

        resolved_estop: bool | None = estop_active
        if hardware_estop or str(safety_verdict).upper() in ("EMERGENCY_STOP", "HARDWARE_DENIED"):
            resolved_estop = True

        merged_context: dict[str, Any] = dict(context or {})
        if metadata:
            for k, v in metadata.items():
                merged_context.setdefault(k, v)
        if cleaned_validators:
            merged_context["validators"] = cleaned_validators

        # Canonical Shared Contract #1 `LocalCommitRequest` fields (`deny_unknown_fields` safe)
        req: dict[str, Any] = {
            "action": action,
            "robot_id": robot_id or self.robot_id,
            "target_entity": resolved_entity,
            "risk_class": resolved_risk,
            "degraded_mode": effective_mode,
            "world_time_ns": int(wt),
            "frame_hashes": list(frame_hashes or []),
            "context": merged_context,
        }
        if action_bytes_hex is not None:
            req["action_bytes_hex"] = action_bytes_hex
        if resolved_estop is not None:
            req["estop_active"] = bool(resolved_estop)
        if manifest_digest is not None:
            req["manifest_digest"] = manifest_digest
        if lease_ttl_ms is not None:
            req["lease_ttl_ms"] = int(lease_ttl_ms)
        if zone is not None:
            req["zone"] = zone

        if self.kernel_kind != "rust-pyo3":
            req["predicate"] = predicate
            req["safety_verdict"] = safety_verdict
            req["validators"] = cleaned_validators
            req["persist"] = persist
            if decision_id is not None:
                req["decision_id"] = decision_id

        if preview_vla:
            if self.kernel_kind != "rust-pyo3":
                raise ValueError("VLA previews require rust-pyo3")
            raw = self._kernel.preview_vla_action(canonical_json(req))
        else:
            raw = self._kernel.authorize_action(canonical_json(req))
        receipt = dict(json.loads(raw))
        if persist and receipt["verdict"] != "READY":
            self._decisions_cache.append(receipt)
        return receipt

    def _finish_vla(
        self, proposal_id: str, feedback: dict[str, Any], confirm: Callable[[str], bool],
        rejection: str | None,
    ) -> dict[str, Any]:
        """Consume the signed native preview once under the current snapshot transaction."""
        raw = self._kernel.finish_vla_action(proposal_id, canonical_json(feedback), confirm, rejection)
        receipt = dict(json.loads(raw))
        self._decisions_cache.append(receipt)
        return receipt

    def simulate(
        self,
        action: str,
        *,
        target_entity: str | None = None,
        entity_id: str | None = None,
        predicate: str = "ProtectedObject",
        zone: str | None = None,
        risk_class: str | None = None,
        risk: str | None = None,
        robot_id: str | None = None,
        degraded_mode: str = "NORMAL",
        estop_active: bool | None = None,
        hardware_estop: bool = False,
        safety_verdict: str = "CLEAR",
        validators: list[dict[str, Any]] | None = None,
        policy_override: str | None = None,
        world_time_ns: int | float | _dt.datetime | None = None,
        record_time_ns: int | float | _dt.datetime | None = None,
    ) -> dict[str, Any]:
        """Non-executable counterfactual simulation (`simulation=True`, `executable=False`, `lease_expires_ns=None`)."""
        if not hasattr(self._kernel, "simulate_action"):
            raise NotImplementedError("Counterfactual simulate() requires PythonFallbackKernel")
        effective_mode, cleaned_validators = _validate_and_reduce_validators(
            validators, degraded_mode
        )
        req: dict[str, Any] = {
            "action": action,
            "robot_id": robot_id or self.robot_id,
            "target_entity": target_entity or entity_id or zone or "workspace",
            "predicate": predicate,
            "zone": zone,
            "risk_class": normalize_risk_class(risk_class if risk_class is not None else risk),
            "degraded_mode": effective_mode,
            "estop_active": True if hardware_estop else estop_active,
            "safety_verdict": safety_verdict,
            "validators": cleaned_validators,
        }
        if policy_override is not None:
            req["policy_override"] = policy_override
        if world_time_ns is not None:
            req["world_time_ns"] = _to_ns(world_time_ns)
        if record_time_ns is not None:
            req["record_time_ns"] = _to_ns(record_time_ns)
        return dict(json.loads(self._kernel.simulate_action(canonical_json(req))))

    def verify(self, receipt: dict[str, Any] | str) -> bool:
        receipt_str = (
            receipt
            if isinstance(receipt, str)
            else json.dumps(receipt, separators=(",", ":"), ensure_ascii=False)
        )
        return bool(self._kernel.verify_receipt(receipt_str))

    def compile_memory(
        self,
        task: str,
        entities: list[str],
        *,
        budget: int = 512,
        world_at: int | float | _dt.datetime | None = None,
        recorded_as_of: int | float | _dt.datetime | None = None,
    ) -> dict[str, Any]:
        raw = self._kernel.compile_memory(
            task,
            list(entities),
            int(budget),
            _to_ns(world_at),
            _to_ns(recorded_as_of),
        )
        compiled = dict(json.loads(raw))
        if "structured" not in compiled and "beliefs" in compiled:
            structured = list(compiled["beliefs"])
            lines = [f"TASK: {compiled.get('task', task)}", "MEMORY_BELIEFS:"]
            for b in structured:
                pred = b.get("predicate", "state")
                val = json.dumps(b.get("value")) if "value" in b else "omitted"
                lines.append(f"- {b.get('entity_id')}.{pred}={val} [{b.get('status', 'UNKNOWN')}]")
            planner_text = "\n".join(lines)
            compiled["structured"] = structured
            compiled["omissions"] = []
            compiled["planner_text"] = planner_text
            compiled["token_budget"] = int(budget)
            compiled["token_estimate"] = max(1, len(planner_text) // 4)
            compiled["snapshot_hash"] = hash_canonical(structured)
            compiled.setdefault("kernel", self.kernel_kind)
        return compiled

    def explain(self, decision_id: str) -> dict[str, Any]:
        raw = self._kernel.export_proof_bundle(decision_id)
        bundle = dict(json.loads(raw))
        if "decision_receipt" not in bundle and "receipt" in bundle:
            bundle["decision_receipt"] = bundle["receipt"]
        if "belief_snapshot" not in bundle and "beliefs" in bundle:
            bundle["belief_snapshot"] = bundle["beliefs"]
        if "policy_eval" not in bundle and "policy" in bundle:
            bundle["policy_eval"] = bundle["policy"]
        if "signature_verified" not in bundle and "decision_receipt" in bundle:
            bundle["signature_verified"] = self.verify(bundle["decision_receipt"])
        bundle.setdefault("claims", [])
        bundle.setdefault("validators", [])
        return bundle


def local(
    db_path: str | Path | None = None,
    policy_cedar: str | None = None,
    robot_id: str = "yam-arm-01",
    *,
    backend: str = "auto",
) -> EngramClient:
    """Create a zero-Docker, zero-Postgres local Engram memory & authorization client."""
    return EngramClient(
        db_path=db_path,
        policy_cedar=policy_cedar,
        robot_id=robot_id,
        backend=backend,
    )
