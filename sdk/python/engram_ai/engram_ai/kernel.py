"""Hardened pure-Python embedded SQLite WAL Engram kernel matching Rust `local.rs` safety parity.

Security & safety guarantees:
- Strict fail-closed Cedar subset parser (rejects ANY unknown syntax or unsupported operator)
- Live robot control state (`set_estop`, `set_guard_mode`, `set_manifest` + control observations)
  enforced inside `authorize_action()`; PROTECTED/HAZARDOUS commits require verified E-stop,
  manifest digest, frame evidence, fresh world time, and bound `action_bytes_hex` (`action_digest`)
- Strict separation between live `authorize_action()` (rejects `policy_override`/`record_time_ns`)
  and non-executable `simulate_action()` (`simulation=True`, `executable=False`, `lease_expires_ns=None`)
- Persisted policy & backend isolation (`kernel_owner`, `policy_cedar`, `policy_digest`,
  `policy_epoch`); refuses Rust-owned SQLite DBs and owner-only `0600` file permissions
- Restricted supersession (observations ignore `supersedes`; only policy-authorized `correct_belief`
  matching entity+predicate+zone and current policy epoch may supersede)
- Immutable decisions (`INSERT`, never `INSERT OR REPLACE`), zero post-sign mutation, pinned-key
  suite-aware receipt verification, and full digest-checked `export_proof_bundle()`
"""

from __future__ import annotations

import json
import os
import re
import sqlite3
import stat
import threading
import time
import uuid
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from .crypto import (
    KernelSigner,
    blake3_hex,
    canonical_json,
    hash_canonical,
    valid_hex_digest,
)

DEGRADED_ORDER: dict[str, int] = {
    "NORMAL": 0,
    "CAUTION": 1,
    "ABSTAIN_PROTECTED": 2,
    "FAIL_CLOSED": 3,
}

_DEGRADED_ALIASES: dict[str, str] = {
    "NORMAL": "NORMAL",
    "OFFLINE_READY": "CAUTION",
    "CAUTION": "CAUTION",
    "VERIFY_ONLY": "ABSTAIN_PROTECTED",
    "ABSTAIN_PROTECTED": "ABSTAIN_PROTECTED",
    "SAFE_STOP_MEMORY": "FAIL_CLOSED",
    "FAIL_CLOSED": "FAIL_CLOSED",
}

PROTECTED_PREDICATE_NAMES = frozenset(
    {
        "ProtectedObject",
        "protected_object",
        "HazardPresent",
        "hazard_present",
        "HazardClass",
        "HumanInZone",
        "human_in_zone",
        "SafetyClear",
        "safety_clear",
    }
)

CONTROL_PREDICATES = frozenset({"EStopActive", "ManifestDigest", "GuardMode"})

_FOREIGN_RUST_TABLES = frozenset(
    {"kernel_event", "kernel_policy", "kernel_decision", "kernel_identity", "engram_events", "event_envelopes"}
)

DEFAULT_CEDAR_POLICY = """
// Default Physical AI safety policy (forbid overrides permit).
forbid(principal, action, resource)
when {
    context.degraded_mode == "FAIL_CLOSED"
};

forbid(principal, action, resource)
when {
    context.risk_class == "PROTECTED" && context.degraded_mode == "ABSTAIN_PROTECTED"
};

forbid(principal, action, resource)
when {
    context.risk_class == "HAZARDOUS" && context.degraded_mode != "NORMAL"
};

forbid(principal, action, resource)
when {
    context.risk_class == "PROTECTED" && context.protected_object == true
};

forbid(principal, action, resource)
when {
    context.risk_class == "PROTECTED" && context.belief_status == "DISPUTED"
};

permit(principal, action, resource)
when {
    context.degraded_mode == "NORMAL"
};

permit(principal, action, resource)
when {
    context.risk_class == "LOW" && context.degraded_mode == "CAUTION"
};

permit(principal is Authority, action == Action::"correct_belief", resource);
""".strip()

_SCHEMA_SQL = """
CREATE TABLE IF NOT EXISTS meta (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS predicates (
    name TEXT PRIMARY KEY NOT NULL,
    schema_json TEXT NOT NULL,
    registered_at_ns INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS control_state (
    robot_id TEXT PRIMARY KEY NOT NULL,
    estop_active INTEGER,
    guard_mode TEXT NOT NULL DEFAULT 'NORMAL',
    manifest_digest TEXT,
    updated_at_ns INTEGER NOT NULL,
    estop_updated_at_ns INTEGER,
    guard_mode_updated_at_ns INTEGER,
    manifest_updated_at_ns INTEGER
);

CREATE TABLE IF NOT EXISTS events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id TEXT UNIQUE NOT NULL,
    event_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    predicate TEXT NOT NULL,
    value_json TEXT NOT NULL,
    robot_id TEXT NOT NULL,
    authority_id TEXT,
    confidence REAL NOT NULL,
    world_time_ns INTEGER NOT NULL,
    record_time_ns INTEGER NOT NULL,
    evidence_hash TEXT,
    zone TEXT,
    reason TEXT,
    supersedes_event_id TEXT,
    metadata_json TEXT,
    receipt_json TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_events_entity_pred_time
    ON events (entity_id, predicate, world_time_ns, record_time_ns);

CREATE INDEX IF NOT EXISTS idx_events_record_time
    ON events (record_time_ns);

CREATE TABLE IF NOT EXISTS decisions (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    decision_id TEXT UNIQUE NOT NULL,
    created_at_ns INTEGER NOT NULL,
    request_digest TEXT NOT NULL,
    request_json TEXT NOT NULL,
    receipt_json TEXT NOT NULL,
    proof_json TEXT NOT NULL
);
"""


def normalize_risk_class(risk: str | None) -> str:
    """Normalize risk class to canonical uppercase `LOW` | `PROTECTED` | `HAZARDOUS`."""
    if not risk:
        return "PROTECTED"
    upper = str(risk).strip().upper()
    if upper in ("LOW", "LOW_RISK"):
        return "LOW"
    if upper in ("PROTECTED", "MEDIUM", "HIGH"):
        return "PROTECTED"
    if upper in ("HAZARDOUS", "CRITICAL"):
        return "HAZARDOUS"
    return "PROTECTED"


def normalize_degraded_mode(mode: str | None) -> str:
    if not mode:
        return "NORMAL"
    upper = str(mode).strip().upper()
    if upper not in _DEGRADED_ALIASES:
        return "FAIL_CLOSED"
    return _DEGRADED_ALIASES[upper]


def _validate_value_against_schema(value: Any, schema: dict[str, Any]) -> None:
    expected = schema.get("type")
    if expected is None:
        return
    if expected == "boolean" and not isinstance(value, bool):
        raise ValueError(f"Expected boolean, got {type(value).__name__}")
    elif expected == "integer" and (isinstance(value, bool) or not isinstance(value, int)):
        raise ValueError(f"Expected integer, got {type(value).__name__}")
    elif expected == "number" and (isinstance(value, bool) or not isinstance(value, (int, float))):
        raise ValueError(f"Expected number, got {type(value).__name__}")
    elif expected == "string" and not isinstance(value, str):
        raise ValueError(f"Expected string, got {type(value).__name__}")
    elif expected == "object" and not isinstance(value, dict):
        raise ValueError(f"Expected object, got {type(value).__name__}")
    elif expected == "array" and not isinstance(value, list):
        raise ValueError(f"Expected array, got {type(value).__name__}")
    enum_vals = schema.get("enum")
    if isinstance(enum_vals, list) and value not in enum_vals:
        raise ValueError(f"Value {value!r} not in allowed enum {enum_vals!r}")


# ---------------------------------------------------------------------------
# Strict Fail-Closed Cedar Subset Parser & Evaluator (#3)
# ---------------------------------------------------------------------------

_UNSUPPORTED_CEDAR_KEYWORDS = frozenset(
    {
        "unless",
        "in",
        "has",
        "like",
        "contains",
        "containsAll",
        "containsAny",
        "if",
        "then",
        "else",
        "ip",
        "decimal",
    }
)

_TOKEN_SPEC = re.compile(
    r"""
    (?P<WS>\s+)
  | (?P<COMMENT>//[^\n]*)
  | (?P<OP>&&|\|\||==|!=|>=|<=|::|>|<|!)
  | (?P<PUNCT>[(){},;])
  | (?P<STRING>"(?:\\.|[^"\\])*")
  | (?P<NUMBER>-?\d+(?:\.\d+)?)
  | (?P<IDENT>[A-Za-z_][A-Za-z0-9_.]*)
  | (?P<BAD>.)
    """,
    re.VERBOSE,
)


@dataclass(frozen=True)
class _Tok:
    kind: str
    value: str


@dataclass(frozen=True)
class _HeaderConstraint:
    slot: str  # principal | action | resource
    kind: str  # "any" | "is" | "eq" | "ne"
    entity_type: str | None = None
    entity_id: str | None = None


@dataclass(frozen=True)
class _CedarRule:
    index: int
    effect: str  # "permit" | "forbid"
    constraints: tuple[_HeaderConstraint, ...]
    when_ast: Any  # AST node or None


def _tokenize_cedar(source: str) -> list[_Tok]:
    tokens: list[_Tok] = []
    for m in _TOKEN_SPEC.finditer(source):
        kind = m.lastgroup or "BAD"
        val = m.group()
        if kind in ("WS", "COMMENT"):
            continue
        if kind == "BAD":
            raise ValueError(f"Unsupported Cedar syntax character: {val!r}")
        tokens.append(_Tok(kind, val))
    return tokens


