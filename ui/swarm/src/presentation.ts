// Bounded read-only projection of engram.demo.v1 PresentationSnapshot protobuf
// JSON. main.ts first decodes with its generated canonical schema. Never intents.
export type Pose = {
  xM: number;
  yM: number;
  zM: number;
  qx: number;
  qy: number;
  qz: number;
  qw: number;
};
export type Worker = {
  telemetry: {
    robotId: string;
    robotName: string;
    role: string;
    parkedReplacement: boolean;
    energy?: {
      packName: string;
      socFraction: number;
      socErrorFraction: number;
      voltageV: number;
      voltageErrorV: number;
      currentA: number;
      currentErrorA: number;
    };
    custody?: { attachedPartName: string; supportedPartName: string };
    service?: { executionId: string; phase: string; reason: string };
  };
  workerActorId: string;
  taskName: string;
  taskStatus: string;
  taskOwnerRobotId: string;
  assignmentFence: string;
};
export type Snapshot = {
  schemaVersion: "engram.swarm-demo/presentation.v1";
  scope: {
    tenantId: string;
    siteId: string;
    missionId: string;
    runId: string;
    purpose: string;
  };
  time: {
    runId: string;
    epoch: string;
    tick: string;
    dtNumerator: number;
    dtDenominator: number;
  };
  mode: string;
  sceneSha256: string;
  configurationSha256: string;
  presentationSequence: string;
  cursor: string;
  bodies: { bodyName: string; pose: Pose }[];
  workers: Worker[];
  missionPhase: string;
  simulatedBodyCount: number;
  activeRobotCount: number;
  parkedRobotCount: number;
  logicalAgentCount: number;
  activeModelCalls: number;
  sourceKind: string;
  energyMultiplier: number;
  wearMultiplier: number;
  events: {
    cursor: string;
    kind: string;
    summary: string;
    subjectName: string;
  }[];
};

function object(value: unknown, keys: string[]): Record<string, unknown> {
  if (
    !value ||
    typeof value !== "object" ||
    Array.isArray(value) ||
    Object.keys(value).some((k) => !keys.includes(k))
  )
    throw new Error("invalid presentation object/field");
  return value as Record<string, unknown>;
}
function text(value: unknown, limit = 128): string {
  if (
    typeof value !== "string" ||
    !value.length ||
    value.length > limit ||
    /[\u0000-\u001f]/.test(value)
  )
    throw new Error("invalid presentation string");
  return value;
}
function enumName(value: unknown, names: string[]): string {
  if (typeof value !== "string" || !names.includes(value))
    throw new Error("invalid enum");
  return value;
}
function number(value: unknown, fallback = 0): number {
  if (value === undefined) return fallback;
  if (typeof value !== "number" || !Number.isFinite(value))
    throw new Error("non-finite number");
  return value;
}
function positive(value: unknown): number {
  const n = number(value);
  if (n <= 0) throw new Error("non-positive number");
  return n;
}
function uint32(value: unknown): number {
  const n = number(value);
  if (!Number.isInteger(n) || n < 0 || n > 4294967295)
    throw new Error("invalid uint32");
  return n;
}
function uint64(value: unknown): string {
  if (value === undefined) return "0";
  if (
    typeof value !== "string" ||
    !/^(0|[1-9][0-9]{0,19})$/.test(value) ||
    BigInt(value) > 18446744073709551615n
  )
    throw new Error("invalid uint64");
  return value;
}
export function bytesHex(value: unknown, length: number): string {
  if (typeof value !== "string" || !/^[A-Za-z0-9+/]+={0,2}$/.test(value))
    throw new Error("invalid base64");
  const binary = atob(value);
  if (binary.length !== length || btoa(binary) !== value)
    throw new Error("invalid bytes");
  return Array.from(binary, (c) =>
    c.charCodeAt(0).toString(16).padStart(2, "0"),
  ).join("");
}
function uuid(value: unknown): string {
  const hex = bytesHex(value, 16);
  if (hex[12] !== "7" || !/[89ab]/.test(hex[16]))
    throw new Error("invalid UUIDv7");
  return value as string;
}
function list(value: unknown, max: number): unknown[] {
  if (value === undefined) return [];
  if (!Array.isArray(value) || value.length > max)
    throw new Error("oversized list");
  return value;
}
const optionalText = (value: unknown) =>
  value === undefined || value === "" ? "" : text(value);
