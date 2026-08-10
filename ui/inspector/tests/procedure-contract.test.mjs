import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import {
  INCOMPATIBLE_ROBOT_EXAMPLE,
  renderProcedureReceipt,
} from "../app/procedures/app.js";

const receipt = JSON.parse(
  await readFile(
    new URL("../app/procedures/demo-receipt.json", import.meta.url),
    "utf8",
  ),
);

const SOURCE_HASH =
  "e1fb4a1f0465ffdab1fd213b6fb92fe0be70a1f3d467d3d7c7a514165c3bf832";
const ROBOT_A_BINDING_HASH =
  "144e73bd0e60f06492a2110c6d389e91b15764a7c97d7411ad0eb4483d7f17cb";
const ROBOT_B_BINDING_HASH =
  "2f48abd65d0e2c5dcfa1327b31504b60f831ea9ffa840c68f2a39db09edb0140";

test("one semantic procedure explains two robot-local bindings without payload transfer", () => {
  const html = renderProcedureReceipt(receipt, INCOMPATIBLE_ROBOT_EXAMPLE);

  for (const value of [
    "SKILL IR TWO ROBOT REUSE",
    "put_away_personal_item",
    "Procedure version 7",
    SOURCE_HASH,
    ROBOT_A_BINDING_HASH,
    ROBOT_B_BINDING_HASH,
    "robot_a",
    "manifest-a3",
    "robot_b",
    "manifest-b9",
    "rgb_inspect",
    "parallel_jaw_grasp",
    "differential_drive_nav",
    "parallel_jaw_place",
    "depth_inspect",
    "vacuum_pick",
    "omni_nav",
    "vacuum_release",
    "MemorySnapshotCurrent",
    "AuthorizationCurrent",
    "held($item)",
    "located_in($item,$destination)",
    "ask_authorized_person",
    "alternative_grasp",
    "object_class != hazardous",
    "None omitted",
    "[]",
    "ROBOT-LOCAL PAYLOAD TRANSFERRED? NO",
    "Controller gains",
    "Joint trajectories",
    "Actuator commands",
    "demonstration_refs is not serialized in BoundProcedure",
    "Current Robot B is compatible",
    "REDUCED MANIFEST TEST CASE",
    "manipulation capability required",
    "minimum payload 1000g exceeds robot payload 500g",
    "required sensor missing: rgb",
    "required slot has no compatible skill: grasp -&gt; held($item)",
  ]) {
    assert.ok(html.includes(value), `missing exact procedure field: ${value}`);
  }

  assert.match(
    html,
    /robot_a[\s\S]*rgb_inspect[\s\S]*parallel_jaw_grasp[\s\S]*differential_drive_nav[\s\S]*parallel_jaw_place/,
  );
  assert.match(
    html,
    /robot_b[\s\S]*depth_inspect[\s\S]*vacuum_pick[\s\S]*omni_nav[\s\S]*vacuum_release/,
  );
  assert.doesNotMatch(
    html,
    /controller_gain|joint_trajectory|actuator_command/,
  );
});

test("mismatched source semantics fail closed instead of implying portability", () => {
  const mismatched = structuredClone(receipt);
  mismatched.robot_b.source_procedure_hash = "0".repeat(64);

  assert.throws(
    () => renderProcedureReceipt(mismatched, INCOMPATIBLE_ROBOT_EXAMPLE),
    /same source procedure hash/,
  );
});
