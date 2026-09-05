"""Shared operation request/response/negative bytes at the Python consumer seam."""

import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_operations import decode_operation, decode_reply  # noqa: E402
from engram.v1.common_pb2 import Scope  # noqa: E402
from engram.homewalk_demo import ContractError  # noqa: E402


class OperationContractTest(unittest.TestCase):
    def test_invalid_compiled_text_does_not_retain_private_error_cause(self):
        import traceback
        from engram.v1.homewalk_operations_pb2 import HomewalkOperation

        corpus = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/operations.json").read_text())
        case = next(case for case in corpus["cases"] if case["name"] == "world_compiled_text")
        operation = HomewalkOperation.FromString(bytes.fromhex(case["wire_hex"]))
        operation.world_read.compilation.views[0].content = b"private-compiled-source-xyz\xff"
        try:
            decode_operation(operation.SerializeToString(deterministic=True))
        except ContractError as error:
            self.assertIsNone(error.__cause__)
            self.assertIsNone(error.__context__)
            self.assertNotIn(
                "private-compiled-source-xyz", "".join(traceback.format_exception(error))
            )
        else:
            self.fail("malformed UTF-8 was accepted")

    def test_binary_routes_use_declared_arms_and_independent_capabilities(self):
        import yaml
        from engram.v1.homewalk_operations_pb2 import HomewalkOperation

        api = yaml.safe_load((ROOT / "api/homewalk-operations-v1.openapi.yaml").read_text())
        self.assertEqual(api["x-engram-implementation-status"], "CONTRACT_ONLY_NOT_ROUTED")
        expected = {
            "world_query": ("world_read", "MemoryCapability"),
            "episode_query": ("episode_read", "MemoryCapability"),
            "procedure_candidate": ("procedure_read", "ImportCapability"),
            "procedure_validation": ("procedure_read", "SimulatorCapability"),
            "procedure_activation": ("procedure_read", "ReviewCapability"),
            "applicability_query": ("applicability_read", "MemoryCapability"),
            "simulator_command": ("simulator_receipt", "SimulatorCapability"),
        }
        actual = {}
        for path in api["paths"].values():
            route = path["post"]
            request, response = route["x-engram-request-body"], route["x-engram-response-body"]
            self.assertIn(request, HomewalkOperation.DESCRIPTOR.fields_by_name)
            self.assertIn(response, HomewalkOperation.DESCRIPTOR.fields_by_name)
            self.assertNotIn("$ref", route["responses"])
            self.assertIn("200", route["responses"])
            actual[request] = (response, next(iter(route["security"][0])))
        self.assertEqual(actual, expected)
        schemes = api["components"]["securitySchemes"]
        self.assertEqual(len({scheme["name"] for scheme in schemes.values()}), 4)
        content = api["components"]["requestBodies"]["Operation"]["content"]
        self.assertEqual(set(content), {"application/x-protobuf"})

    def test_replies_bind_the_original_request_and_caller_scope(self):
        corpus = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/operations.json").read_text())
        for case in corpus["replies"]:
            with self.subTest(case=case["name"]):
                args = (
                    bytes.fromhex(case["reply_hex"]),
                    bytes.fromhex(case["request_hex"]),
                    Scope.FromString(bytes.fromhex(case["scope_hex"])),
                )
                if case["error"]:
                    with self.assertRaisesRegex(ContractError, "^" + case["error"] + "$"):
                        decode_reply(*args)
                else:
                    decode_reply(*args)

    def test_shared_operation_bytes(self):
        corpus = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/operations.json").read_text())
        for case in corpus["cases"]:
            with self.subTest(case=case["name"]):
                if case["error"]:
                    with self.assertRaisesRegex(ContractError, "^" + case["error"] + "$"):
                        decode_operation(bytes.fromhex(case["wire_hex"]))
                else:
                    result = decode_operation(bytes.fromhex(case["wire_hex"]))
                    self.assertEqual(result.contract_version, "engram.homewalk-operations/v2")


if __name__ == "__main__":
    unittest.main()