const optionalId = (value: unknown) =>
  value === undefined || value === "" ? "" : uuid(value);
function bounded(value: unknown, maximum = Infinity): number {
  const result = number(value);
  if (result < 0 || result > maximum)
    throw new Error("invalid worker measurement range");
  return result;
}
function workers(value: unknown): Worker[] {
  const result = list(value, 7).map((item): Worker => {
    const w = object(item, [
      "telemetry",
      "workerActorId",
      "taskName",
      "taskStatus",
      "taskOwnerRobotId",
      "assignmentFence",
    ]);
    const t = object(w.telemetry, [
      "robotId",
      "robotName",
      "role",
      "parkedReplacement",
      "energy",
      "custody",
      "service",
    ]);
    if (
      t.parkedReplacement !== undefined &&
      typeof t.parkedReplacement !== "boolean"
    )
      throw new Error("invalid parked worker state");
    let energy: Worker["telemetry"]["energy"];
    if (t.energy !== undefined) {
      const e = object(t.energy, [
        "packName",
        "socFraction",
        "socErrorFraction",
        "voltageV",
        "voltageErrorV",
        "currentA",
        "currentErrorA",
      ]);
      energy = {
        packName: text(e.packName),
        socFraction: bounded(e.socFraction, 1),
        socErrorFraction: bounded(e.socErrorFraction, 1),
        voltageV: bounded(e.voltageV),
        voltageErrorV: bounded(e.voltageErrorV),
        currentA: number(e.currentA),
        currentErrorA: bounded(e.currentErrorA),
      };
    }
    let custody: Worker["telemetry"]["custody"];
    if (t.custody !== undefined) {
      const c = object(t.custody, ["attachedPartName", "supportedPartName"]);
      custody = {
        attachedPartName: optionalText(c.attachedPartName),
        supportedPartName: optionalText(c.supportedPartName),
      };
    }
    let service: Worker["telemetry"]["service"];
    if (t.service !== undefined) {
      const s = object(t.service, ["executionId", "phase", "reason"]);
      service = {
        executionId: text(s.executionId),
        phase: text(s.phase),
        reason: optionalText(s.reason),
      };
    }
    const taskName = optionalText(w.taskName);
    const taskStatus = taskName
      ? enumName(w.taskStatus, [
          "READY",
          "RESERVED",
          "RUNNING",
          "OUTCOME_UNKNOWN",
          "VERIFIED",
        ])
      : optionalText(w.taskStatus);
    const taskOwnerRobotId = optionalId(w.taskOwnerRobotId);
    const assignmentFence = uint64(w.assignmentFence);
    if (
      taskName
        ? !taskOwnerRobotId || assignmentFence === "0"
        : taskStatus || taskOwnerRobotId || assignmentFence !== "0"
    )
      throw new Error("inconsistent worker task ownership");
    return {
      telemetry: {
        robotId: uuid(t.robotId),
        robotName: text(t.robotName),
        role: text(t.role),
        parkedReplacement: t.parkedReplacement === true,
        energy,
        custody,
        service,
      },
      workerActorId: optionalId(w.workerActorId),
      taskName,
      taskStatus,
      taskOwnerRobotId,
      assignmentFence,
    };
  });
  const ids = new Set(result.map((w) => w.telemetry.robotId));
  if (
    ids.size !== result.length ||
    new Set(result.map((w) => w.telemetry.robotName)).size !== result.length
  )
    throw new Error("duplicate worker identity");
  if (result.some((w) => w.taskOwnerRobotId && !ids.has(w.taskOwnerRobotId)))
    throw new Error("unknown worker task owner");
  return result.sort((a, b) =>
    a.telemetry.robotName.localeCompare(b.telemetry.robotName),
  );
}

