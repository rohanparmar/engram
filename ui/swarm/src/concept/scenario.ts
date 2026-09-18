/** Authored presentation choreography. Never a mission, physics, or model result. */
export type WorkerId = "C1" | "C2" | "A1" | "L1" | "I1" | "S1";
export type Job = {
  part: string;
  start: number;
  end: number;
  worker: WorkerId;
  courier: "C1" | "C2";
  joint: boolean;
};
export type SceneStatus = {
  phaseIndex: number;
  phaseLabel: string;
  title: string;
  description: string;
  progress: number;
  partsPlaced: number;
  handoffs: number;
  workers: Array<{
    id: string;
    role: string;
    status: string;
    battery: number;
    task: string;
  }>;
  messages: Array<{ kind: string; text: string }>;
};

export const DURATION = 165;
export const jobs: Job[] = [];
for (let side = 0; side < 2; side++) {
  for (let local = 0; local < 2; local++) {
    for (const [step, part] of ["base", "mast", "rail"].entries()) {
      const start = 25 + (local * 3 + step) * 8;
      jobs.push({
        part: `solar-0${side * 2 + local + 1}.${part}`,
        start,
        end: start + 8,
        worker: side ? "L1" : "A1",
        courier: side ? "C2" : "C1",
        joint: false,
      });
    }
  }
}
for (let i = 0; i < 4; i++) {
  jobs.push({
    part: `solar-0${i + 1}.panel`,
    start: 75 + i * 7.5,
    end: 82.5 + i * 7.5,
    worker: "A1",
    courier: i % 2 ? "C2" : "C1",
    joint: true,
  });
}
for (let rack = 0; rack < 2; rack++) {
  for (const [step, part] of [
    "base",
    "side-left",
    "side-right",
    "top-rail",
    "tray-lower",
    "tray-upper",
  ].entries()) {
    const start = 112 + step * 7;
    jobs.push({
      part: `rack-0${rack + 1}.${part}`,
      start,
      end: start + 7,
      worker: rack ? "L1" : "A1",
      courier: rack ? "C2" : "C1",
      joint: false,
    });
  }
}
jobs.sort((a, b) => a.start - b.start || a.part.localeCompare(b.part));

const chapters = [
  [
    0,
    "01 / DESIGN",
    "A brief becomes a buildable plan.",
    "Codex works through CAD tools to lay out four solar arrays, two racks, and the lanes connecting them.",
  ],
  [
    25,
    "02 / DISPATCH",
    "One plan. Six specialists.",
    "Transporters supply the work fronts while assembly and lifting robots build in parallel.",
  ],
  [
    75,
    "03 / HANDOFF",
    "The right robot, at the right moment.",
    "Material custody moves from courier to assembler. Two manipulators coordinate each panel placement.",
  ],
  [
    105,
    "04 / ADAPT",
    "The plan changes. The goal stays.",
    "An obstruction pauses the west delivery lane. Codex assigns a detour and releases the next work window.",
  ],
  [
    130,
    "05 / COMPLETE",
    "Finish, inspect, and hand over.",
    "Rack assembly continues while the inspection robot traces the completed structures against the CAD plan.",
  ],
  [
    155,
    "06 / REVIEW",
    "From intent to a finished workcell.",
    "The concept sequence is complete. Compare the original CAD target with the assembled layout, or replay any chapter.",
  ],
] as const;

