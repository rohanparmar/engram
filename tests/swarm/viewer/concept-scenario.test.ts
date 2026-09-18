import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { jobs, sample } from "../../../ui/swarm/src/concept/scenario.ts";

test("concept uses every existing CAD component exactly once", () => {
  const bom = JSON.parse(
    readFileSync(
      new URL(
        "../../../demo/swarm/cad/design-v1/export/bom.json",
        import.meta.url,
      ),
      "utf8",
    ),
  );
  assert.equal(jobs.length, 28);
  assert.deepEqual(
    jobs.map((j) => j.part).sort(),
    bom.parts.map((p: { part_name: string }) => p.part_name).sort(),
  );
  assert.equal(sample(0).partsPlaced, 0);
  assert.equal(sample(165).partsPlaced, 28);
  assert.equal(sample(165).progress, 1);
});

test("scrubbing backwards reconstructs the concept instead of retaining completed work", () => {
  const before = sample(42);
  sample(165);
  assert.deepEqual(sample(42), before);
  assert.equal(sample(-20).partsPlaced, 0);
  assert.equal(sample(Number.NaN).phaseIndex, 0);
  assert.equal(
    sample(108).workers.find((w) => w.id === "C1")?.status,
    "Holding",
  );
  assert.notEqual(
    sample(120).workers.find((w) => w.id === "C1")?.status,
    "Holding",
  );
});