function workerIdentities(value: Worker[]): string {
  return JSON.stringify(
    value.map(({ telemetry: t }) => [
      t.robotId,
      t.robotName,
      t.role,
      t.parkedReplacement,
    ]),
  );
}
function workerTasks(value: Worker[]): string {
  return JSON.stringify(value.map(({ telemetry: _, ...task }) => task));
}
function pose(value: unknown): Pose {
  const p = object(value, ["xM", "yM", "zM", "qx", "qy", "qz", "qw"]);
  const q = {
    xM: number(p.xM),
    yM: number(p.yM),
    zM: number(p.zM),
    qx: number(p.qx),
    qy: number(p.qy),
    qz: number(p.qz),
    qw: number(p.qw),
  };
  if (
    Math.max(Math.abs(q.xM), Math.abs(q.yM), Math.abs(q.zM)) > 100000 ||
    Math.abs(Math.hypot(q.qx, q.qy, q.qz, q.qw) - 1) > 1e-6
  )
    throw new Error("invalid pose");
  return q;
}

export function decodeSnapshot(raw: string, mission: string): Snapshot {
  if (raw.length > 1048576) throw new Error("oversized presentation frame");
  if (
    !/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(
      mission,
    )
  )
    throw new Error("invalid mission route");
  const v = object(JSON.parse(raw), [
    "schemaVersion",
    "scope",
    "time",
    "mode",
    "sceneSha256",
    "configurationSha256",
    "presentationSequence",
    "cursor",
    "bodies",
    "missionPhase",
    "simulatedBodyCount",
    "activeRobotCount",
    "parkedRobotCount",
    "logicalAgentCount",
    "activeModelCalls",
    "sourceKind",
    "energyMultiplier",
    "wearMultiplier",
    "events",
    "workers",
  ]);
  if (v.schemaVersion !== "engram.swarm-demo/presentation.v1")
    throw new Error("unsupported presentation version");
  const s = object(v.scope, [
    "tenantId",
    "siteId",
    "missionId",
    "runId",
    "purpose",
  ]);
  const scope = {
    tenantId: uuid(s.tenantId),
    siteId: uuid(s.siteId),
    missionId: uuid(s.missionId),
    runId: uuid(s.runId),
    purpose: text(s.purpose),
  };
  if (bytesHex(scope.missionId, 16) !== mission.replaceAll("-", ""))
    throw new Error("mission scope mismatch");
  const t = object(v.time, [
    "runId",
    "epoch",
    "tick",
    "dtNumerator",
    "dtDenominator",
  ]);
  const time = {
    runId: uuid(t.runId),
    epoch: uint64(t.epoch),
    tick: uint64(t.tick),
    dtNumerator: uint32(t.dtNumerator),
    dtDenominator: uint32(t.dtDenominator),
  };
  if (time.runId !== scope.runId || !time.dtNumerator || !time.dtDenominator)
    throw new Error("invalid simulation time scope/rate");
  bytesHex(v.sceneSha256, 32);
  bytesHex(v.configurationSha256, 32);
  const presentationSequence = uint64(v.presentationSequence);
  if (presentationSequence === "0")
    throw new Error("missing positive presentation sequence");
  const cursor = uint64(v.cursor);
  const bodies = list(v.bodies, 512).map((value) => {
    const body = object(value, ["bodyName", "pose"]);
    const bodyName = text(body.bodyName);
    return { bodyName, pose: pose(body.pose) };
  });
  if (new Set(bodies.map((b) => b.bodyName)).size !== bodies.length)
    throw new Error("duplicate body");
  bodies.sort((a, b) =>
    a.bodyName < b.bodyName ? -1 : a.bodyName > b.bodyName ? 1 : 0,
  );
  const events = list(v.events, 128).map((value) => {
    const e = object(value, ["cursor", "kind", "summary", "subjectName"]);
    const event = {
      cursor: uint64(e.cursor),
      kind: text(e.kind),
      summary: text(e.summary, 2048),
      subjectName:
        e.subjectName === undefined || e.subjectName === ""
          ? ""
          : text(e.subjectName),
    };
    if (BigInt(event.cursor) > BigInt(cursor))
      throw new Error("future event cursor");
    return event;
  });
  return {
    schemaVersion: "engram.swarm-demo/presentation.v1",
    scope,
    time,
    mode: enumName(v.mode, [
      "RUN_MODE_DETERMINISTIC",
      "RUN_MODE_LIVE",
      "RUN_MODE_REPLAY",
    ]),
    sceneSha256: v.sceneSha256 as string,
    configurationSha256: v.configurationSha256 as string,
    presentationSequence,
    cursor,
    bodies,
    workers: workers(v.workers),
    missionPhase: enumName(
      v.missionPhase,
      [
        "CREATED",
        "PLANNING",
        "READY",
        "RUNNING",
        "VERIFYING",
        "COMPLETE",
        "PAUSED",
        "RECOVERING",
        "BLOCKED",
        "FAILED",
      ].map((n) => `MISSION_PHASE_${n}`),
    ),
    simulatedBodyCount: uint32(v.simulatedBodyCount),
    activeRobotCount: uint32(v.activeRobotCount),
    parkedRobotCount: uint32(v.parkedRobotCount),
    logicalAgentCount: uint32(v.logicalAgentCount),
    activeModelCalls: uint32(v.activeModelCalls),
    sourceKind: enumName(v.sourceKind, [
      "SOURCE_KIND_AUTHORED",
      "SOURCE_KIND_GENERATED",
      "SOURCE_KIND_MIXED_DECLARED",
    ]),
    energyMultiplier: positive(v.energyMultiplier),
    wearMultiplier: positive(v.wearMultiplier),
    events,
  };
}