const roles: Record<WorkerId, string> = {
  C1: "Transport",
  C2: "Transport",
  A1: "Assembly",
  L1: "Cooperative lift",
  I1: "Inspection",
  S1: "Service",
};
const notes = [
  [
    {
      kind: "Brief",
      text: "Design a solar workcell: four arrays, two equipment racks, and accessible service lanes.",
    },
    {
      kind: "CAD tool",
      text: "Create parametric components → arrange assemblies → reserve transport corridors.",
    },
    {
      kind: "Plan",
      text: "28 parts • 6 assemblies. Split the work into transport, placement, joint lift, and inspection.",
    },
    {
      kind: "Dispatch",
      text: "Allocate work by robot capability and dependency order.",
    },
  ],
  [
    {
      kind: "Assign",
      text: "C1 + A1 → west work front. C2 + L1 → east work front.",
    },
    {
      kind: "Handoff",
      text: "Courier arrives with a part. Assembler takes custody before the courier returns.",
    },
    {
      kind: "Parallel",
      text: "I1 inspects completed work. S1 maintains service readiness.",
    },
  ],
  [
    {
      kind: "Coordinate",
      text: "A1 + L1: reserve a shared panel-lift window.",
    },
    {
      kind: "Handoff",
      text: "C1 / C2 → A1 + L1. Lift together, carry together, place together.",
    },
    {
      kind: "Continue",
      text: "Release the courier after the receiving team takes the load.",
    },
  ],
  [
    {
      kind: "Incident",
      text: "West delivery corridor obstructed. C1 holds position.",
    },
    {
      kind: "Replan",
      text: "Use the outer lane. Preserve the unfinished rack task and its current owner.",
    },
    {
      kind: "Handoff",
      text: "Resume delivery at the new rendezvous; the east work front keeps moving.",
    },
  ],
  [
    {
      kind: "Assign",
      text: "A1 + L1 finish both equipment racks. I1 compares the shown assembly with the CAD target.",
    },
    {
      kind: "Inspect",
      text: "Walk the completed workcell, then return the fleet to staging.",
    },
  ],
  [
    {
      kind: "Concept result",
      text: "Four solar arrays and two racks shown assembled from the original 28-part design.",
    },
    {
      kind: "Boundary",
      text: "This is a scripted product preview. Robot behavior and coordination messages are illustrative.",
    },
  ],
];

export function sample(seconds: number): SceneStatus {
  const t = Math.max(
    0,
    Math.min(DURATION, Number.isFinite(seconds) ? seconds : 0),
  );
  let phaseIndex = 0;
  for (let i = 1; i < chapters.length; i++)
    if (t >= chapters[i][0]) phaseIndex = i;
  const chapter = chapters[phaseIndex];
  const partsPlaced = jobs.filter((j) => t >= j.end).length;
  return {
    phaseIndex,
    phaseLabel: chapter[1],
    title: chapter[2],
    description: chapter[3],
    progress: partsPlaced / 28,
    partsPlaced,
    handoffs: jobs.filter((j) => t >= j.start + (j.end - j.start) * 0.48)
      .length,
    workers: (Object.keys(roles) as WorkerId[]).map((id) => {
      const active = jobs.find(
        (j) =>
          t >= j.start &&
          t < j.end &&
          (j.worker === id || j.courier === id || (j.joint && id === "L1")),
      );
      const blocked = id === "C1" && t >= 105 && t < 112;
      return {
        id,
        role: roles[id],
        battery: Math.max(38, 94 - t * (id === "S1" ? 0.1 : 0.22)),
        status: blocked
          ? "Holding"
          : t < 25
            ? "Ready"
            : t >= 155
              ? "Parked"
              : active
                ? "Working"
                : id === "I1"
                  ? "Scanning"
                  : id === "S1"
                    ? "Service ready"
                    : "Rendezvous",
        task: blocked
          ? "Await alternate route"
          : active
            ? `${active.courier === id ? "Deliver" : active.joint ? "Joint placement" : "Place"} ${active.part}`
            : t < 25
              ? "Await CAD plan"
              : t >= 155
                ? "Sequence complete"
                : id === "I1"
                  ? "Compare assembly with CAD"
                  : id === "S1"
                    ? "Support fleet operations"
                    : "Next task handoff",
      };
    }),
    messages: notes[phaseIndex].slice(
      0,
      phaseIndex === 0 ? Math.min(4, 1 + Math.floor(t / 6)) : undefined,
    ),
  };
}

export const clamp = (x: number) => Math.max(0, Math.min(1, x));
export const smooth = (x: number) => {
  const v = clamp(x);
  return v * v * (3 - 2 * v);
};
