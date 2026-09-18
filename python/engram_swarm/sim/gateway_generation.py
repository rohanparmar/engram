"""Durable operator restart barrier, separate from immutable native configuration."""

import base64
import hashlib

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import _uuid
from .gateway_wire import canonical


class GenerationAuthority:
    def __init__(self, database, require):
        self.db, self.require = database, require
        self.db.execute(
            "CREATE TABLE IF NOT EXISTS generation_authority (singleton INTEGER PRIMARY KEY CHECK(singleton=1), generation TEXT NOT NULL, pending BLOB NOT NULL, configuration BLOB NOT NULL)"
        )
        self.db.execute(
            "CREATE TABLE IF NOT EXISTS generation_transitions (identity BLOB PRIMARY KEY, begin_request BLOB NOT NULL, actor BLOB NOT NULL, activation BLOB)"
        )
        row = self.db.execute(
            "SELECT generation,pending,configuration FROM generation_authority WHERE singleton=1"
        ).fetchone()
        self.current, self.pending, self.configuration = (
            (int(row[0]), bytes(row[1]), bytes(row[2])) if row else (0, b"", b"")
        )

    def initialize(self, generation, configuration):
        self.require(self.current == 0, "GENERATION_ALREADY_INITIALIZED")
        self.db.execute(
            "INSERT INTO generation_authority VALUES(1,?,?,?)",
            (str(generation), b"", configuration),
        )
        self.current, self.configuration = generation, configuration

    def references(self, owner):
        accepted = sorted(
            (identifier, record) for identifier, record in owner.grants.items() if record.accepted
        )
        self.require(len(accepted) <= 4096, "GENERATION_RECONCILIATION_LIMIT")
        references = []
        for identifier, record in accepted:
            owner.check_retained_cut(record)
            self.require(record.report is not None, "GENERATION_REPORT_UNAVAILABLE")
            references.append(
                wire.GatewayExecutionReconciliation(
                    execution_id=identifier,
                    report_cursor=record.report.report_cursor,
                    report_sha256=hashlib.sha256(canonical(record.report)).digest(),
                )
            )
        return references

    def state(self, owner, identity, references=None):
        if references is None:
            references = self.references(owner)
        return wire.GatewayReply(
            generation=wire.GatewayGenerationState(
                transition_id=identity,
                current_generation=self.current,
                dispatch_blocked=bool(self.pending) or owner.dispatch_fault or owner.world is None,
                required_reconciliation=references,
            )
        )

    def retained(self, owner, request, actor):
        # A new native boot has no restored World. Only the exact prior BEGIN
        # may read its durable barrier; it cannot initialize or activate one.
        self.require(
            request.phase == wire.GATEWAY_GENERATION_PHASE_BEGIN,
            "INITIALIZE_REQUIRED",
            wire.ERROR_CODE_DEPENDENCY_FAILED,
        )
        old = self.db.execute(
            "SELECT begin_request,actor FROM generation_transitions WHERE identity=?",
            (request.transition_id,),
        ).fetchone()
        self.require(old is not None, "INITIALIZE_REQUIRED", wire.ERROR_CODE_DEPENDENCY_FAILED)
        self.require(
            old == (canonical(request), actor),
            "GENERATION_TRANSITION_CONFLICT",
            wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
        )
        return self.state(owner, request.transition_id)

    def transition(self, owner, request, actor):
        self.require(
            request.phase
            in {
                wire.GATEWAY_GENERATION_PHASE_BEGIN,
                wire.GATEWAY_GENERATION_PHASE_ACTIVATE,
            },
            "GENERATION_PHASE_UNSUPPORTED",
        )
        _uuid(request.transition_id)
        self.require(
            request.configuration_sha256 == self.configuration
            and 0 < request.expected_generation < (1 << 64) - 1
            and request.next_generation == request.expected_generation + 1
            and (request.phase != wire.GATEWAY_GENERATION_PHASE_BEGIN or not request.reconciled),
            "GENERATION_TRANSITION_BINDING",
        )
        begin = wire.GatewayGenerationTransition()
        begin.CopyFrom(request)
        begin.phase = wire.GATEWAY_GENERATION_PHASE_BEGIN
        begin.ClearField("reconciled")
        encoded = canonical(begin)
        old = self.db.execute(
            "SELECT begin_request,actor,activation FROM generation_transitions WHERE identity=?",
            (request.transition_id,),
        ).fetchone()
        if old:
            self.require(
                old[:2] == (encoded, actor),
                "GENERATION_TRANSITION_CONFLICT",
                wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
            )
            if request.phase == wire.GATEWAY_GENERATION_PHASE_ACTIVATE:
                return self.activate(owner, request, old[2])
            return self.state(owner, request.transition_id)
        self.require(
            request.phase == wire.GATEWAY_GENERATION_PHASE_BEGIN,
            "GENERATION_BEGIN_REQUIRED",
            wire.ERROR_CODE_DEPENDENCY_FAILED,
        )
        self.require(
            not self.pending and request.expected_generation == self.current,
            "STALE_GENERATION",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        self.require(
            self.db.execute("SELECT count(*) FROM generation_transitions").fetchone()[0] < 1024,
            "GENERATION_TRANSITION_LIMIT",
            wire.ERROR_CODE_RATE_LIMITED,
        )
        with self.db:
            self.db.execute(
                "INSERT INTO generation_transitions VALUES(?,?,?,NULL)",
                (request.transition_id, encoded, actor),
            )
            self.db.execute(
                "UPDATE generation_authority SET pending=? WHERE singleton=1",
                (request.transition_id,),
            )
            self.db.execute(
                "UPDATE grants SET revoked='GENERATION_REPLACED' WHERE accepted=0 AND revoked=''"
            )
        self.pending = bytes(request.transition_id)
        for record in owner.grants.values():
            if not record.accepted and not record.revoked:
                record.revoked = "GENERATION_REPLACED"
        return self.state(owner, request.transition_id)

    def activate(self, owner, request, retained):
        encoded = canonical(request)
        if retained is not None:
            self.require(
                retained == encoded,
                "GENERATION_TRANSITION_CONFLICT",
                wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
            )
            return self.state(owner, request.transition_id)
        self.require(
            self.pending == request.transition_id and self.current == request.expected_generation,
            "STALE_GENERATION",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        self.require(len(request.reconciled) <= 4096, "GENERATION_RECONCILIATION_LIMIT")
        for reference in request.reconciled:
            _uuid(reference.execution_id)
            self.require(
                reference.report_cursor > 0 and len(reference.report_sha256) == 32,
                "GENERATION_RECONCILIATION_INVALID",
            )
        required = self.references(owner)
        self.require(
            not owner.dispatch_fault,
            "CHECKPOINT_UNAVAILABLE",
            wire.ERROR_CODE_UNKNOWN_EFFECT,
        )
        self.require(
            list(request.reconciled) == required,
            "GENERATION_RECONCILIATION_CHANGED",
            wire.ERROR_CODE_STALE_REVISION,
        )
        with self.db:
            self.db.execute(
                "UPDATE generation_transitions SET activation=? WHERE identity=?",
                (encoded, request.transition_id),
            )
            self.db.execute(
                "UPDATE generation_authority SET generation=?,pending=? WHERE singleton=1",
                (str(request.next_generation), b""),
            )
        self.current, self.pending = request.next_generation, b""
        # The owner thread cannot advance reports between validation and reply.
        return self.state(owner, request.transition_id, required)

    def snapshot(self):
        return {
            "current_generation": self.current,
            "pending_transition_id": self.pending.hex(),
            "configuration_sha256": self.configuration.hex(),
            "transitions": [
                {
                    "transition_id": bytes(identity).hex(),
                    "actor_id": bytes(actor).hex(),
                    "begin_protobuf_base64": base64.b64encode(begin).decode(),
                    "activation_protobuf_base64": base64.b64encode(activation).decode()
                    if activation is not None
                    else None,
                }
                for identity, begin, actor, activation in self.db.execute(
                    "SELECT identity,begin_request,actor,activation FROM generation_transitions ORDER BY identity"
                )
            ],
        }