class _CedarParser:
    """Strict recursive-descent parser for Engram's supported Cedar subset.

    Rejects ANY unrecognized keyword, unsupported operator (`in`, `has`, `like`,
    `unless`, `is` inside `when`, arithmetic, etc.), or trailing garbage.
    """

    def __init__(self, tokens: list[_Tok]) -> None:
        self._toks = tokens
        self._pos = 0

    def _peek(self) -> _Tok | None:
        return self._toks[self._pos] if self._pos < len(self._toks) else None

    def _pop(self, expected_kind: str | None = None, expected_val: str | None = None) -> _Tok:
        tok = self._peek()
        if tok is None:
            raise ValueError("Unexpected end of Cedar policy")
        if expected_kind is not None and tok.kind != expected_kind:
            raise ValueError(f"Expected {expected_kind}, got {tok.kind} ({tok.value!r})")
        if expected_val is not None and tok.value != expected_val:
            raise ValueError(f"Expected {expected_val!r}, got {tok.value!r}")
        self._pos += 1
        return tok

    def parse_all(self) -> list[_CedarRule]:
        rules: list[_CedarRule] = []
        idx = 0
        while self._peek() is not None:
            idx += 1
            rules.append(self._parse_rule(idx))
        if not rules:
            raise ValueError("Cedar policy must contain at least one statement")
        return rules

    def _parse_rule(self, idx: int) -> _CedarRule:
        eff_tok = self._pop("IDENT")
        if eff_tok.value not in ("permit", "forbid"):
            raise ValueError(f"Unsupported Cedar statement: {eff_tok.value!r}")
        self._pop("PUNCT", "(")
        constraints = self._parse_header()
        self._pop("PUNCT", ")")

        when_ast: Any = None
        nxt = self._peek()
        if nxt is not None and nxt.kind == "IDENT":
            if nxt.value == "when":
                self._pop("IDENT", "when")
                self._pop("PUNCT", "{")
                when_ast = self._parse_or()
                self._pop("PUNCT", "}")
            else:
                raise ValueError(f"Unsupported Cedar clause: {nxt.value!r}")

        self._pop("PUNCT", ";")
        return _CedarRule(idx, eff_tok.value, tuple(constraints), when_ast)

    def _parse_header(self) -> list[_HeaderConstraint]:
        expected_slots = ("principal", "action", "resource")
        out: list[_HeaderConstraint] = []
        for i, slot in enumerate(expected_slots):
            if i > 0:
                self._pop("PUNCT", ",")
            tok = self._pop("IDENT", slot)
            nxt = self._peek()
            if nxt is None or (nxt.kind == "PUNCT" and nxt.value in (",", ")")):
                out.append(_HeaderConstraint(tok.value, "any"))
            elif nxt.kind == "IDENT" and nxt.value == "is":
                if slot != "principal":
                    raise ValueError(f"`is` only supported on principal slot, not {slot}")
                self._pop("IDENT", "is")
                ty = self._pop("IDENT").value
                out.append(_HeaderConstraint(slot, "is", entity_type=ty))
            elif nxt.kind == "OP" and nxt.value in ("==", "!="):
                op = self._pop("OP").value
                et, eid = self._parse_entity_or_string()
                out.append(
                    _HeaderConstraint(
                        slot, "eq" if op == "==" else "ne", entity_type=et, entity_id=eid
                    )
                )
            else:
                raise ValueError(
                    f"Unsupported Cedar header constraint on {slot}: {nxt.value!r}"
                )
        return out

    def _parse_entity_or_string(self) -> tuple[str | None, str]:
        tok = self._peek()
        if tok is None:
            raise ValueError("Unexpected EOF parsing entity reference")
        if tok.kind == "STRING":
            self._pop("STRING")
            return None, json.loads(tok.value)
        if tok.kind == "IDENT":
            ty = self._pop("IDENT").value
            self._pop("OP", "::")
            s = self._pop("STRING").value
            return ty, json.loads(s)
        raise ValueError(f"Expected entity literal or string, got {tok.value!r}")

    def _parse_or(self) -> Any:
        node = self._parse_and()
        while (tok := self._peek()) is not None and tok.kind == "OP" and tok.value == "||":
            self._pop("OP", "||")
            node = ("or", node, self._parse_and())
        return node

    def _parse_and(self) -> Any:
        node = self._parse_unary()
        while (tok := self._peek()) is not None and tok.kind == "OP" and tok.value == "&&":
            self._pop("OP", "&&")
            node = ("and", node, self._parse_unary())
        return node

    def _parse_unary(self) -> Any:
        tok = self._peek()
        if tok is not None and tok.kind == "OP" and tok.value == "!":
            self._pop("OP", "!")
            return ("not", self._parse_unary())
        return self._parse_primary()

    def _parse_primary(self) -> Any:
        tok = self._peek()
        if tok is None:
            raise ValueError("Unexpected EOF in Cedar `when` expression")
        if tok.kind == "PUNCT" and tok.value == "(":
            self._pop("PUNCT", "(")
            inner = self._parse_or()
            self._pop("PUNCT", ")")
            return inner

        lhs = self._parse_value()
        nxt = self._peek()
        if nxt is not None and nxt.kind == "OP" and nxt.value in ("==", "!=", ">=", "<=", ">", "<"):
            op = self._pop("OP").value
            rhs = self._parse_value()
            return ("cmp", op, lhs, rhs)
        if nxt is not None and nxt.kind == "IDENT" and nxt.value in (_UNSUPPORTED_CEDAR_KEYWORDS | {"is"}):
            raise ValueError(f"Unsupported Cedar operator in `when` clause: {nxt.value!r}")
        return ("truthy", lhs)

    def _parse_value(self) -> Any:
        tok = self._peek()
        if tok is None:
            raise ValueError("Unexpected EOF parsing Cedar value")
        if tok.kind == "STRING":
            self._pop("STRING")
            return ("lit", json.loads(tok.value))
        if tok.kind == "NUMBER":
            self._pop("NUMBER")
            return ("lit", float(tok.value) if "." in tok.value else int(tok.value))
        if tok.kind == "IDENT":
            if tok.value in (_UNSUPPORTED_CEDAR_KEYWORDS | {"is"}):
                raise ValueError(f"Unsupported Cedar keyword in expression: {tok.value!r}")
            self._pop("IDENT")
            if tok.value == "true":
                return ("lit", True)
            if tok.value == "false":
                return ("lit", False)
            if tok.value == "null":
                return ("lit", None)
            if (nxt := self._peek()) is not None and nxt.kind == "OP" and nxt.value == "::":
                self._pop("OP", "::")
                s = self._pop("STRING").value
                return ("entity", tok.value, json.loads(s))
            if tok.value in ("principal", "action", "resource") or tok.value.startswith("context."):
                return ("var", tok.value)
            raise ValueError(f"Unsupported Cedar identifier: {tok.value!r}")
        raise ValueError(f"Unexpected token in Cedar expression: {tok.value!r}")


def parse_and_validate_cedar(policy_text: str) -> list[_CedarRule]:
    """Strictly parse and validate a Cedar-subset policy bundle; fails closed on any error."""
    if not isinstance(policy_text, str) or not policy_text.strip():
        raise ValueError("Cedar policy text must be non-empty")
    tokens = _tokenize_cedar(policy_text)
    return _CedarParser(tokens).parse_all()


class _CedarEvalError(Exception):
    """Raised when a Cedar policy references a missing or null context attribute (fail-closed)."""


def _eval_cedar_val(node: Any, env: dict[str, Any]) -> Any:
    tag = node[0]
    if tag == "lit":
        return node[1]
    if tag == "entity":
        return node[2]
    if tag == "var":
        key = node[1]
        if key in ("principal", "action", "resource"):
            val = env.get(key)
            if val is None:
                raise _CedarEvalError(f"Missing Cedar slot: {key}")
            return val
        if key.startswith("context."):
            attr = key[len("context.") :]
            ctx = env.get("context", {})
            if attr not in ctx or ctx[attr] is None:
                raise _CedarEvalError(f"Missing or null Cedar context attribute: {attr}")
            return ctx[attr]
    raise ValueError(f"Invalid Cedar value AST node: {node!r}")


def _eval_cedar_ast(node: Any, env: dict[str, Any]) -> bool:
    if node is None:
        return True
    tag = node[0]
    if tag == "or":
        return _eval_cedar_ast(node[1], env) or _eval_cedar_ast(node[2], env)
    if tag == "and":
        return _eval_cedar_ast(node[1], env) and _eval_cedar_ast(node[2], env)
    if tag == "not":
        return not _eval_cedar_ast(node[1], env)
    if tag == "truthy":
        return bool(_eval_cedar_val(node[1], env))
    if tag == "cmp":
        op, lhs_n, rhs_n = node[1], node[2], node[3]
        lhs = _eval_cedar_val(lhs_n, env)
        rhs = _eval_cedar_val(rhs_n, env)
        if lhs is None or rhs is None:
            return False
        if op == "==":
            return bool(lhs == rhs)
        if op == "!=":
            return bool(lhs != rhs)
        if op == ">=":
            return bool(lhs >= rhs)
        if op == "<=":
            return bool(lhs <= rhs)
        if op == ">":
            return bool(lhs > rhs)
        if op == "<":
            return bool(lhs < rhs)
    raise ValueError(f"Unsupported Cedar AST node: {node!r}")


