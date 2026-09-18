import { readFile, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { resolve } from "node:path";
import {
  SharedMap,
  createFeedback,
} from "../../../ui/swarm/src/factory/sensing.ts";
const folder = resolve(process.argv[2]);
const worldBytes = await readFile(resolve(folder, "source-world.json"));
const world = JSON.parse(worldBytes),
  observation = JSON.parse(
    await readFile(resolve(folder, "observation.json"), "utf8"),
  );
const map = new SharedMap(0.4);
map.integrate(observation);
const feedback = await createFeedback(observation, map, {
  objectId: world.footing.id,
  sourceWorldSha256: createHash("sha256").update(worldBytes).digest("hex"),
  corridorRevisionId: world.revision_id,
});
await writeFile(
  resolve(folder, "feedback.json"),
  JSON.stringify(feedback, null, 2) + "\n",
);
console.log(
  JSON.stringify({
    event: feedback.event_id,
    observationSha256: feedback.observationSha256,
    corridorRevisionId: feedback.corridorRevisionId,
  }),
);
