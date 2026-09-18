import "./style.css";
import { fromJson } from "@bufbuild/protobuf";
import { PresentationSnapshotSchema } from "../../../gen/typescript/engram/demo/v1/swarm_pb.ts";
import { bytesHex, SnapshotStream } from "./presentation.ts";
import type { Snapshot } from "./presentation.ts";
import { SwarmViewer } from "./viewer.ts";
import { renderWorkers } from "./hud/workers.ts";

const element = (id: string) => document.getElementById(id)!;
const write = (id: string, value: string) => {
  element(id).textContent = value;
};
const mission = new URL(location.href).searchParams.get("mission") ?? "";
const stream = new SnapshotStream(mission);
const opened = performance.now();
let received = 0;
let connected = false;
let stopped = false;
let renderer: SwarmViewer | undefined;
let loading: Promise<void> | undefined;
let source: EventSource | undefined;
let priorFrames = 0;

function state(frame: Snapshot): void {
  write("mode", frame.mode.replace("RUN_MODE_", ""));
  write(
    "phase",
    frame.missionPhase.replace("MISSION_PHASE_", "").toLowerCase(),
  );
  write("cursor", frame.cursor);
  const millis =
    (BigInt(frame.time.tick) * BigInt(frame.time.dtNumerator) * 1000n) /
    BigInt(frame.time.dtDenominator);
  write(
    "sim-time",
    `${millis / 1000n}.${String(millis % 1000n).padStart(3, "0")} s`,
  );
  write("epoch-tick", `${frame.time.epoch} / ${frame.time.tick}`);
  for (const [id, value] of [
    ["bodies", frame.simulatedBodyCount],
    ["robots", frame.activeRobotCount],
    ["parked", frame.parkedRobotCount],
    ["agents", frame.logicalAgentCount],
    ["calls", frame.activeModelCalls],
  ] as const)
    write(id, String(value));
  write("multipliers", `${frame.energyMultiplier}× / ${frame.wearMultiplier}×`);
  write(
    "provenance",
    `${frame.sourceKind.replace("SOURCE_KIND_", "")} · prepared simulation asset`,
  );
  write("scene-hash", bytesHex(frame.sceneSha256, 32));
  renderWorkers(element("worker-list"), frame.workers);
  element("pose-list").replaceChildren(
    ...frame.bodies.map(({ bodyName, pose }) => {
      const item = document.createElement("li");
      const name = document.createElement("span");
      const dot = document.createElement("span");
      dot.className = "body-dot";
      name.append(dot, bodyName);
      const position = document.createElement("code");
      position.textContent = `${pose.xM.toFixed(2)}, ${pose.yM.toFixed(2)}, ${pose.zM.toFixed(2)} m`;
      item.append(name, position);
      return item;
    }),
  );
  element("events").replaceChildren(
    ...frame.events
      .slice(-8)
      .reverse()
      .map((event) => {
        const item = document.createElement("li");
        const summary = document.createElement("span");
        summary.textContent = event.summary;
        const meta = document.createElement("small");
        meta.textContent = `${event.kind} · #${event.cursor}${event.subjectName ? ` · ${event.subjectName}` : ""}`;
        item.append(summary, meta);
        return item;
      }),
  );
  if (!frame.events.length) {
    const item = document.createElement("li");
    item.className = "muted";
    item.textContent = "No journal events in this snapshot.";
    element("events").append(item);
  }
}
function failed(reason: string): void {
  source?.close();
  stopped = true;
  connected = false;
  write("connection", "Presentation blocked");
  element("stale").hidden = false;
  write("stale", `${reason}. Last accepted snapshot remains frozen.`);
  element("loading").hidden = true;
}
async function snapshot(event: MessageEvent<string>): Promise<void> {
  try {
    if (event.data.length > 1048576)
      throw new Error("oversized presentation frame");
    // Generated canonical decoder precedes the bounded display projection. It
    // supplies wire/schema checks; the projection adds run/order/pose policy.
    fromJson(PresentationSnapshotSchema, JSON.parse(event.data));
    const result = stream.accept(event.data);
    if (result.status === "discarded") return;
    received = performance.now();
    connected = true;
    if (!renderer) {
      renderer = new SwarmViewer(element("world"));
      loading = renderer.load(result.snapshot);
    }
    await loading;
    if (stopped) return;
    renderer.applySnapshot(stream.current!);
    state(stream.current!);
    element("loading").hidden = true;
    write(
      "scene-caption",
      `${element("world").dataset.sceneId} · ${element("world").dataset.gaussians} Gaussian primitives`,
    );
    write(
      "pose-kind",
      renderer.bodyVisuals ? "Exact model geometry" : "Pose markers only",
    );
    write("connection", "Stream connected");
    element("stale").hidden = true;
  } catch (error) {
    failed(error instanceof Error ? error.message : "Invalid presentation");
  }
}

write(
  "mission-id",
  mission || "Supply ?mission=<UUIDv7> in the presentation URL",
);
if (
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(
    mission,
  )
) {
  source = new EventSource(`/v0/swarm/missions/${mission}/stream`);
  source.addEventListener("snapshot", (event) => {
    void snapshot(event as MessageEvent<string>);
  });
  source.onerror = () => {
    connected = false;
    write("connection", "Reconnecting");
    element("stale").hidden = false;
  };
} else failed("A valid mission presentation URL is required");

element("overview").onclick = () => {
  if (renderer) {
    renderer.camera.position.set(23, 24, 28);
    renderer.controls.target.set(0, 0, 0);
  }
};
element("top").onclick = () => {
  if (renderer) {
    renderer.camera.position.set(0, 46, 0.01);
    renderer.controls.target.set(0, 0, 0);
  }
};
element("quality").onchange = (event) =>
  renderer?.quality((event.target as HTMLSelectElement).value);
element("shadows").onchange = (event) =>
  renderer?.shadows((event.target as HTMLInputElement).checked);
element("probes").onchange = (event) =>
  renderer?.probes((event.target as HTMLInputElement).checked);
element("colliders").onchange = (event) => {
  if (renderer)
    renderer.colliderDebug.visible = (event.target as HTMLInputElement).checked;
};
element("axes").onchange = (event) => {
  if (renderer)
    renderer.axes.visible = (event.target as HTMLInputElement).checked;
};
const timer = setInterval(() => {
  const elapsed = Math.floor((performance.now() - opened) / 1000);
  write(
    "wall-time",
    `${Math.floor(elapsed / 60)}:${String(elapsed % 60).padStart(2, "0")}`,
  );
  if (
    !stopped &&
    received &&
    (!connected || performance.now() - received > 5000)
  ) {
    write("connection", "Stale frame");
    element("stale").hidden = false;
  }
  if (renderer) {
    write(
      "render-info",
      `${renderer.frames - priorFrames} fps · ${element("world").dataset.gaussians ?? "…"} Gaussians`,
    );
    priorFrames = renderer.frames;
  }
}, 1000);
addEventListener(
  "pagehide",
  () => {
    source?.close();
    clearInterval(timer);
    renderer?.dispose();
  },
  { once: true },
);