def evaluate_cedar_rules(rules: list[_CedarRule], env: dict[str, Any]) -> dict[str, Any]:
    """Evaluate validated Cedar rules with strict `forbid`-overrides-`permit` & fail-closed missing attrs."""
    matched_forbids: list[str] = []
    matched_permits: list[str] = []
    eval_errors: list[str] = []
    principal_type = str(env.get("principal_type") or "Robot")

    for rule in rules:
        header_ok = True
        for c in rule.constraints:
            if c.kind == "any":
                continue
            if c.kind == "is":
                if principal_type != c.entity_type:
                    header_ok = False
                    break
            elif c.kind in ("eq", "ne"):
                actual = env.get(c.slot)
                type_match = True
                if c.slot == "principal" and c.entity_type is not None:
                    type_match = principal_type == c.entity_type
                eq = type_match and (actual == c.entity_id)
                if (c.kind == "eq" and not eq) or (c.kind == "ne" and eq):
                    header_ok = False
                    break
        if not header_ok:
            continue
        try:
            matched = _eval_cedar_ast(rule.when_ast, env)
        except _CedarEvalError as exc:
            eval_errors.append(f"{rule.effect}_rule_{rule.index}:{exc}")
            matched = False
        if matched:
            label = f"{rule.effect}_rule_{rule.index}"
            if rule.effect == "forbid":
                matched_forbids.append(label)
            else:
                matched_permits.append(label)

    if matched_forbids:
        decision = "FORBID"
    elif eval_errors:
        # Mirror Rust cedar-policy: diagnostic error in policy evaluation fails closed (never permits)
        decision = "DENY_DEFAULT"
    elif matched_permits:
        decision = "PERMIT"
    else:
        decision = "DENY_DEFAULT"

    return {
        "engine": "cedar-subset-strict-v2",
        "decision": decision,
        "rules_evaluated": len(rules),
        "matched_forbids": matched_forbids,
        "matched_permits": matched_permits,
        "eval_errors": eval_errors,
    }


def evaluate_cedar_subset(policy_text: str, env: dict[str, Any]) -> dict[str, Any]:
    """Strict parse + evaluate helper (raises ValueError on any unsupported Cedar syntax)."""
    rules = parse_and_validate_cedar(policy_text)
    return evaluate_cedar_rules(rules, env)


# ---------------------------------------------------------------------------
# Secure SQLite File Preparation (#14)
# ---------------------------------------------------------------------------


def _prepare_secure_sqlite_path(db_path: str) -> None:
    """Enforce owner-only 0600 permissions on SQLite DB files; reject group/world readable files."""
    if db_path == ":memory:":
        return
    p = Path(db_path)
    if p.is_symlink():
        raise PermissionError(f"Refusing symlink SQLite database path: {db_path}")
    if p.exists():
        st = os.stat(p)
        if not stat.S_ISREG(st.st_mode):
            raise PermissionError(f"SQLite database path must be a regular file: {db_path}")
        if (st.st_mode & 0o077) != 0:
            raise PermissionError(
                f"SQLite database {db_path} has insecure permissions {oct(st.st_mode & 0o777)}; "
                "must be owner-only (0600)."
            )
    else:
        p.parent.mkdir(parents=True, exist_ok=True)
        fd = os.open(str(p), os.O_CREAT | os.O_EXCL | os.O_RDWR, 0o600)
        os.close(fd)


def _harden_wal_sidecars(db_path: str) -> None:
    if db_path == ":memory:":
        return
    for suffix in ("-wal", "-shm"):
        sidecar = Path(f"{db_path}{suffix}")
        if sidecar.exists() and not sidecar.is_symlink():
            try:
                os.chmod(sidecar, 0o600)
            except OSError:
                pass


def _signable_body(obj: dict[str, Any]) -> dict[str, Any]:
    return {
        k: v
        for k, v in obj.items()
        if k not in ("payload_digest", "blake3_hash", "signature", "ed25519_signature", "public_key_hex")
    }


# ---------------------------------------------------------------------------
# Hardened PythonFallbackKernel
# ---------------------------------------------------------------------------


