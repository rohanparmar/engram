"""Bounded model tools over the actual frozen CAD kernel, without authority."""

from copy import deepcopy
import json
import os
from pathlib import Path
import unittest

from engram_swarm.agents.codex import CodexDriver, MAX_TOOL_BYTES, ToolCall
from engram_swarm.agents.planner import CadTools
from engram_swarm.cad import CadError, Design, Pose, WorkerCapability
from tests.swarm.cad.test_design import candidate_plan, nominal_capabilities
from tests.swarm.agents.test_codex_driver import BINARY, provider


class CadToolTests(unittest.IsolatedAsyncioTestCase):
    @classmethod
    def setUpClass(cls):
        cls.design = Design.load_default()
        cls.capabilities = nominal_capabilities() + (
            WorkerCapability("I1", "4" * 64, ("inspection",), 0, 3, Pose((0, -0.8, 1)), False),
        )
        cls.stock = tuple(p.part_name for p in cls.design.inspect("design").parts)

    def setUp(self):
        self.planner = CadTools(
            self.design,
            accepted_goal_sha256=self.design.goal_sha256,
            trusted_capabilities=self.capabilities,
            stock_part_names=self.stock,
        )
        self.tools = {tool.name: tool for tool in self.planner.tools()}

    async def call(self, name, arguments):
        response = await self.tools[name].handler(ToolCall("thread", "turn", "call", arguments))
        self.assertLessEqual(
            len(json.dumps(response, separators=(",", ":")).encode()), MAX_TOOL_BYTES
        )
        return response

    async def test_model_can_inspect_all_original_requirements_in_bounded_pages(self):
        cursor, items = "", []
        while True:
            page = await self.call(
                "inspect_cad", {"element": "design", "after": cursor, "limit": 8}
            )
            self.assertEqual(page["goalSha256"], self.design.goal_sha256)
            self.assertEqual(page["requiredCount"], 96)
            self.assertFalse(page["physicalEffectVerified"])
            items.extend(page["items"])
            cursor = page["nextAfter"]
            if not cursor:
                break
        self.assertEqual(len([i for i in items if i["kind"] == "part"]), 28)
        self.assertEqual(len([i for i in items if i["kind"] == "assembly"]), 6)
        self.assertEqual(len([i for i in items if i["kind"] == "requirement"]), 96)
        self.assertEqual(len({i["key"] for i in items}), len(items))

    async def test_json_integer_spelling_has_the_same_page_semantics(self):
        integer = await self.call("inspect_cad", {"element": "design", "after": "", "limit": 1})
        decimal = await self.call("inspect_cad", {"element": "design", "after": "", "limit": 1.0})
        self.assertEqual(decimal, integer)

    def proposal(self):
        original = candidate_plan(self.design)
        names = {t.task_name: t.cad_element_name for t in original}
        return {
            "goalSha256": self.design.goal_sha256,
            "tasks": [
                {
                    "element": t.cad_element_name,
                    "workers": list(t.worker_names),
                    "after": [names[d] for d in t.depends_on],
                }
                for t in original
            ],
        }

    async def test_two_full_alternatives_validate_without_committing_or_completing_work(self):
        proposal = self.proposal()
        first = await self.call("propose_plan", proposal)
        self.assertTrue(first["nominallyFeasible"], first)
        self.assertEqual(first["coveredRequirementCount"], 96)
        self.assertEqual(len(first["taskOrder"]), 34)
        self.assertFalse(first["committed"])
        self.assertFalse(first["physicalEffectVerified"])
        alternative = deepcopy(proposal)
        alternative["tasks"].reverse()
        for task in alternative["tasks"]:
            if task["workers"] == ["A1"]:
                task["workers"] = ["L1"]
        second = await self.call("propose_plan", alternative)
        self.assertTrue(second["nominallyFeasible"], second)
        self.assertNotEqual(first["proposalSha256"], second["proposalSha256"])
        self.assertEqual(first, await self.call("propose_plan", proposal))

    async def test_incomplete_cyclic_solo_and_changed_goal_proposals_cannot_pass(self):
        original = self.proposal()
        cases = []
        missing = deepcopy(original)
        missing["tasks"] = [t for t in missing["tasks"] if t["element"] != "rack-01.tray-upper"]
        cases.append(missing)
        duplicate = deepcopy(original)
        duplicate["tasks"][-1] = deepcopy(duplicate["tasks"][0])
        cases.append(duplicate)
        cycle = deepcopy(original)
        cycle["tasks"][0]["after"] = [cycle["tasks"][0]["element"]]
        cases.append(cycle)
        solo = deepcopy(original)
        next(t for t in solo["tasks"] if t["element"] == "solar-01.panel")["workers"] = ["A1"]
        cases.append(solo)
        unsupported = deepcopy(original)
        next(t for t in unsupported["tasks"] if t["element"] == "solar-01.panel")["after"] = []
        cases.append(unsupported)
        changed = deepcopy(original)
        changed["goalSha256"] = "0" * 64
        cases.append(changed)
        for proposal in cases:
            with self.subTest(proposal=proposal):
                result = await self.call("propose_plan", proposal)
                self.assertFalse(result["nominallyFeasible"], result)
                self.assertFalse(result["committed"])
                self.assertEqual(result["taskOrder"], [])
        with self.assertRaises(CadError):
            CadTools(
                self.design,
                accepted_goal_sha256="0" * 64,
                trusted_capabilities=self.capabilities,
                stock_part_names=self.stock,
            )

    async def test_tool_inputs_cannot_inject_authority_requirements_paths_or_unbounded_data(self):
        cases = [
            ("inspect_cad", {"element": "../../private", "after": "", "limit": 8}),
            ("inspect_cad", {"element": "design", "after": "missing", "limit": 8}),
            ("inspect_cad", {"element": "design", "after": "", "limit": 9}),
            ("inspect_cad", {"element": "design", "after": "", "limit": float("nan")}),
            ("propose_plan", {**self.proposal(), "operatorApproved": True}),
            ("propose_plan", {**self.proposal(), "completed": True}),
        ]
        requirements = self.proposal()
        requirements["tasks"][0]["requirements"] = []
        cases.append(("propose_plan", requirements))
        for name, arguments in cases:
            with self.subTest(tool=name, arguments=arguments):
                self.assertIn("error", await self.call(name, arguments))

    async def test_finite_stock_and_trusted_capability_bindings_affect_feasibility_and_identity(
        self,
    ):
        for stock in (self.stock[:-1], self.stock + self.stock[:1]):
            planner = CadTools(
                self.design,
                accepted_goal_sha256=self.design.goal_sha256,
                trusted_capabilities=self.capabilities,
                stock_part_names=stock,
            )
            tool = next(t for t in planner.tools() if t.name == "propose_plan")
            result = await tool.handler(ToolCall("thread", "turn", "call", self.proposal()))
            self.assertFalse(result["nominallyFeasible"])
            self.assertIn("STOCK_MISMATCH", result["issues"])

    async def test_installed_codex_delivers_compact_plan_to_real_cad_handler(self):
        # Real app-server transport, forced local provider: not a LIVE model.
        with provider(tool="propose_plan", arguments=self.proposal()) as (server, url):
            result = await CodexDriver.boundary_fixture(binary=BINARY, fixture_url=url).run(
                goal="Check this synthetic construction proposal without committing it.",
                role="supervisor",
                tools=self.planner.tools(),
            )
        self.assertEqual(result.receipt["classification"], "LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE")
        self.assertEqual(result.receipt["status"], "COMPLETED")
        self.assertEqual(len(result.receipt["tool_calls"]), 1)
        self.assertIsNone(result.receipt["tool_calls"][0]["error"])
        self.assertFalse(server.auth_present)
        outputs = [
            item
            for item in server.requests[-1]["input"]
            if item.get("type") == "function_call_output"
        ]
        self.assertEqual(len(outputs), 1)
        if evidence := os.environ.get("ENGRAM_CAD_TOOLS_EVIDENCE"):
            Path(evidence).write_text(
                json.dumps(
                    {
                        "classification": "LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE",
                        "driver": result.receipt,
                        "provider_authorization_present": server.auth_present,
                        "proposal": self.proposal(),
                        "returned_tool_outputs": outputs,
                    },
                    indent=2,
                )
                + "\n"
            )
        self.assertIn(
            '"nominallyFeasible":true',
            json.dumps(outputs, separators=(",", ":")).replace('\\"', '"'),
        )
        self.assertIn(
            '"committed":false', json.dumps(outputs, separators=(",", ":")).replace('\\"', '"')
        )


if __name__ == "__main__":
    unittest.main()
