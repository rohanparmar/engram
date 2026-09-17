"""Model-facing CAD inspection and nominal proposal checks, never mission authority.

The accepted denominator comes from Design, not model-authored requirements.
Current reservations, energy, measured reach and canonical plan admission remain
the mission owner's responsibility. A successful check is not a committed plan.
"""

from dataclasses import asdict
import hashlib
import json

import jsonschema

from engram_swarm.cad import CadError, PlanProposal, PlanTask
from .codex import MAX_TOOL_BYTES, Tool, _json


def _object(properties):
    return {
        "type": "object",
        "properties": properties,
        "required": list(properties),
        "additionalProperties": False,
    }


NAME = {"type": "string", "pattern": "^[a-z][a-z0-9._-]{0,63}$", "maxLength": 64}
WORKER = {"type": "string", "pattern": "^[A-Z][A-Z0-9]{0,15}$", "maxLength": 16}
INSPECT = _object(
    {
        "element": NAME,
        "after": {"type": "string", "maxLength": 160},
        "limit": {"type": "integer", "minimum": 1, "maximum": 8},
    }
)
PROPOSE = _object(
    {
        "goalSha256": {"type": "string", "pattern": "^[0-9a-f]{64}$", "maxLength": 64},
        "tasks": {
            "type": "array",
            "minItems": 1,
            "maxItems": 34,
            "items": _object(
                {
                    "element": NAME,
                    "workers": {"type": "array", "items": WORKER, "minItems": 1, "maxItems": 2},
                    "after": {"type": "array", "items": NAME, "maxItems": 28},
                }
            ),
        },
    }
)


class CadTools:
    """One immutable design plus caller-provided nominal stock/manifest bindings.

    This object contains no plan projection, state mutation or completion tool.
    Its input capabilities must come from trusted current manifest resolution;
    its result deliberately does not establish runtime feasibility or authority.
    """

    def __init__(self, design, *, accepted_goal_sha256, trusted_capabilities, stock_part_names):
        if accepted_goal_sha256 != design.goal_sha256:
            raise CadError("GOAL_CONFLICT", "OPERATOR_REVISION_REQUIRED")
        self._design = design
        self._capabilities = tuple(trusted_capabilities)
        self._stock = tuple(stock_part_names)
        catalogue = design.inspect("design")
        installed = {m.mate_name: m.installed_part_name for m in catalogue.mates}
        self._requirements = {p.part_name: [] for p in catalogue.parts}
        self._requirements.update({a.assembly_name: [] for a in catalogue.assemblies})
        for requirement in catalogue.requirements:
            element = (
                installed[requirement.cad_element_name]
                if requirement.kind == "mate"
                else requirement.cad_element_name
            )
            self._requirements[element].append(requirement.requirement_name)
        self._required_count = len(catalogue.requirements)

    def tools(self):
        return (
            Tool(
                "inspect_cad",
                "Read paged frozen CAD geometry, mates and required work. No physical observations.",
                INSPECT,
                lambda call: self._handle("inspect_cad", INSPECT, call),
            ),
            Tool(
                "propose_plan",
                "Check a complete same-goal DAG: one node per part and assembly inspection. Requirements are immutable. This only checks nominal feasibility; it does NOT commit, assign, dispatch or complete work.",
                PROPOSE,
                lambda call: self._handle("propose_plan", PROPOSE, call),
            ),
        )

    def _base(self):
        return {
            "designSha256": self._design.design_sha256,
            "goalSha256": self._design.goal_sha256,
            "requiredCount": self._required_count,
            "physicalEffectVerified": False,
        }

    async def _handle(self, operation, schema, call):
        try:
            # Repeat validation at the handler seam; do not rely on one provider.
            if len(_json(call.arguments)) > MAX_TOOL_BYTES or not jsonschema.Draft202012Validator(
                schema
            ).is_valid(call.arguments):
                return {"error": "INVALID_ARGUMENT"}
            result = (
                self._inspect(call.arguments)
                if operation == "inspect_cad"
                else self._propose(call.arguments)
            )
            if len(_json(result)) > MAX_TOOL_BYTES:
                return {"error": "RESPONSE_BOUND_EXCEEDED"}
            return result
        except CadError as error:
            return {"error": error.code, "reason": error.reason}
        except (ValueError, TypeError, RecursionError):
            return {"error": "INVALID_ARGUMENT"}

    def _inspect(self, arguments):
        inspection = self._design.inspect(arguments["element"])
        items = []
        for kind, values, name in (
            ("assembly", inspection.assemblies, "assembly_name"),
            ("part", inspection.parts, "part_name"),
            ("mate", inspection.mates, "mate_name"),
            ("requirement", inspection.requirements, "requirement_name"),
        ):
            for value in values:
                items.append(
                    {"key": kind + ":" + getattr(value, name), "kind": kind, "value": asdict(value)}
                )
        items.sort(key=lambda item: item["key"])
        cursor = arguments["after"]
        if cursor and cursor not in {item["key"] for item in items}:
            return {"error": "INVALID_CURSOR"}
        remaining = [item for item in items if item["key"] > cursor]
        result = {
            **self._base(),
            "frame": "SI; Z-up; xyzw; assembly-local",
            "tolerances": asdict(inspection.tolerances),
            "items": [],
            "nextAfter": "",
        }
        for item in remaining[: int(arguments["limit"])]:
            result["items"].append(item)
            result["nextAfter"] = item["key"] if len(result["items"]) < len(remaining) else ""
            if len(_json(result)) > MAX_TOOL_BYTES:
                result["items"].pop()
                if not result["items"]:
                    return {"error": "RESPONSE_BOUND_EXCEEDED"}
                result["nextAfter"] = result["items"][-1]["key"]
                break
        return result

    def _propose(self, arguments):
        tasks = []
        for task in arguments["tasks"]:
            element = task["element"]
            if element not in self._requirements:
                return {"error": "UNKNOWN_CAD_ELEMENT"}
            tasks.append(
                PlanTask(
                    element,
                    element,
                    tuple(self._requirements[element]),
                    tuple(task["after"]),
                    tuple(task["workers"]),
                )
            )
        checked = self._design.validate_plan(
            PlanProposal(arguments["goalSha256"], tuple(tasks)),
            trusted_capabilities=self._capabilities,
            stock_part_names=self._stock,
        )
        material = {
            "schema": "engram.swarm-demo/nominal-plan-proposal.v1",
            "proposal": arguments,
            "design": self._design.design_sha256,
            "capabilities": [asdict(c) for c in self._capabilities],
            "stock": self._stock,
        }
        digest = hashlib.sha256(
            json.dumps(material, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        ).hexdigest()
        return {
            **self._base(),
            "proposalSha256": digest,
            "nominallyFeasible": checked.nominally_feasible,
            "issues": list(checked.issues[:32]),
            "issueCount": len(checked.issues),
            "coveredRequirementCount": len(checked.covered_requirement_names),
            "taskOrder": list(checked.topological_task_names),
            "committed": False,
            "runtimeFeasibility": "NOT_CHECKED",
        }