// Each event is a complete snapshot. There is no delta buffer, local simulation,
// extrapolation, or cursor synthesis. The last valid frame stays frozen offline.
export class SnapshotStream {
  readonly mission: string;
  current: Snapshot | undefined;
  constructor(mission: string) {
    this.mission = mission;
  }
  accept(raw: string): {
    status: "accepted" | "reset" | "discarded" | "heartbeat";
    snapshot: Snapshot;
  } {
    const next = decodeSnapshot(raw, this.mission);
    const prior = this.current;
    if (prior) {
      if (
        ["tenantId", "siteId", "runId", "purpose"].some(
          (k) =>
            next.scope[k as keyof Snapshot["scope"]] !==
            prior.scope[k as keyof Snapshot["scope"]],
        ) ||
        next.sceneSha256 !== prior.sceneSha256 ||
        next.configurationSha256 !== prior.configurationSha256 ||
        next.mode !== prior.mode ||
        next.sourceKind !== prior.sourceKind ||
        next.energyMultiplier !== prior.energyMultiplier ||
        next.wearMultiplier !== prior.wearMultiplier ||
        next.time.dtNumerator !== prior.time.dtNumerator ||
        next.time.dtDenominator !== prior.time.dtDenominator ||
        workerIdentities(next.workers) !== workerIdentities(prior.workers)
      )
        throw new Error(
          "immutable run identity changed; reopen presentation session",
        );
      const epoch = BigInt(next.time.epoch) - BigInt(prior.time.epoch);
      const tick = BigInt(next.time.tick) - BigInt(prior.time.tick);
      const cursor = BigInt(next.cursor) - BigInt(prior.cursor);
      const sequence =
        BigInt(next.presentationSequence) - BigInt(prior.presentationSequence);
      if (
        sequence < 0n ||
        epoch < 0n ||
        cursor < 0n ||
        (epoch === 0n && tick < 0n)
      )
        return { status: "discarded", snapshot: prior };
      if (sequence === 0n) {
        if (JSON.stringify(next) !== JSON.stringify(prior))
          throw new Error(
            "conflicting frame at the same presentation sequence",
          );
        return { status: "heartbeat", snapshot: prior };
      }
      if (
        epoch === 0n &&
        tick === 0n &&
        JSON.stringify(next.bodies) !== JSON.stringify(prior.bodies)
      )
        throw new Error("body poses changed without advancing physics time");
      if (cursor === 0n && next.missionPhase !== prior.missionPhase)
        throw new Error(
          "mission phase changed without advancing durable cursor",
        );
      if (
        epoch === 0n &&
        tick === 0n &&
        JSON.stringify(next.workers.map((w) => w.telemetry)) !==
          JSON.stringify(prior.workers.map((w) => w.telemetry))
      )
        throw new Error(
          "worker readings changed without advancing physics time",
        );
      if (
        cursor === 0n &&
        workerTasks(next.workers) !== workerTasks(prior.workers)
      )
        throw new Error("worker task changed without advancing durable cursor");
      this.current = next;
      return { status: epoch > 0n ? "reset" : "accepted", snapshot: next };
    }
    this.current = next;
    return { status: "accepted", snapshot: next };
  }
}
