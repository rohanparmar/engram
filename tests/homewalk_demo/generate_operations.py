#!/usr/bin/env python3
"""Independent C-02 operation bytes, never generated protobuf self-confirmation."""

import argparse
import hashlib
import json
from pathlib import Path

from generate_fixtures import field, message, uuid

OUTPUT = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/operations.json"
VERSION = "engram.homewalk-operations/v2"


def artifact(kind, name="synthetic-artifact", profile=1):
    return message(
        {1: [kind], 2: [message({1: [name], 2: ["v1"], 3: [bytes([kind]) * 32]})], 3: [profile]}
    )


def operations():
    scope = message({1: [uuid(10)], 2: [uuid(11)], 8: ["fixture-contract"], 11: [2]})
    selection = message({1: [uuid(1)], 2: [0]})
    step = {
        1: [uuid(30)],
        2: [uuid(31)],
        3: [uuid(32)],
        4: [uuid(33)],
        5: [2],
        6: [2],
        7: [selection],
    }
    episode = {
        1: [uuid(40)],
        2: [uuid(41)],
        3: [uuid(42)],
        4: [scope],
        5: ["Place the taught mug"],
        6: [uuid(43)],
        7: [selection],
        8: [b"\x55" * 32],
        9: [uuid(44)],
        10: [artifact(k) for k in range(1, 5)],
        11: [message(step)],
        12: [uuid(45)],
        13: [1],
    }
    cases = []

    def add(name, tag, body, error=None):
        cases.append(
            {
                "name": name,
                "wire_hex": (field(1, VERSION) + field(tag, message(body))).hex(),
                "error": error,
            }
        )

    add("episode_query", 4, {1: [uuid(40)]})
    cases.append(
        {
            "name": "superseded_unreleased_v1",
            "wire_hex": (
                field(1, "engram.homewalk-operations/v1") + field(4, message({1: [uuid(40)]}))
            ).hex(),
            "error": "unsupported_contract",
        }
    )
    add("episode_query_bad_uuid", 4, {1: [b"bad"]}, "invalid_argument")
    add("episode_read", 5, episode)
    add(
        "episode_unknown_pending",
        5,
        episode | {11: [message(step | {4: [], 5: [5], 6: [1], 7: []})]},
    )
    add("episode_cancelled_effect_achieved", 5, episode | {11: [message(step | {5: [4]})]})
    add("episode_success_effect_unknown", 5, episode | {11: [message(step | {6: [1], 7: []})]})
    for name, changes in (
        ("episode_no_scope", {4: []}),
        ("episode_no_revision", {13: []}),
        ("episode_no_planner_provenance", {10: []}),
        ("episode_duplicate_artifact", {10: [artifact(1)] * 4}),
        ("episode_duplicate_execution", {11: [message(step)] * 2}),
        ("episode_false_success_without_outcome", {11: [message(step | {4: []})]}),
        ("episode_achieved_without_observation", {11: [message(step | {7: []})]}),
        ("episode_unknown_termination", {11: [message(step | {5: [99]})]}),
        ("episode_unknown_effect", {11: [message(step | {6: [99]})]}),
        ("episode_missing_assessment_revision", {11: [message(step | {8: [uuid(55)]})]}),
    ):
        add(name, 5, episode | changes, "invalid_argument")
    now = message({1: [100], 2: [123]})
    earlier = message({1: [99], 2: [122]})
    key = message({1: [uuid(43)], 2: ["normal_location"], 3: [scope], 4: ["NORMAL_LOCATION_V1"]})
    context = message(
        {1: [uuid(50)], 4: [uuid(51)], 6: [uuid(10)], 7: [uuid(11)], 9: ["fixture-contract"]}
    )
    query = {
        1: [context],
        2: ["Put away the mug"],
        3: [uuid(41)],
        4: [uuid(43)],
        8: [b"\x01"],
        9: [1000],
        10: [256],
        11: [1024],
        14: [message({1: [scope], 2: [b"\x02"], 4: [uuid(52)]})],
    }
    world = {
        1: [message(query)],
        2: [key],
        3: [1],
        4: [now],
        7: [32],
        8: [1048576],
        9: [artifact(7)],
    }
    add("world_current", 2, world)
    add("world_historical", 2, world | {1: [message(query | {13: [1]})], 3: [2], 5: [now]})
    add(
        "world_diff_exact_nanoseconds",
        2,
        world | {1: [message(query | {13: [1]})], 3: [3], 5: [now], 6: [earlier]},
    )
    for name, change in (
        ("world_no_context", {1: [message(query | {1: []})]}),
        ("world_no_targets", {2: []}),
        ("world_duplicate_key", {2: [key, key]}),
        ("world_no_profile", {9: []}),
        ("world_wrong_profile_kind", {9: [artifact(8)]}),
        ("world_unbounded_items", {7: []}),
        ("world_unbounded_bytes", {8: []}),
        ("world_items_257", {7: [257]}),
        ("world_bytes_over_limit", {8: [1048577]}),
        ("world_unknown_mode", {3: [99]}),
        ("world_historical_missing_cut", {3: [2]}),
        ("world_diff_reverse_cuts", {3: [3], 5: [earlier], 6: [now]}),
        ("world_invalid_nanoseconds", {4: [message({1: [100], 2: [1000000000]})]}),
        (
            "world_profile_predicate_mismatch",
            {
                2: [
                    message(
                        {1: [uuid(43)], 2: ["observed_at"], 3: [scope], 4: ["NORMAL_LOCATION_V1"]}
                    )
                ]
            },
        ),
    ):
        add(name, 2, world | change, "invalid_argument")
    query_wire = field(1, VERSION) + field(2, message(world))
    query_digest = hashlib.sha256(b"ENGRAM\0HOMEWALK_OPERATION\0V1\0" + query_wire).digest()
    observation = {
        1: [selection],
        2: [earlier],
        3: [now],
        4: [message({1: [1], 2: [1]})],
        5: [b""],
        6: [2],
        7: [artifact(7)],
        10: [b"\x33" * 32],
    }
    belief = {
        1: [uuid(60)],
        2: [uuid(11)],
        3: [uuid(43)],
        4: ["normal_location"],
        5: [message({1: [uuid(61)]})],
        8: [2],
        9: [message({1: [earlier]})],
        10: [now],
        11: [message({1: ["projection"], 2: ["v1"], 3: [b"\x44" * 32]})],
        12: [message({1: ["adjudicator"], 2: ["v1"], 3: [b"\x45" * 32]})],
        13: [uuid(62)],
        17: [scope],
        18: [2],
    }
    item = {
        1: [key],
        2: [message(belief)],
        3: [uuid(63)],
        4: [1],
        5: [now],
        6: [message(observation)],
    }
    read = {1: [query_digest], 2: [scope], 3: [now], 4: [message(item)], 7: [artifact(13)]}

    def add_read(name, value, error=None):
        digest = hashlib.sha256(b"ENGRAM\0HOMEWALK_WORLD_READ\0V1\0" + message(value)).digest()
        add(name, 3, value | {6: [digest]}, error)

    add_read("world_read", read)
    add_read("world_missing_projection", read | {4: [message({1: [key]})]})
    compiled_view = {
        1: [2],
        2: ["Inspect the mug location before use."],
        3: ["text/plain; charset=utf-8"],
        4: [hashlib.sha256(b"Inspect the mug location before use.").digest()],
    }
    compilation = {
        1: [message(compiled_view)],
        2: [message({1: ["homewalk-compiler"], 2: ["v1"], 3: [b"\x66" * 32]})],
        3: [message({1: [101]})],
    }
    add_read("world_compiled_text", read | {8: [message(compilation)]})
    add_read(
        "world_compiled_hash_tampered",
        read | {8: [message(compilation | {1: [message(compiled_view | {4: [b"\x00" * 32]})]})]},
        "digest_conflict",
    )
    add_read(
        "world_compiled_expired",
        read | {8: [message(compilation | {3: [now]})]},
        "invalid_argument",
    )
    for name, changed_item in (
        ("world_read_unbound_belief", item | {2: [message(belief | {3: [uuid(99)]})]}),
        ("world_read_wrong_value_type", item | {2: [message(belief | {5: [message({5: [1]})]})]}),
        ("world_read_no_history", item | {3: []}),
        ("world_read_no_source", item | {6: []}),
        ("world_read_bad_age", item | {6: [message(observation | {4: [message({1: [99]})]})]}),
        (
            "world_read_future_source",
            item | {6: [message(observation | {2: [message({1: [101]})]})]},
        ),
        ("world_read_use_without_qualification", item | {6: [message(observation | {6: [1]})]}),
        ("world_read_struct_escape", item | {2: [message(belief | {19: [b""]})]}),
        ("world_read_future_projection", item | {5: [message({1: [101]})]}),
        (
            "world_read_wrong_evaluation_cut",
            item
            | {
                6: [
                    message(
                        observation
                        | {3: [message({1: [101], 2: [123]})], 4: [message({1: [2], 2: [1]})]}
                    )
                ]
            },
        ),
    ):
        add_read(name, read | {4: [message(changed_item)]}, "invalid_argument")
    add("world_read_bad_hash", 3, read | {6: [b"\x00" * 32]}, "digest_conflict")
    procedure = artifact(9, "synthetic-procedure", 2)
    binding = artifact(10, "synthetic-binding", 3)
    target = {
        1: ["engram.homewalk-simulator/v1"],
        2: [procedure],
        3: [binding],
        4: [artifact(6)],
        5: [artifact(5)],
        6: [artifact(2)],
        7: [artifact(8)],
        8: [uuid(80)],
        9: ["SIMULATED"],
    }
    candidate = {1: [uuid(70)], 2: [procedure], 3: [uuid(40)], 4: [uuid(33)], 5: [selection]}
    validation = {
        1: [uuid(70)],
        2: [procedure],
        3: [message(target)],
        4: [uuid(32)],
        5: [uuid(33)],
        6: [selection],
        7: [2],
        9: [now],
    }
    activation = {
        1: [uuid(70)],
        2: [procedure],
        3: [uuid(71)],
        4: [uuid(72)],
        5: [scope],
        6: [artifact(8)],
    }
    procedure_read = {
        1: [uuid(70)],
        2: [procedure],
        3: [4],
        4: [uuid(71)],
        5: [uuid(73)],
        7: [scope],
        8: [1],
    }
    applicable_query = {
        1: [uuid(41)],
        2: [b"\x55" * 32],
        3: [uuid(70)],
        4: [artifact(6)],
        5: [artifact(8)],
        6: [now],
    }
    applicable = {1: [b"\x22" * 32], 2: [message(procedure_read)], 4: [1], 5: [now]}
    for name, tag, body in (
        ("procedure_candidate", 6, candidate),
        ("procedure_validation", 7, validation),
        ("procedure_activation", 8, activation),
        ("procedure_read", 9, procedure_read),
        ("applicability_query", 10, applicable_query),
        ("applicability_read", 11, applicable),
    ):
        add(name, tag, body)
        add(name + "_missing_identity", tag, body | {1: []}, "invalid_argument")
    for name, tag, body, change in (
        ("candidate_wrong_hash_profile", 6, candidate, {2: [artifact(9)]}),
        ("candidate_missing_evidence", 6, candidate, {5: []}),
        ("validation_source_mismatch", 7, validation, {2: [artifact(9, "different", 2)]}),
        ("validation_missing_independent_observation", 7, validation, {6: []}),
        ("validation_self_claimed_effect", 7, validation, {7: [99]}),
        ("validation_physical_target", 7, validation, {3: [message(target | {9: ["PHYSICAL"]})]}),
        ("validation_unpinned_scene", 7, validation, {3: [message(target | {5: []})]}),
        ("activation_missing_approval", 8, activation, {4: []}),
        ("activation_missing_validation", 8, activation, {3: []}),
        ("procedure_self_activated", 9, procedure_read, {4: []}),
        ("procedure_active_without_activation", 9, procedure_read, {5: []}),
        ("procedure_invalidated_without_receipt", 9, procedure_read, {3: [6]}),
        ("applicability_no_candidates", 10, applicable_query, {3: []}),
        ("applicability_no_robot", 10, applicable_query, {4: []}),
        (
            "applicability_index_contains_mutation_digest",
            11,
            applicable,
            {2: [message(procedure_read | {9: [b"\x44" * 32]})]},
        ),
        (
            "applicability_use_unvalidated",
            11,
            applicable,
            {2: [message(procedure_read | {3: [1], 4: [], 5: []})]},
        ),
        ("applicability_use_with_unmet", 11, applicable, {3: [message({1: [18], 2: [10]})]}),
    ):
        add(name, tag, body | change, "invalid_argument")
    add("procedure_invalidated", 9, procedure_read | {3: [6], 6: [uuid(74)]})
    add(
        "applicability_inspect_stale",
        11,
        applicable | {2: [], 3: [message({1: [18], 2: [10]})], 4: [2]},
    )
    start = {
        1: [1],
        2: [uuid(32)],
        4: ["fixture-execution-key"],
        5: [uuid(30)],
        6: [uuid(31)],
        7: [message(target)],
        8: [message({1: ["object_id"], 2: [message({1: [uuid(43)]})]})],
        9: [now],
    }
    start_digest = hashlib.sha256(
        b"ENGRAM\0HOMEWALK_SIMULATOR_COMMAND\0V1\0" + message(start)
    ).digest()
    add("sim_start_or_get", 12, start | {3: [start_digest]})
    get = {1: [2], 2: [uuid(32)], 3: [start_digest], 4: ["fixture-execution-key"]}
    add("sim_get", 12, get)
    add("sim_cancel", 12, get | {1: [3], 10: [uuid(90)]})
    add("sim_get_observations", 12, get | {1: [4], 11: [3]})
    for name, fields in (
        ("sim_get_cannot_start", get | {7: [message(target)]}),
        ("sim_cancel_requires_id", get | {1: [3]}),
        ("sim_get_no_cursor", get | {11: [3]}),
        ("sim_unknown_operation", get | {1: [99]}),
        ("sim_empty_key", get | {4: []}),
        ("sim_invalid_execution_id", get | {2: [b"x"]}),
    ):
        add(name, 12, fields, "invalid_argument")

    def add_start(name, fields, error="invalid_argument"):
        digest = hashlib.sha256(
            b"ENGRAM\0HOMEWALK_SIMULATOR_COMMAND\0V1\0" + message(fields)
        ).digest()
        add(name, 12, fields | {3: [digest]}, error)

    add_start("sim_no_target", start | {7: []})
    add_start("sim_no_decision", start | {6: []})
    add_start("sim_no_deadline", start | {9: []})
    add_start("sim_unpinned_runtime", start | {7: [message(target | {6: []})]})
    add_start(
        "sim_caller_endpoint", start | {7: [message(target | {10: ["http://untrusted.invalid"]})]}
    )
    add_start(
        "sim_json_parameter_escape",
        start | {8: [message({1: ["object_id"], 2: [message({9: [b""]})]})]},
    )
    add_start("sim_unknown_scalar_parameter", start | {8: [message({1: ["object_id"], 2: [b""]})]})
    add_start(
        "sim_actuator_text_parameter",
        start | {8: [message({1: ["object_id"], 2: [message({2: ["run code"]})]})]},
    )
    add("sim_changed_command_hash", 12, start | {3: [b"\x00" * 32]}, "digest_conflict")
    sim_receipt = {
        1: [uuid(32)],
        2: [start_digest],
        3: [4],
        4: [2],
        5: [2],
        6: [selection],
        7: [1],
        9: [uuid(33)],
        10: ["SIMULATED"],
        12: [1],
    }
    add("sim_terminal_receipt", 13, sim_receipt)
    add("sim_unknown_receipt", 13, sim_receipt | {4: [5], 5: [1], 6: [], 9: []})
    add(
        "sim_durable_acceptance_not_dispatch",
        13,
        sim_receipt | {3: [1], 4: [1], 5: [1], 6: [], 7: [], 9: []},
    )
    for name, change in (
        ("sim_success_without_observation", {6: []}),
        ("sim_success_without_outcome", {9: []}),
        ("sim_failed_without_outcome", {4: [3], 9: []}),
        ("sim_cancelled_without_outcome", {4: [4], 9: []}),
        ("sim_physical_receipt", {10: ["PHYSICAL"]}),
        ("sim_no_receipt_revision", {12: []}),
        ("sim_terminal_started", {4: [1]}),
        ("sim_running_with_canonical_outcome", {3: [3], 4: [1]}),
        ("sim_accepted_with_achieved_effect", {3: [1], 4: [1], 9: []}),
    ):
        add(name, 13, sim_receipt | change, "invalid_argument")
    world_candidate = {
        1: ["hw:candidate:mug"],
        2: ["hw:object:mug"],
        3: ["normal_location"],
        4: ["hw:place:shelf"],
        6: [message({1: [earlier]})],
        7: [selection],
        10: [artifact(7)],
        12: [100],
    }
    batch = {
        1: ["hw:session:synthetic"],
        2: [b"\x11" * 32],
        3: [1],
        4: [message(world_candidate)],
        5: [artifact(k) for k in (1, 2, 3, 4, 14)],
        6: [b"\x22" * 32],
    }
    add("candidate_batch", 15, batch)
    add(
        "candidate_explicit_zero_uncertainty",
        15,
        batch | {4: [message(world_candidate | {12: [0]})]},
    )
    add("candidate_missing_provenance", 15, batch | {5: []}, "invalid_argument")
    add(
        "candidate_duplicate_id",
        15,
        batch | {4: [message(world_candidate)] * 2},
        "invalid_argument",
    )
    for count in (256, 257):
        add(
            f"candidate_count_{count}",
            15,
            batch
            | {
                4: [
                    message(world_candidate | {1: [f"candidate:{index:03}"]})
                    for index in range(count)
                ]
            },
            None if count == 256 else "invalid_argument",
        )
    for count in (32, 33):
        add_start(
            f"sim_parameter_count_{count}",
            start
            | {
                8: [
                    message({1: [f"parameter_{index:02}"], 2: [message({5: [1]})]})
                    for index in range(count)
                ]
            },
            None if count == 32 else "invalid_argument",
        )
    for name, change in (
        ("candidate_unknown_predicate", {3: ["grants_authority"]}),
        ("candidate_no_uncertainty", {12: []}),
        ("candidate_uncertainty_over_bound", {12: [1000001]}),
        ("candidate_wrong_scalar_arm", {4: [], 5: [message({5: [1]})]}),
        ("candidate_missing_source", {7: []}),
        ("candidate_missing_quality_profile", {10: []}),
        (
            "candidate_unbounded_traversable",
            {3: ["traversable"], 4: [], 5: [message({5: [1]})], 11: ["room-frame"]},
        ),
        ("candidate_spatial_missing_frame", {3: ["observed_at"]}),
    ):
        add(name, 15, batch | {4: [message(world_candidate | change)]}, "invalid_argument")
    replies = []

    def pair(name, request, response, error=None):
        wires = {case["name"]: case["wire_hex"] for case in cases}
        replies.append(
            {
                "name": name,
                "request_hex": wires[request],
                "reply_hex": wires[response],
                "scope_hex": scope.hex(),
                "error": error,
            }
        )

    pair("world_bound", "world_current", "world_read")
    for mode in (1, 2, 3):
        query_fields = (
            world if mode == 1 else world | {1: [message(query | {13: [1]})], 3: [mode], 5: [now]}
        )
        if mode == 3:
            query_fields |= {6: [earlier]}
        request_name = f"world_interval_mode_{mode}"
        add(request_name, 2, query_fields)
        digest = hashlib.sha256(
            b"ENGRAM\0HOMEWALK_OPERATION\0V1\0"
            + field(1, VERSION)
            + field(2, message(query_fields))
        ).digest()
        before = item | {5: [earlier], 2: [message(belief | {10: [earlier]})]}
        valid_read = read | {1: [digest], 5: [message(before)] if mode == 3 else []}
        add_read(request_name + "_reply", valid_read)
        pair(request_name + "_bound", request_name, request_name + "_reply")
        for invalid_name, validity in (
            ("future", message({1: [message({1: [101]})]})),
            ("end_exclusive", message({1: [earlier], 2: [now]})),
        ):
            for tag in (4, 5) if mode == 3 else (4,):
                altered = (before if tag == 5 else item) | {
                    2: [message(belief | {9: [validity], 10: [earlier]})]
                }
                name = f"{request_name}_{invalid_name}_{tag}"
                add_read(name, valid_read | {tag: [message(altered)]})
                pair(name, request_name, name, "invalid_argument")
    text_query = world | {1: [message(query | {8: [b"\x02"]})]}
    add("world_text_query", 2, text_query)
    text_query_wire = field(1, VERSION) + field(2, message(text_query))
    text_query_digest = hashlib.sha256(
        b"ENGRAM\0HOMEWALK_OPERATION\0V1\0" + text_query_wire
    ).digest()
    add_read("world_text_reply", read | {1: [text_query_digest], 8: [message(compilation)]})
    pair("world_text_compilation_bound", "world_text_query", "world_text_reply")
    add_read("world_text_missing_compilation", read | {1: [text_query_digest]})
    pair(
        "world_text_requires_compilation",
        "world_text_query",
        "world_text_missing_compilation",
        "invalid_argument",
    )
    pair("world_no_unrequested_format", "world_current", "world_compiled_text", "invalid_argument")
    pair("world_wrong_request_digest", "world_historical", "world_read", "digest_conflict")
    add_read("world_reply_extra_before", read | {5: [message(item)]})
    pair(
        "world_current_rejects_before",
        "world_current",
        "world_reply_extra_before",
        "invalid_argument",
    )
    different_key = message(
        {1: [uuid(99)], 2: ["normal_location"], 3: [scope], 4: ["NORMAL_LOCATION_V1"]}
    )
    add_read("world_reply_wrong_key", read | {4: [message({1: [different_key]})]})
    pair("world_exact_requested_keys", "world_current", "world_reply_wrong_key", "invalid_argument")
    pair("episode_bound", "episode_query", "episode_read")
    add("episode_different_id", 5, episode | {1: [uuid(99)]})
    pair("episode_wrong_id", "episode_query", "episode_different_id", "invalid_argument")
    pair("episode_wrong_family", "episode_query", "procedure_read", "invalid_argument")
    candidate_digest = hashlib.sha256(
        b"ENGRAM\0HOMEWALK_OPERATION\0V1\0" + field(1, VERSION) + field(6, message(candidate))
    ).digest()
    add("procedure_candidate_reply", 9, procedure_read | {9: [candidate_digest]})
    pair("procedure_bound", "procedure_candidate", "procedure_candidate_reply")
    pair(
        "procedure_missing_request_digest",
        "procedure_candidate",
        "procedure_read",
        "digest_conflict",
    )
    add(
        "procedure_different_source",
        9,
        procedure_read | {2: [artifact(9, "another-source", 2)], 9: [candidate_digest]},
    )
    pair(
        "procedure_exact_source",
        "procedure_candidate",
        "procedure_different_source",
        "invalid_argument",
    )
    for name, tag, original, changes in (
        ("validation", 7, validation, {4: [uuid(99)]}),
        ("activation", 8, activation, {4: [uuid(99)]}),
        ("candidate", 6, candidate, {3: [uuid(99)]}),
    ):
        digest = hashlib.sha256(
            b"ENGRAM\0HOMEWALK_OPERATION\0V1\0" + field(1, VERSION) + field(tag, message(original))
        ).digest()
        add(f"procedure_{name}_bound_reply", 9, procedure_read | {9: [digest]})
        pair(
            f"procedure_{name}_exact_request", f"procedure_{name}", f"procedure_{name}_bound_reply"
        )
        add(f"procedure_{name}_changed_request", tag, original | changes)
        pair(
            f"procedure_{name}_different_request",
            f"procedure_{name}_changed_request",
            f"procedure_{name}_bound_reply",
            "digest_conflict",
        )
    applicability_wire = field(1, VERSION) + field(10, message(applicable_query))
    applicability_digest = hashlib.sha256(
        b"ENGRAM\0HOMEWALK_OPERATION\0V1\0" + applicability_wire
    ).digest()
    add(
        "applicability_bound_reply",
        11,
        applicable | {1: [applicability_digest], 5: [message({1: [101]})]},
    )
    pair("applicability_bound", "applicability_query", "applicability_bound_reply")
    add("applicability_expired_reply", 11, applicable | {1: [applicability_digest]})
    pair(
        "applicability_expired",
        "applicability_query",
        "applicability_expired_reply",
        "invalid_argument",
    )
    pair("sim_start_bound", "sim_start_or_get", "sim_terminal_receipt")
    pair("sim_get_bound", "sim_get", "sim_terminal_receipt")
    pair("sim_missing_cancel_receipt", "sim_cancel", "sim_terminal_receipt", "invalid_argument")
    add("sim_cancel_reply", 13, sim_receipt | {8: [uuid(91)]})
    pair("sim_cancel_bound", "sim_cancel", "sim_cancel_reply")
    pair(
        "sim_cursor_regression", "sim_get_observations", "sim_terminal_receipt", "invalid_argument"
    )
    add("sim_observations_reply", 13, sim_receipt | {7: [4]})
    pair("sim_cursor_bound", "sim_get_observations", "sim_observations_reply")
    add("sim_other_execution_reply", 13, sim_receipt | {1: [uuid(99)]})
    pair("sim_execution_bound", "sim_get", "sim_other_execution_reply", "invalid_argument")
    add("sim_other_command_reply", 13, sim_receipt | {2: [b"\x99" * 32]})
    pair("sim_command_bound", "sim_get", "sim_other_command_reply", "digest_conflict")
    for case in list(cases):
        if case["error"] is None:
            cases.append(
                {
                    "name": case["name"] + "_unknown_critical",
                    "wire_hex": case["wire_hex"] + field(100, 1).hex(),
                    "error": "invalid_argument",
                }
            )
    return {
        "format": "engram.homewalk-operation-fixtures/v1",
        "provenance": "SYNTHETIC independent minimal wire writer; not executed or cross-repository acceptance",
        "cases": cases,
        "replies": replies,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    document = operations()
    if args.write:
        OUTPUT.write_text(json.dumps(document, indent=2) + "\n")
    elif json.loads(OUTPUT.read_text()) != document:
        raise SystemExit("C-02 operation fixture content drift")
    print(f"C-02 operation fixture check passed: {len(document['cases'])} cases")