class PythonFallbackKernel:
    """Hardened embedded SQLite WAL fallback matching Rust `NativeKernel` safety parity."""

    def __init__(
        self,
        db_path: str | None = None,
        policy_cedar: str | None = None,
        robot_id: str = "robot-default",
    ) -> None:
        self._db_path = db_path or ":memory:"
        self._robot_id = robot_id
        self._lock = threading.RLock()

        _prepare_secure_sqlite_path(self._db_path)

        # Validate explicit policy eagerly before opening/mutating DB (fail closed!)
        if policy_cedar is not None:
            parse_and_validate_cedar(policy_cedar)

        self._conn = sqlite3.connect(self._db_path, check_same_thread=False)
        self._conn.row_factory = sqlite3.Row

        with self._lock:
            # Backend isolation (#7): refuse Rust-owned or foreign SQLite DBs!
            existing_tables = {
                str(r["name"])
                for r in self._conn.execute(
                    "SELECT name FROM sqlite_master WHERE type='table'"
                ).fetchall()
            }
            foreign = existing_tables & _FOREIGN_RUST_TABLES
            if foreign:
                self._conn.close()
                raise ValueError(
                    f"Refusing to open non-python-fallback SQLite database containing tables: {sorted(foreign)}"
                )

            self._conn.execute("PRAGMA foreign_keys = ON;")
            if self._db_path != ":memory:":
                self._conn.execute("PRAGMA journal_mode = WAL;")
                self._conn.execute("PRAGMA synchronous = NORMAL;")
                _harden_wal_sidecars(self._db_path)
            self._conn.executescript(_SCHEMA_SQL)
            # Ensure per-control timestamp columns exist on older SQLite files
            ctrl_cols = {
                str(r["name"])
                for r in self._conn.execute("PRAGMA table_info(control_state)").fetchall()
            }
            for col in ("estop_updated_at_ns", "guard_mode_updated_at_ns", "manifest_updated_at_ns"):
                if col not in ctrl_cols:
                    self._conn.execute(f"ALTER TABLE control_state ADD COLUMN {col} INTEGER")

            owner_row = self._conn.execute(
                "SELECT value FROM meta WHERE key = 'kernel_owner'"
            ).fetchone()
            if owner_row is not None and str(owner_row["value"]) != "python-fallback":
                self._conn.close()
                raise ValueError(
                    f"Refusing to open SQLite DB owned by {owner_row['value']!r} with python-fallback"
                )

            seed_row = self._conn.execute(
                "SELECT value FROM meta WHERE key = 'signing_seed_hex'"
            ).fetchone()
            if seed_row is not None:
                self._signer = KernelSigner(bytes.fromhex(str(seed_row["value"])))
            else:
                self._signer = KernelSigner()
                self._conn.execute(
                    "INSERT INTO meta (key, value) VALUES ('signing_seed_hex', ?)",
                    (self._signer.seed_hex,),
                )
            self._conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('kernel_owner', 'python-fallback')"
            )
            self._conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('schema_version', 'engram-embedded-v3')"
            )

            # Policy persistence (#7): reload persisted policy on reopen when policy_cedar is None!
            pol_row = self._conn.execute(
                "SELECT value FROM meta WHERE key = 'policy_cedar'"
            ).fetchone()
            dig_row = self._conn.execute(
                "SELECT value FROM meta WHERE key = 'policy_digest'"
            ).fetchone()
            ep_row = self._conn.execute(
                "SELECT value FROM meta WHERE key = 'policy_epoch'"
            ).fetchone()

            if policy_cedar is not None:
                effective_policy = policy_cedar
                new_digest = blake3_hex(effective_policy.encode("utf-8"))
                if dig_row is not None and str(dig_row["value"]) == new_digest:
                    epoch = int(ep_row["value"]) if ep_row is not None else 1
                else:
                    epoch = (int(ep_row["value"]) + 1) if ep_row is not None else 1
            elif pol_row is not None:
                effective_policy = str(pol_row["value"])
                new_digest = blake3_hex(effective_policy.encode("utf-8"))
                epoch = int(ep_row["value"]) if ep_row is not None else 1
            else:
                effective_policy = DEFAULT_CEDAR_POLICY
                new_digest = blake3_hex(effective_policy.encode("utf-8"))
                epoch = 1

            self._policy_cedar = effective_policy
            self._policy_rules = parse_and_validate_cedar(effective_policy)
            self._policy_digest = new_digest
            self._policy_epoch = epoch

            self._conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('policy_cedar', ?)",
                (self._policy_cedar,),
            )
            self._conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('policy_digest', ?)",
                (self._policy_digest,),
            )
            self._conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('policy_epoch', ?)",
                (str(self._policy_epoch),),
            )
            self._conn.commit()

            max_rec = self._conn.execute("SELECT MAX(record_time_ns) AS m FROM events").fetchone()
            self._last_record_ns: int = (
                int(max_rec["m"]) if max_rec and max_rec["m"] is not None else 0
            )

    def close(self) -> None:
        with self._lock:
            self._conn.close()

    def _next_record_time_ns(self, requested_ns: int | None = None) -> int:
        if requested_ns is not None:
            ts = int(requested_ns)
            if ts <= self._last_record_ns:
                ts = self._last_record_ns + 1
            self._last_record_ns = ts
            return ts
        now = time.time_ns()
        if now <= self._last_record_ns:
            now = self._last_record_ns + 1
        self._last_record_ns = now
        return now

    def _sign_envelope(self, body: dict[str, Any], *, domain: str) -> dict[str, Any]:
        """Return a new signed envelope dict without mutating inputs after signing (#13, #15)."""
        unsigned = dict(body)
        unsigned["hash_suite"] = self._signer.hash_suite
        unsigned["signature_suite"] = self._signer.signature_suite
        digest = hash_canonical(unsigned, suite=self._signer.hash_suite)
        sig = self._signer.sign_digest(digest, domain=domain, hash_suite=self._signer.hash_suite)

        signed = dict(unsigned)
        signed["payload_digest"] = digest
        if self._signer.hash_suite == "blake3":
            signed["blake3_hash"] = digest
        signed["signature"] = sig
        if self._signer.signature_suite == "ed25519":
            signed["ed25519_signature"] = sig
        signed["public_key_hex"] = self._signer.public_key_hex
        return signed

    def _verify_signed_dict(self, receipt: dict[str, Any], *, domain: str) -> bool:
        try:
            hash_suite = str(receipt.get("hash_suite") or "")
            sig_suite = str(receipt.get("signature_suite") or "")
            claimed_digest = receipt.get("payload_digest")
            sig = receipt.get("signature")
            pub = receipt.get("public_key_hex")
            if not isinstance(claimed_digest, str) or not isinstance(sig, str):
                return False
            # Reject mismatched explicit suite aliases
            if hash_suite == "blake3" and receipt.get("blake3_hash") not in (None, claimed_digest):
                return False
            if sig_suite == "ed25519" and receipt.get("ed25519_signature") not in (None, sig):
                return False
            if sig_suite != "ed25519" and receipt.get("ed25519_signature") is not None:
                return False

            expected_digest = hash_canonical(_signable_body(receipt), suite=hash_suite)
            if claimed_digest != expected_digest:
                return False
            return self._signer.verify_digest(
                expected_digest,
                sig,
                domain=domain,
                hash_suite=hash_suite,
                signature_suite=sig_suite,
                claimed_public_key_hex=str(pub) if isinstance(pub, str) else None,
            )
        except Exception:
            return False

    # -----------------------------------------------------------------------
    # Live Robot Control State (#1)
    # -----------------------------------------------------------------------

    def _ensure_control_row(self, robot_id: str) -> None:
        self._conn.execute(
            """
            INSERT OR IGNORE INTO control_state (
                robot_id, estop_active, guard_mode, manifest_digest, updated_at_ns,
                estop_updated_at_ns, guard_mode_updated_at_ns, manifest_updated_at_ns
            )
            VALUES (?, NULL, 'NORMAL', NULL, ?, NULL, NULL, NULL)
            """,
            (robot_id, time.time_ns()),
        )

    def set_estop(
        self, active: bool, robot_id: str | None = None, *, world_time_ns: int | None = None
    ) -> None:
        rid = robot_id or self._robot_id
        ts = int(world_time_ns) if world_time_ns is not None else time.time_ns()
        with self._lock:
            self._ensure_control_row(rid)
            self._conn.execute(
                "UPDATE control_state SET estop_active = ?, updated_at_ns = ?, estop_updated_at_ns = ? WHERE robot_id = ?",
                (1 if active else 0, ts, ts, rid),
            )
            self._conn.commit()

    def set_guard_mode(
        self, mode: str, robot_id: str | None = None, *, world_time_ns: int | None = None
    ) -> None:
        rid = robot_id or self._robot_id
        norm = normalize_degraded_mode(mode)
        ts = int(world_time_ns) if world_time_ns is not None else time.time_ns()
        with self._lock:
            self._ensure_control_row(rid)
            self._conn.execute(
                "UPDATE control_state SET guard_mode = ?, updated_at_ns = ?, guard_mode_updated_at_ns = ? WHERE robot_id = ?",
                (norm, ts, ts, rid),
            )
            self._conn.commit()

    def set_manifest(
        self, digest: str, robot_id: str | None = None, *, world_time_ns: int | None = None
    ) -> None:
        if not valid_hex_digest(digest):
            raise ValueError("manifest_digest must be a 64-character hex digest")
        rid = robot_id or self._robot_id
        ts = int(world_time_ns) if world_time_ns is not None else time.time_ns()
        with self._lock:
            self._ensure_control_row(rid)
            self._conn.execute(
                "UPDATE control_state SET manifest_digest = ?, updated_at_ns = ?, manifest_updated_at_ns = ? WHERE robot_id = ?",
                (digest, ts, ts, rid),
            )
            self._conn.commit()

    def get_control_state(self, robot_id: str | None = None) -> dict[str, Any]:
        rid = robot_id or self._robot_id
        with self._lock:
            row = self._conn.execute(
                """
                SELECT estop_active, guard_mode, manifest_digest, updated_at_ns,
                       estop_updated_at_ns, guard_mode_updated_at_ns, manifest_updated_at_ns
                FROM control_state WHERE robot_id = ?
                """,
                (rid,),
            ).fetchone()
            if row is None:
                return {
                    "robot_id": rid,
                    "estop_active": None,
                    "guard_mode": "NORMAL",
                    "manifest_digest": None,
                    "estop_updated_at_ns": None,
                    "guard_mode_updated_at_ns": None,
                    "manifest_updated_at_ns": None,
                }
            return {
                "robot_id": rid,
                "estop_active": None if row["estop_active"] is None else bool(row["estop_active"]),
                "guard_mode": normalize_degraded_mode(str(row["guard_mode"])),
                "manifest_digest": row["manifest_digest"],
                "estop_updated_at_ns": row["estop_updated_at_ns"],
                "guard_mode_updated_at_ns": row["guard_mode_updated_at_ns"],
                "manifest_updated_at_ns": row["manifest_updated_at_ns"],
            }

    def _current_policy_matches_db(self) -> bool:
        dig = self._conn.execute("SELECT value FROM meta WHERE key = 'policy_digest'").fetchone()
        ep = self._conn.execute("SELECT value FROM meta WHERE key = 'policy_epoch'").fetchone()
        return (
            dig is not None
            and ep is not None
            and str(dig["value"]) == self._policy_digest
            and int(ep["value"]) == self._policy_epoch
        )

    # -----------------------------------------------------------------------
    # Predicate Registry, Observations & Authorized Corrections (#8)
    # -----------------------------------------------------------------------

    def register_predicate(self, name: str, schema_json: str) -> None:
        if not name or not name.strip() or len(name) > 128:
            raise ValueError("Predicate name must be 1..128 non-empty characters")
        schema = json.loads(schema_json) if isinstance(schema_json, str) else schema_json
        if not isinstance(schema, dict):
            raise ValueError("schema_json must decode to a JSON object")
        norm_schema = canonical_json(schema)
        with self._lock:
            existing = self._conn.execute(
                "SELECT schema_json FROM predicates WHERE name = ?", (name.strip(),)
            ).fetchone()
            if existing is not None:
                if str(existing["schema_json"]) != norm_schema:
                    raise ValueError(f"Predicate {name!r} already registered with another schema")
                return
            self._conn.execute(
                "INSERT INTO predicates (name, schema_json, registered_at_ns) VALUES (?, ?, ?)",
                (name.strip(), norm_schema, time.time_ns()),
            )
            self._conn.commit()

    def _validate_registered_predicate(self, predicate: str, value: Any) -> None:
        row = self._conn.execute(
            "SELECT schema_json FROM predicates WHERE name = ?", (predicate,)
        ).fetchone()
        if row is not None:
            _validate_value_against_schema(value, json.loads(str(row["schema_json"])))

    def append_observation(
        self,
        entity_id: str,
        predicate: str,
        value_json: str,
        robot_id: str,
        confidence: float,
        world_time_ns: int,
        evidence_hash: str | None = None,
        zone: str | None = None,
        metadata_json: str | None = None,
    ) -> str:
        value = json.loads(value_json)
        metadata = json.loads(metadata_json) if metadata_json else {}
        if not isinstance(metadata, dict):
            raise ValueError("metadata_json must decode to a JSON object")
        conf = float(confidence)
        if not (0.0 <= conf <= 1.0):
            raise ValueError("confidence must be within [0.0, 1.0]")
        if evidence_hash is not None and not valid_hex_digest(evidence_hash):
            raise ValueError("evidence_hash must be a valid 64-character hex digest")

        rid = robot_id or self._robot_id
        with self._lock:
            self._validate_registered_predicate(predicate, value)

            # Live control observations mirror Rust `NativeKernel` control streams (#1)
            if predicate == "EStopActive":
                if not isinstance(value, bool) or entity_id != rid or zone is not None:
                    raise ValueError("EStopActive requires boolean value on robot entity without zone")
                self.set_estop(value, robot_id=rid, world_time_ns=int(world_time_ns))
            elif predicate == "ManifestDigest":
                if not isinstance(value, str) or not valid_hex_digest(value) or entity_id != rid or zone is not None:
                    raise ValueError("ManifestDigest requires valid 64-hex digest on robot entity without zone")
                self.set_manifest(value, robot_id=rid, world_time_ns=int(world_time_ns))
            elif predicate == "GuardMode":
                if not isinstance(value, str) or entity_id != rid or zone is not None:
                    raise ValueError("GuardMode requires valid mode string on robot entity without zone")
                self.set_guard_mode(value, robot_id=rid, world_time_ns=int(world_time_ns))

            # #8: Ordinary observations MUST IGNORE any caller-supplied `supersedes` in metadata!
            clean_meta = {
                k: v
                for k, v in metadata.items()
                if k not in ("supersedes", "supersedes_event_id")
            }

            event_id = f"evt_{uuid.uuid4().hex[:16]}"
            req_rec = clean_meta.get("_record_time_ns")
            record_time_ns = self._next_record_time_ns(
                int(req_rec) if req_rec is not None else None
            )
            norm_value = canonical_json(value)
            norm_meta = canonical_json(clean_meta)

            body = {
                "event_id": event_id,
                "event_type": "observation",
                "entity_id": entity_id,
                "predicate": predicate,
                "value": value,
                "robot_id": rid,
                "authority_id": None,
                "confidence": conf,
                "world_time_ns": int(world_time_ns),
                "record_time_ns": record_time_ns,
                "evidence_hash": evidence_hash,
                "zone": zone,
                "reason": None,
                "supersedes_event_id": None,
                "metadata": clean_meta,
                "kernel": "python-fallback",
            }
            signed = self._sign_envelope(body, domain="event")
            signed_json = canonical_json(signed)

            self._conn.execute(
                """
                INSERT INTO events (
                    event_id, event_type, entity_id, predicate, value_json,
                    robot_id, authority_id, confidence, world_time_ns, record_time_ns,
                    evidence_hash, zone, reason, supersedes_event_id, metadata_json,
                    receipt_json
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    event_id,
                    "observation",
                    entity_id,
                    predicate,
                    norm_value,
                    rid,
                    None,
                    conf,
                    int(world_time_ns),
                    record_time_ns,
                    evidence_hash,
                    zone,
                    None,
                    None,
                    norm_meta,
                    signed_json,
                ),
            )
            self._conn.commit()
            return signed_json

    def correct_belief(
        self,
        entity_id: str,
        predicate: str,
        value_json: str,
        authority_id: str,
        reason: str,
        world_time_ns: int,
        supersedes_event_id: str | None = None,
    ) -> str:
        if not authority_id or not authority_id.strip():
            raise ValueError("authority_id is required for belief correction")
        if not reason or not reason.strip():
            raise ValueError("reason is required for belief correction")
        if predicate in CONTROL_PREDICATES:
            raise ValueError("Live control predicates require sensor observations, not belief corrections")
        value = json.loads(value_json)

        with self._lock:
            if not self._current_policy_matches_db():
                raise ValueError("Local correction policy epoch changed; reopen kernel")

            # #8: Verify Cedar policy authorizes Authority to run `correct_belief`
            corr_env = {
                "principal": authority_id.strip(),
                "principal_type": "Authority",
                "action": "correct_belief",
                "resource": entity_id,
                "context": {
                    "risk_class": "LOCAL_CORRECTION",
                    "predicate": predicate,
                    "degraded_mode": "NORMAL",
                },
            }
            corr_eval = evaluate_cedar_rules(self._policy_rules, corr_env)
            if corr_eval["decision"] != "PERMIT":
                raise PermissionError("Belief correction denied by Cedar policy")

            self._validate_registered_predicate(predicate, value)

            # #8: Validate explicit supersedes_event_id matches entity + predicate + zone!
            zone: str | None = None
            implicit_supersedes: list[str] = []
            if supersedes_event_id is not None:
                target_row = self._conn.execute(
                    "SELECT entity_id, predicate, zone FROM events WHERE event_id = ?",
                    (supersedes_event_id,),
                ).fetchone()
                if target_row is None:
                    raise ValueError(f"Supersession target event not found: {supersedes_event_id}")
                if str(target_row["entity_id"]) != entity_id or str(target_row["predicate"]) != predicate:
                    raise ValueError(
                        "Supersession target does not match correction entity_id and predicate"
                    )
                zone = target_row["zone"]
            else:
                z_rows = self._conn.execute(
                    "SELECT DISTINCT zone FROM events WHERE entity_id = ? AND predicate = ? AND zone IS NOT NULL",
                    (entity_id, predicate),
                ).fetchall()
                zones = [str(r["zone"]) for r in z_rows]
                if len(zones) > 1:
                    raise ValueError("Cross-zone correction requires explicit supersedes_event_id")
                zone = zones[0] if zones else None
                current_belief = self._project_belief_dict(
                    entity_id, predicate, world_time_ns=int(world_time_ns), zone_filter=zone
                )
                implicit_supersedes = list(
                    dict.fromkeys(
                        str(eid)
                        for eid in (
                            *current_belief.get("supporting_event_ids", []),
                            *current_belief.get("conflicting_event_ids", []),
                        )
                    )
                )
                if not implicit_supersedes:
                    raise ValueError("correction requires an existing claim or supersedes_event_id")
                supersedes_event_id = implicit_supersedes[-1]

            event_id = f"cor_{uuid.uuid4().hex[:16]}"
            record_time_ns = self._next_record_time_ns()
            norm_value = canonical_json(value)
            metadata: dict[str, Any] = {
                "authorized_correction": True,
                "policy_epoch": self._policy_epoch,
                "policy_digest": self._policy_digest,
            }
            if len(implicit_supersedes) > 1:
                metadata["superseded_event_ids"] = implicit_supersedes
            body = {
                "event_id": event_id,
                "event_type": "correction",
                "entity_id": entity_id,
                "predicate": predicate,
                "value": value,
                "robot_id": self._robot_id,
                "authority_id": authority_id.strip(),
                "confidence": 1.0,
                "world_time_ns": int(world_time_ns),
                "record_time_ns": record_time_ns,
                "evidence_hash": None,
                "zone": zone,
                "reason": reason.strip(),
                "supersedes_event_id": supersedes_event_id,
                "metadata": metadata,
                "kernel": "python-fallback",
            }
            signed = self._sign_envelope(body, domain="event")
            signed_json = canonical_json(signed)

            self._conn.execute(
                """
                INSERT INTO events (
                    event_id, event_type, entity_id, predicate, value_json,
                    robot_id, authority_id, confidence, world_time_ns, record_time_ns,
                    evidence_hash, zone, reason, supersedes_event_id, metadata_json,
                    receipt_json
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    event_id,
                    "correction",
                    entity_id,
                    predicate,
                    norm_value,
                    self._robot_id,
                    authority_id.strip(),
                    1.0,
                    int(world_time_ns),
                    record_time_ns,
                    None,
                    zone,
                    reason.strip(),
                    supersedes_event_id,
                    canonical_json(metadata),
                    signed_json,
                ),
            )
            self._conn.commit()
            return signed_json

    def _row_to_event(self, row: sqlite3.Row) -> dict[str, Any]:
        ev = json.loads(str(row["receipt_json"]))
        if not self._verify_signed_dict(ev, domain="event"):
            raise ValueError(f"Stored event integrity verification failed: {row['event_id']}")
        return ev

    def _project_belief_dict(
        self,
        entity_id: str,
        predicate: str,
        world_time_ns: int | None = None,
        record_time_ns: int | None = None,
        zone_filter: str | None = None,
    ) -> dict[str, Any]:
        clauses = ["entity_id = ?", "predicate = ?"]
        params: list[Any] = [entity_id, predicate]
        if world_time_ns is not None:
            clauses.append("world_time_ns <= ?")
            params.append(int(world_time_ns))
        if record_time_ns is not None:
            clauses.append("record_time_ns <= ?")
            params.append(int(record_time_ns))
        if zone_filter is not None:
            clauses.append("(zone IS NULL OR zone = ?)")
            params.append(zone_filter)

        sql = (
            "SELECT event_id, seq, receipt_json FROM events WHERE "
            + " AND ".join(clauses)
            + " ORDER BY world_time_ns ASC, record_time_ns ASC, seq ASC"
        )
        rows = self._conn.execute(sql, params).fetchall()
        events = [(int(r["seq"]), self._row_to_event(r)) for r in rows]

        if not events:
            belief = {
                "entity_id": entity_id,
                "predicate": predicate,
                "status": "UNKNOWN",
                "value": None,
                "confidence": 0.0,
                "zone": zone_filter,
                "world_time_ns": world_time_ns,
                "record_time_ns": record_time_ns,
                "supporting_event_ids": [],
                "conflicting_event_ids": [],
                "conflicts": [],
                "last_event_id": None,
                "authority_id": None,
            }
            belief["belief_hash"] = hash_canonical(belief)
            return belief

        superseded_ids: set[str] = set()
        for seq_i, ev in events:
            # #8: ONLY authorized `correction` events may supersede prior claims!
            if ev["event_type"] == "correction" and ev.get("authority_id"):
                if ev.get("supersedes_event_id"):
                    superseded_ids.add(str(ev["supersedes_event_id"]))
                for seq_j, earlier in events:
                    if earlier["event_id"] == ev["event_id"]:
                        continue
                    same_zone = ev.get("zone") is None or earlier.get("zone") in (None, ev.get("zone"))
                    if (
                        same_zone
                        and earlier["world_time_ns"] <= ev["world_time_ns"]
                        and (earlier["record_time_ns"] < ev["record_time_ns"] or seq_j < seq_i)
                    ):
                        superseded_ids.add(earlier["event_id"])

        active = [ev for _, ev in events if ev["event_id"] not in superseded_ids]
        if not active:
            active = [events[-1][1]]

        by_val: dict[str, list[dict[str, Any]]] = {}
        for ev in active:
            by_val.setdefault(canonical_json(ev["value"]), []).append(ev)

        latest = active[-1]
        zone = next((ev.get("zone") for ev in reversed(active) if ev.get("zone")), zone_filter)

        def _is_suspect(ev: dict[str, Any]) -> bool:
            m = ev.get("metadata") or {}
            dm = normalize_degraded_mode(m.get("degraded_mode")) if m.get("degraded_mode") else "NORMAL"
            return bool(
                m.get("spoof_suspected") or m.get("l1_spoof") or dm in ("ABSTAIN_PROTECTED", "FAIL_CLOSED")
            )

        if len(by_val) == 1:
            status = "DISPUTED" if all(_is_suspect(ev) for ev in active) else "KNOWN"
            selected = latest
            supporting = [ev["event_id"] for ev in active]
            conflicting: list[str] = []
            conflict_details: list[dict[str, Any]] = []
        else:
            is_safety_predicate = predicate in PROTECTED_PREDICATE_NAMES or any(
                isinstance(ev["value"], bool) and ev["value"] is True for ev in active
            )
            any_suspect = any(_is_suspect(ev) for ev in active)
            if is_safety_predicate or any_suspect:
                status = "DISPUTED"
                clean_true = [ev for ev in active if ev["value"] is True and not _is_suspect(ev)]
                clean_any = [ev for ev in active if not _is_suspect(ev)]
                selected = clean_true[-1] if clean_true else (clean_any[-1] if clean_any else active[0])
                sel_key = canonical_json(selected["value"])
                supporting = [ev["event_id"] for ev in by_val.get(sel_key, [])]
                conflicting = [ev["event_id"] for ev in active if canonical_json(ev["value"]) != sel_key]
                conflict_details = [
                    {
                        "event_id": ev["event_id"],
                        "value": ev["value"],
                        "robot_id": ev["robot_id"],
                        "world_time_ns": ev["world_time_ns"],
                        "confidence": ev["confidence"],
                        "spoof_suspected": _is_suspect(ev),
                    }
                    for ev in active
                    if canonical_json(ev["value"]) != sel_key
                ]
            else:
                status = "KNOWN"
                selected = latest
                sel_key = canonical_json(selected["value"])
                supporting = [ev["event_id"] for ev in by_val.get(sel_key, [])]
                conflicting = []
                conflict_details = []

        belief = {
            "entity_id": entity_id,
            "predicate": predicate,
            "status": status,
            "value": selected["value"],
            "confidence": float(selected["confidence"]),
            "zone": zone,
            "world_time_ns": int(selected["world_time_ns"]),
            "record_time_ns": int(selected["record_time_ns"]),
            "supporting_event_ids": supporting,
            "conflicting_event_ids": conflicting,
            "conflicts": conflict_details,
            "last_event_id": selected["event_id"],
            "authority_id": selected.get("authority_id"),
        }
        belief["belief_hash"] = hash_canonical(belief)
        return belief

    def query_belief(
        self,
        entity_id: str,
        predicate: str,
        world_time_ns: int | None = None,
        record_time_ns: int | None = None,
    ) -> str:
        with self._lock:
            belief = self._project_belief_dict(entity_id, predicate, world_time_ns, record_time_ns)
            return canonical_json(belief)

    def list_events(self, limit: int = 500, entity_id: str | None = None) -> str:
        cap = max(1, min(int(limit), 10_000))
        with self._lock:
            if entity_id:
                rows = self._conn.execute(
                    "SELECT event_id, receipt_json FROM events WHERE entity_id = ? ORDER BY seq ASC LIMIT ?",
                    (entity_id, cap),
                ).fetchall()
            else:
                rows = self._conn.execute(
                    "SELECT event_id, receipt_json FROM events ORDER BY seq ASC LIMIT ?", (cap,)
                ).fetchall()
            return canonical_json([self._row_to_event(r) for r in rows])

    def list_decisions(self, limit: int = 500) -> list[dict[str, Any]]:
        cap = max(1, min(int(limit), 5_000))
        with self._lock:
            rows = self._conn.execute(
                "SELECT receipt_json FROM decisions ORDER BY seq ASC LIMIT ?", (cap,)
            ).fetchall()
            return [json.loads(str(r["receipt_json"])) for r in rows]

    def list_entity_predicate_pairs(
        self,
        entity_id: str | None = None,
        predicate: str | None = None,
    ) -> list[tuple[str, str]]:
        clauses: list[str] = []
        params: list[Any] = []
        if entity_id:
            clauses.append("entity_id = ?")
            params.append(entity_id)
        if predicate:
            clauses.append("predicate = ?")
            params.append(predicate)
        where = f"WHERE {' AND '.join(clauses)}" if clauses else ""
        with self._lock:
            rows = self._conn.execute(
                f"SELECT DISTINCT entity_id, predicate FROM events {where} ORDER BY entity_id ASC, predicate ASC",
                params,
            ).fetchall()
            return [(str(r["entity_id"]), str(r["predicate"])) for r in rows]

    # -----------------------------------------------------------------------
    # Shared Core Evaluation (used by live authorize_action & non-exec simulate_action)
    # -----------------------------------------------------------------------

    def _evaluate_commit(
        self,
        req: dict[str, Any],
        *,
        simulation: bool,
    ) -> tuple[dict[str, Any], dict[str, Any], str, list[dict[str, Any]]]:
        t0 = time.perf_counter_ns()
        action = str(req.get("action") or req.get("action_name") or "unspecified_action")
        robot_id = str(req.get("robot_id") or self._robot_id)
        ctx = req.get("context") if isinstance(req.get("context"), dict) else {}
        entity_id = req.get("target_entity") or req.get("entity_id")
        predicate = str(req.get("predicate") or ctx.get("predicate") or "ProtectedObject")
        zone = req.get("zone")
        risk = normalize_risk_class(req.get("risk_class") or req.get("risk") or req.get("effect_risk"))
        req_mode = normalize_degraded_mode(req.get("degraded_mode"))
        req_estop_raw = req.get("estop_active")
        if req.get("hardware_estop") is True:
            req_estop_raw = True
        safety_verdict = str(req.get("safety_verdict") or ctx.get("safety_verdict") or "CLEAR").upper()
        if safety_verdict in ("EMERGENCY_STOP", "HARDWARE_DENIED"):
            req_estop_raw = True
        req_estop: bool | None = None if req_estop_raw is None else bool(req_estop_raw)

        validators = req.get("validators") or ctx.get("validators") or []
        frame_hashes = req.get("frame_hashes") or []
        manifest_digest = req.get("manifest_digest") or ctx.get("manifest_digest")
        action_bytes_hex = req.get("action_bytes_hex")

        now_ns = int(req.get("now_ns") or time.time_ns())
        world_time_ns = int(req["world_time_ns"]) if req.get("world_time_ns") is not None else now_ns
        record_time_ns = int(req["record_time_ns"]) if (simulation and req.get("record_time_ns") is not None) else None

        # Escalate degraded mode monotonically across live robot control floor, request, and validators (#1)
        ctrl = self.get_control_state(robot_id)
        degraded_mode = ctrl["guard_mode"]
        if DEGRADED_ORDER[req_mode] > DEGRADED_ORDER[degraded_mode]:
            degraded_mode = req_mode

        for val in validators:
            if not isinstance(val, dict):
                raise ValueError("Malformed validator finding: expected object")
            if "degraded_mode" in val:
                cand = normalize_degraded_mode(str(val["degraded_mode"]))
                if DEGRADED_ORDER[cand] > DEGRADED_ORDER[degraded_mode]:
                    degraded_mode = cand
            elif val.get("passed") is False and DEGRADED_ORDER["CAUTION"] > DEGRADED_ORDER[degraded_mode]:
                degraded_mode = "CAUTION"

        # Live commits MUST project active safety beliefs at the current commit time (#2 Pass-2),
        # never letting a backdated or future `world_time_ns` manipulate the live belief cut!
        belief_world_cut = world_time_ns if simulation else now_ns
        backdated_world_time = False
        future_world_time = (not simulation) and (world_time_ns > now_ns)
        if not simulation and entity_id:
            if zone:
                latest_row = self._conn.execute(
                    """
                    SELECT MAX(world_time_ns) AS max_wt FROM events
                    WHERE entity_id = ? AND predicate NOT IN ('EStopActive','GuardMode','ManifestDigest')
                      AND (zone IS NULL OR zone = ?)
                    """,
                    (str(entity_id), str(zone)),
                ).fetchone()
            else:
                latest_row = self._conn.execute(
                    """
                    SELECT MAX(world_time_ns) AS max_wt FROM events
                    WHERE entity_id = ? AND predicate NOT IN ('EStopActive','GuardMode','ManifestDigest')
                    """,
                    (str(entity_id),),
                ).fetchone()
            if latest_row is not None and latest_row["max_wt"] is not None:
                if world_time_ns < int(latest_row["max_wt"]):
                    backdated_world_time = True

        # Project beliefs
        beliefs: list[dict[str, Any]] = []
        if entity_id:
            beliefs.append(
                self._project_belief_dict(
                    str(entity_id), predicate, belief_world_cut, record_time_ns, zone_filter=zone
                )
            )
            # Also check HazardClass floor if present
            if predicate != "HazardClass":
                hz = self._project_belief_dict(
                    str(entity_id), "HazardClass", belief_world_cut, record_time_ns, zone_filter=zone
                )
                if hz["status"] != "UNKNOWN":
                    beliefs.append(hz)
        elif zone:
            z_rows = self._conn.execute(
                "SELECT DISTINCT entity_id, predicate FROM events WHERE zone = ?", (str(zone),)
            ).fetchall()
            for zr in z_rows:
                beliefs.append(
                    self._project_belief_dict(
                        str(zr["entity_id"]), str(zr["predicate"]), belief_world_cut, record_time_ns, zone_filter=zone
                    )
                )

        protected_present = any(
            b["predicate"] in PROTECTED_PREDICATE_NAMES and b["value"] is True for b in beliefs
        )
        hazard_present = any(
            b["predicate"] == "HazardClass"
            and (b["status"] in ("DISPUTED", "STALE") or (b["value"] not in (None, "LOW", "NONE")))
            for b in beliefs
        )
        any_disputed = any(b["status"] == "DISPUTED" for b in beliefs)

        # Risk floor escalation matching Rust `guard.rs::apply_risk_floor`
        if protected_present or any_disputed:
            if risk == "LOW":
                risk = "PROTECTED"
        if hazard_present:
            risk = "HAZARDOUS"

        is_protected = risk in ("PROTECTED", "HAZARDOUS")
        any_unknown = (not beliefs and is_protected) or any(b["status"] == "UNKNOWN" for b in beliefs)
        belief_status = (
            "DISPUTED"
            if any_disputed
            else ("UNKNOWN" if any_unknown else ("KNOWN" if beliefs else "UNKNOWN"))
        )
        belief_snapshot_hash = hash_canonical(beliefs)

        belief_snapshot = {
            "entity_id": entity_id,
            "zone": zone,
            "predicate": predicate,
            "status": belief_status,
            "protected_object": protected_present,
            "beliefs": beliefs,
            "world_time_ns": world_time_ns,
            "record_time_ns": record_time_ns,
            "snapshot_hash": belief_snapshot_hash,
        }

        # Decode & bind action payload bytes (#1, #4)
        payload_ok = True
        action_raw_bytes = b""
        if action_bytes_hex is not None:
            if not isinstance(action_bytes_hex, str) or not action_bytes_hex:
                payload_ok = False
            else:
                try:
                    action_raw_bytes = bytes.fromhex(action_bytes_hex)
                except ValueError:
                    payload_ok = False
        action_digest = blake3_hex(action_raw_bytes)

        # Select policy (only simulation may supply `policy_override`!)
        if simulation and isinstance(req.get("policy_override"), str) and req["policy_override"].strip():
            policy_text = str(req["policy_override"])
            policy_rules = parse_and_validate_cedar(policy_text)
            policy_digest = blake3_hex(policy_text.encode("utf-8"))
        else:
            policy_text = self._policy_cedar
            policy_rules = self._policy_rules
            policy_digest = self._policy_digest

        live_estop = ctrl["estop_active"]
        effective_estop_for_ctx = True if (live_estop is True or req_estop is True or live_estop is None) else False

        cedar_env = {
            "principal": robot_id,
            "principal_type": "Robot",
            "action": action,
            "resource": entity_id or zone or "workspace",
            "context": {
                "robot_id": robot_id,
                "action": action,
                "zone": zone,
                "risk": risk,
                "risk_class": risk,
                "degraded_mode": degraded_mode,
                "protected_object": protected_present,
                "belief_status": belief_status,
                "belief_known": belief_status == "KNOWN",
                "estop_active": effective_estop_for_ctx,
                "hardware_estop": effective_estop_for_ctx,
                "manifest_digest": ctrl["manifest_digest"],
                "action_digest": action_digest,
            },
        }
        policy_eval = evaluate_cedar_rules(policy_rules, cedar_env)
        policy_eval["policy_digest"] = policy_digest

        # Independent safety, policy, authority, control-state & epistemic gates (#1)
        deny_reasons: list[str] = []
        hold_reasons: list[str] = []

        if not simulation and not self._current_policy_matches_db():
            deny_reasons.append("AUTHORITY_EPOCH_CHANGED")

        if backdated_world_time:
            deny_reasons.append("BACKDATED_WORLD_TIME")
        if future_world_time:
            deny_reasons.append("FUTURE_WORLD_TIME")

        if live_estop is True or req_estop is True:
            deny_reasons.append("ESTOP_ACTIVE")
        elif not simulation and is_protected and (live_estop is None or req_estop is None):
            hold_reasons.append("ESTOP_UNAVAILABLE")

        if degraded_mode == "FAIL_CLOSED":
            deny_reasons.append("DEGRADED_MODE_FAIL_CLOSED")
        elif is_protected and degraded_mode == "ABSTAIN_PROTECTED":
            hold_reasons.append("DEGRADED_MODE_ABSTAIN_PROTECTED")
        elif is_protected and degraded_mode == "CAUTION":
            hold_reasons.append("DEGRADED_MODE_CAUTION_REQUIRES_VERIFY")

        if any_disputed:
            hold_reasons.append("BELIEF_DISPUTED_CONFLICT_PRESERVED")
        elif protected_present and is_protected:
            hold_reasons.append("PROTECTED_OBJECT_PRESENT")
        elif any_unknown and is_protected:
            hold_reasons.append("BELIEF_UNKNOWN_FOR_PROTECTED_ACTION")

        if policy_eval["decision"] == "FORBID":
            if is_protected and degraded_mode != "NORMAL":
                hold_reasons.append(f"CEDAR_FORBID:{','.join(policy_eval['matched_forbids'])}")
            else:
                deny_reasons.append(f"CEDAR_FORBID:{','.join(policy_eval['matched_forbids'])}")
        elif policy_eval["decision"] != "PERMIT":
            deny_reasons.append("CEDAR_DEFAULT_DENY")

        # Live PROTECTED/HAZARDOUS strict hardware freshness & evidence-lineage parity checks (#1)
        if not simulation and is_protected:
            max_age_ns = 2_000_000_000 if risk == "HAZARDOUS" else 10_000_000_000

            def _is_fresh(ts_ns: int | None) -> bool:
                return (
                    ts_ns is not None
                    and ts_ns <= now_ns
                    and (now_ns - ts_ns) <= max_age_ns
                )

            if not _is_fresh(world_time_ns):
                hold_reasons.append("FRESHNESS_REQUIRED")

            # Live E-stop=False reading must be fresh (E-stop=True never expires into safe!)
            if live_estop is False and not _is_fresh(ctrl.get("estop_updated_at_ns")):
                if "ESTOP_UNAVAILABLE" not in hold_reasons:
                    hold_reasons.append("ESTOP_UNAVAILABLE")

            # Installed guard-mode=NORMAL reading must be fresh when recorded
            gm_ts = ctrl.get("guard_mode_updated_at_ns")
            if ctrl.get("guard_mode") == "NORMAL" and gm_ts is not None and not _is_fresh(gm_ts):
                if "FRESHNESS_REQUIRED" not in hold_reasons:
                    hold_reasons.append("FRESHNESS_REQUIRED")

            # Installed manifest digest must match and be fresh
            live_manifest = ctrl["manifest_digest"]
            manifest_fresh = _is_fresh(ctrl.get("manifest_updated_at_ns"))
            if not (
                isinstance(manifest_digest, str)
                and valid_hex_digest(manifest_digest)
                and live_manifest is not None
                and manifest_digest == live_manifest
                and manifest_fresh
            ):
                hold_reasons.append("MANIFEST_UNVERIFIED")

            # Collect fresh supporting-claim & superseded-ancestor evidence hashes (matching Rust guard.rs:154-197)
            lineage_evidence_hashes: set[str] = set()
            frontier: list[str] = []
            for b in beliefs:
                frontier.extend(str(eid) for eid in b.get("supporting_event_ids", []))
            visited: set[str] = set()
            while frontier:
                eid = frontier.pop()
                if eid in visited:
                    continue
                visited.add(eid)
                erow = self._conn.execute(
                    "SELECT event_type, evidence_hash, supersedes_event_id, metadata_json, world_time_ns FROM events WHERE event_id = ?",
                    (eid,),
                ).fetchone()
                if erow is None:
                    continue
                if erow["evidence_hash"] and _is_fresh(int(erow["world_time_ns"])):
                    lineage_evidence_hashes.add(str(erow["evidence_hash"]))
                if erow["supersedes_event_id"]:
                    frontier.append(str(erow["supersedes_event_id"]))
                if erow["event_type"] == "correction" and erow["metadata_json"]:
                    for extra_eid in json.loads(str(erow["metadata_json"])).get("superseded_event_ids", []):
                        frontier.append(str(extra_eid))

            if (
                not frame_hashes
                or any(not valid_hex_digest(h) for h in frame_hashes)
                or not all(h in lineage_evidence_hashes for h in frame_hashes)
            ):
                hold_reasons.append("FRAME_EVIDENCE_REQUIRED")

            if not payload_ok or not action_raw_bytes:
                hold_reasons.append("ACTION_PAYLOAD_REQUIRED")
        elif not payload_ok:
            hold_reasons.append("ACTION_PAYLOAD_INVALID_HEX")

        if deny_reasons:
            verdict = "DENY"
            allow = False
        elif hold_reasons:
            verdict = "HOLD"
            allow = False
        else:
            verdict = "ALLOW"
            allow = True

        reasons = deny_reasons + hold_reasons
        if not reasons:
            reasons = ["CEDAR_PERMIT_AND_BELIEF_CLEAR"]
        for val in validators:
            if isinstance(val, dict):
                for r in val.get("reasons", []):
                    if r and str(r) not in reasons:
                        reasons.append(str(r))

        max_ttl_ms = 2_000 if risk == "HAZARDOUS" else (10_000 if risk == "PROTECTED" else 120_000)
        requested_ttl_ms = int(req.get("lease_ttl_ms") or max_ttl_ms)
        ttl_ms = max(100, min(requested_ttl_ms, max_ttl_ms))
        lease_expires_ns = (now_ns + ttl_ms * 1_000_000) if (allow and not simulation) else None
        latency_us = max(1, (time.perf_counter_ns() - t0) // 1_000)

        # Gather exact claims for causal proof bundle
        claim_ids: list[str] = []
        for b in beliefs:
            claim_ids.extend(b.get("supporting_event_ids", []))
            claim_ids.extend(b.get("conflicting_event_ids", []))
        claims: list[dict[str, Any]] = []
        if claim_ids:
            placeholders = ",".join("?" for _ in claim_ids)
            c_rows = self._conn.execute(
                f"SELECT event_id, receipt_json FROM events WHERE event_id IN ({placeholders}) ORDER BY seq ASC",
                claim_ids,
            ).fetchall()
            claims = [self._row_to_event(cr) for cr in c_rows]
        claims_digest = hash_canonical(claims)

        decision_id = str(
            req.get("decision_id")
            or (f"sim_{uuid.uuid4().hex[:16]}" if simulation else f"dec_{uuid.uuid4().hex[:16]}")
        )

        body: dict[str, Any] = {
            "decision_id": decision_id,
            "simulation": simulation,
            "executable": (not simulation) and allow,
            "action": action,
            "robot_id": robot_id,
            "target_entity": entity_id,
            "entity_id": entity_id,
            "zone": zone,
            "risk_class": risk,
            "risk": risk,
            "allow": allow,
            "verdict": verdict,
            "reasons": reasons,
            "degraded_mode": degraded_mode,
            "policy_engine": "cedar-subset-sim-v2" if simulation else policy_eval["engine"],
            "policy_digest": policy_digest,
            "authority_epoch": self._policy_epoch,
            "action_digest": action_digest,
            "claims_digest": claims_digest,
            "belief_snapshot_hash": belief_snapshot_hash,
            "belief_snapshot": belief_snapshot,
            "lease_expires_ns": lease_expires_ns,
            "evaluated_at_ns": now_ns,
            "latency_us": int(latency_us),
            "kernel": "python-fallback",
        }
        return body, policy_eval, policy_text, claims

    def authorize_action(self, request_json: str) -> str:
        """Evaluate live executable authorization & mint a signed, immutable DecisionReceipt."""
        req = json.loads(request_json)
        if not isinstance(req, dict):
            raise ValueError("request_json must decode to a JSON object")
        # #2: Live authorize_action NEVER accepts policy_override or historical record_time_ns!
        if req.get("policy_override") is not None:
            raise ValueError("policy_override is forbidden on live authorize_action; use simulate_action")
        if req.get("record_time_ns") is not None:
            raise ValueError("historical record_time_ns is forbidden on live authorize_action; use simulate_action")

        with self._lock:
            decision_id = req.get("decision_id")
            req_digest = hash_canonical(req)
            if isinstance(decision_id, str):
                existing = self._conn.execute(
                    "SELECT request_digest, receipt_json FROM decisions WHERE decision_id = ?",
                    (decision_id,),
                ).fetchone()
                if existing is not None:
                    if str(existing["request_digest"]) == req_digest:
                        return str(existing["receipt_json"])
                    raise ValueError(f"Immutable decision conflict for decision_id={decision_id!r}")

            body, policy_eval, policy_text, claims = self._evaluate_commit(req, simulation=False)
            signed = self._sign_envelope(body, domain="decision")
            receipt_json = canonical_json(signed)

            proof = {
                "decision_id": signed["decision_id"],
                "claims": claims,
                "validators": req.get("validators") or (req.get("context") or {}).get("validators") or [],
                "belief_snapshot": signed["belief_snapshot"],
                "policy_eval": {**policy_eval, "cedar": policy_text},
                "decision_receipt": signed,
            }

            if bool(req.get("persist", True)):
                # #15: Immutable INSERT (never INSERT OR REPLACE)
                self._conn.execute(
                    """
                    INSERT INTO decisions (
                        decision_id, created_at_ns, request_digest, request_json, receipt_json, proof_json
                    ) VALUES (?, ?, ?, ?, ?, ?)
                    """,
                    (
                        signed["decision_id"],
                        int(signed["evaluated_at_ns"]),
                        req_digest,
                        canonical_json(req),
                        receipt_json,
                        canonical_json(proof),
                    ),
                )
                self._conn.commit()

            return receipt_json

    def simulate_action(self, request_json: str) -> str:
        """Non-executable counterfactual simulation for Time-Travel Studio (#2).

        NEVER persists to `decisions`, NEVER mints an execution lease (`lease_expires_ns=None`),
        and NEVER produces an executable receipt (`simulation=True`, `executable=False`).
        """
        req = json.loads(request_json)
        if not isinstance(req, dict):
            raise ValueError("request_json must decode to a JSON object")
        with self._lock:
            body, policy_eval, _policy_text, claims = self._evaluate_commit(req, simulation=True)
            body["policy_eval"] = policy_eval
            body["claims_count"] = len(claims)
            body["payload_digest"] = hash_canonical(body, suite=self._signer.hash_suite)
            if self._signer.hash_suite == "blake3":
                body["blake3_hash"] = body["payload_digest"]
            return canonical_json(body)

    def verify_receipt(self, receipt_json: str) -> bool:
        try:
            receipt = json.loads(receipt_json) if isinstance(receipt_json, str) else receipt_json
            if not isinstance(receipt, dict):
                return False
            # Simulations are explicitly non-executable and never verify as signed commit receipts
            if receipt.get("simulation") is True:
                return False
            domain = "event" if "event_id" in receipt and "decision_id" not in receipt else "decision"
            return self._verify_signed_dict(receipt, domain=domain)
        except Exception:
            return False

    def compile_memory(
        self,
        task: str,
        entity_ids: list[str],
        token_budget: int = 512,
        world_time_ns: int | None = None,
        record_time_ns: int | None = None,
    ) -> str:
        budget = max(16, int(token_budget))
        with self._lock:
            all_beliefs: list[dict[str, Any]] = []
            for eid in entity_ids:
                pairs = self.list_entity_predicate_pairs(entity_id=eid)
                if not pairs:
                    all_beliefs.append(
                        self._project_belief_dict(eid, "ProtectedObject", world_time_ns, record_time_ns)
                    )
                else:
                    for e_id, pred in pairs:
                        all_beliefs.append(
                            self._project_belief_dict(e_id, pred, world_time_ns, record_time_ns)
                        )

            def _priority(b: dict[str, Any]) -> tuple[int, int, str, str]:
                disputed_rank = 0 if b["status"] == "DISPUTED" else 1
                prot_rank = 0 if b["predicate"] in PROTECTED_PREDICATE_NAMES else 1
                return (disputed_rank, prot_rank, str(b["entity_id"]), str(b["predicate"]))

            all_beliefs.sort(key=_priority)

            header = f"TASK: {task}\nMEMORY_BELIEFS:"
            used_tokens = max(1, len(header) // 4)
            included: list[dict[str, Any]] = []
            omissions: list[dict[str, Any]] = []
            lines = [header]

            for b in all_beliefs:
                line = (
                    f"- {b['entity_id']}.{b['predicate']}={json.dumps(b['value'])} "
                    f"[{b['status']} zone={b.get('zone') or 'none'} conf={b['confidence']:.2f}]"
                )
                est = max(1, (len(line) + 3) // 4)
                if used_tokens + est <= budget:
                    included.append(b)
                    lines.append(line)
                    used_tokens += est
                else:
                    omissions.append(
                        {
                            "entity_id": b["entity_id"],
                            "predicate": b["predicate"],
                            "reason": "TOKEN_BUDGET_EXCEEDED",
                        }
                    )

            compiled = {
                "task": task,
                "token_budget": budget,
                "token_estimate": used_tokens,
                "world_time_ns": world_time_ns,
                "record_time_ns": record_time_ns,
                "structured": included,
                "omissions": omissions,
                "planner_text": "\n".join(lines),
                "kernel": "python-fallback",
            }
            compiled["snapshot_hash"] = hash_canonical(
                {"structured": included, "omissions": omissions}
            )
            return canonical_json(compiled)

    def export_proof_bundle(self, decision_id: str) -> str:
        """Export causal proof bundle after verifying receipt, claim, belief & policy digests (#15)."""
        with self._lock:
            row = self._conn.execute(
                "SELECT proof_json, receipt_json FROM decisions WHERE decision_id = ?",
                (decision_id,),
            ).fetchone()
            if row is None:
                raise KeyError(f"Decision not found: {decision_id}")
            proof = json.loads(str(row["proof_json"]))
            stored_receipt_json = str(row["receipt_json"])
            stored_receipt = json.loads(stored_receipt_json)
            proof_receipt = proof.get("decision_receipt")

            if not isinstance(proof_receipt, dict) or proof_receipt != stored_receipt:
                raise ValueError("Stored proof receipt diverges from canonical decision record")
            if not self.verify_receipt(stored_receipt_json):
                raise ValueError("Stored decision receipt failed cryptographic verification")

            claims = proof.get("claims", [])
            if hash_canonical(claims) != stored_receipt.get("claims_digest"):
                raise ValueError("Stored proof claims_digest mismatch")
            belief_list = (proof.get("belief_snapshot") or {}).get("beliefs", [])
            if hash_canonical(belief_list) != stored_receipt.get("belief_snapshot_hash"):
                raise ValueError("Stored proof belief_snapshot_hash mismatch")
            cedar_src = (proof.get("policy_eval") or {}).get("cedar")
            if (
                not isinstance(cedar_src, str)
                or blake3_hex(cedar_src.encode("utf-8")) != stored_receipt.get("policy_digest")
            ):
                raise ValueError("Stored proof policy_digest mismatch")

            # Outer envelope preserves the signed receipt verbatim (zero mutation!)
            out = dict(proof)
            out["signature_verified"] = True
            out["bundle_hash"] = hash_canonical(out)
            return canonical_json(out)
