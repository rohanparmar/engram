import { jobs as choreography } from "./scenario.ts";
import type { Job, SceneStatus, WorkerId } from "./scenario.ts";

/** Local concept controls. These states never dispatch a robot or call a model. */
export type SandboxConfig = {
  scope: "full" | "solar" | "racks";
  swapCouriers: boolean;
};
export type RouteState = "direct" | "blocked" | "detour";
export type SandboxJob = Job & {
  state: "waiting" | "active" | "complete";
  progress: number;
  detourFrom?: number;
};
export type SandboxSnapshot = {
  elapsed: number;
  jobs: SandboxJob[];
  route: RouteState;
  unavailable: WorkerId[];
  supportTime: { I1: number; S1: number };
  status: SceneStatus;
  totalParts: number;
  complete: boolean;
};

const roles: Record<WorkerId, string> = {
  C1: "Transport",
  C2: "Transport",
  A1: "Assembly",
  L1: "Cooperative lift",
  I1: "Inspection",
  S1: "Service",
};
const stage = (job: Job) =>
  job.part.startsWith("rack") ? 2 : job.joint ? 1 : 0;
const actors = (job: Job): WorkerId[] =>
  job.joint ? [job.worker, job.courier, "L1"] : [job.worker, job.courier];
const assembly = (job: Job) => job.part.split(".")[0];
const west = (job: Job) => /^(solar-0[12]|rack-01)\./.test(job.part);

export class Sandbox {
  private config: SandboxConfig = { scope: "full", swapCouriers: false };
  private jobs: SandboxJob[] = [];
  private elapsed = 0;
  private route: RouteState = "direct";
  private unavailable = new Set<WorkerId>();
  private supportTime = { I1: 0, S1: 0 };

  constructor(config?: SandboxConfig) {
    this.reset(config);
  }

  reset(config: SandboxConfig = this.config): SandboxSnapshot {
    this.config = { ...config };
    this.jobs = choreography
      .filter(
        (job) =>
          config.scope === "full" ||
          (config.scope === "solar") === job.part.startsWith("solar"),
      )
      .map((job) => ({
        ...job,
        courier: config.swapCouriers
          ? job.courier === "C1"
            ? "C2"
            : "C1"
          : job.courier,
        state: "waiting",
        progress: 0,
      }));
    this.elapsed = 0;
    this.route = "direct";
    this.unavailable.clear();
    this.supportTime = { I1: 0, S1: 0 };
    return this.snapshot();
  }

  private get complete(): boolean {
    return this.jobs.every((job) => job.state === "complete");
  }

  private startReady(): void {
    const currentStage = Math.min(
      ...this.jobs.filter((job) => job.state !== "complete").map(stage),
    );
    const reserved = new Set<WorkerId>(this.unavailable);
    for (const job of this.jobs.filter((job) => job.state === "active"))
      for (const id of actors(job)) reserved.add(id);
    for (const [index, job] of this.jobs.entries()) {
      if (job.state !== "waiting" || stage(job) !== currentStage) continue;
      if (
        this.jobs
          .slice(0, index)
          .some(
            (prior) =>
              assembly(prior) === assembly(job) && prior.state !== "complete",
          )
      )
        continue;
      if (actors(job).some((id) => reserved.has(id))) continue;
      job.state = "active";
      if (this.route === "detour" && west(job)) job.detourFrom = 0.14;
      for (const id of actors(job)) reserved.add(id);
    }
  }

  private held(job: SandboxJob): boolean {
    return (
      actors(job).some((id) => this.unavailable.has(id)) ||
      (this.route === "blocked" &&
        west(job) &&
        job.progress >= 0.14 &&
        job.progress < 0.48)
    );
  }

  private boundary(job: SandboxJob): number {
    const target =
      this.route === "blocked" && west(job) && job.progress < 0.14 ? 0.14 : 1;
    return (target - job.progress) * (job.end - job.start);
  }

  advance(seconds: number): SandboxSnapshot {
    let remaining = Number.isFinite(seconds) ? Math.max(0, seconds) : 0;
    while (remaining > 0 && !this.complete) {
      this.startReady();
      const active = this.jobs.filter(
        (job) => job.state === "active" && !this.held(job),
      );
      const untilBoundary = Math.min(
        ...active.map((job) => this.boundary(job)),
      );
      const step = Math.min(remaining, untilBoundary);
      for (const job of active) {
        job.progress = Math.min(1, job.progress + step / (job.end - job.start));
        if (
          this.route === "blocked" &&
          west(job) &&
          Math.abs(job.progress - 0.14) < 1e-10
        )
          job.progress = 0.14;
        if (job.progress >= 1 - 1e-10) {
          job.progress = 1;
          job.state = "complete";
        }
      }
      this.elapsed += step;
      for (const id of ["I1", "S1"] as const)
        if (!this.unavailable.has(id)) this.supportTime[id] += step;
      remaining -= step;
    }
    return this.snapshot();
  }

  next(): SandboxSnapshot {
    if (this.complete) return this.snapshot();
    this.startReady();
    const step = Math.min(
      ...this.jobs
        .filter((job) => job.state === "active" && !this.held(job))
        .map((job) => this.boundary(job)),
    );
    return Number.isFinite(step) ? this.advance(step) : this.snapshot();
  }

  setRoute(route: RouteState): SandboxSnapshot {
    this.route = route;
    if (route === "detour") {
      for (const job of this.jobs) {
        if (
          job.state === "active" &&
          west(job) &&
          job.progress < 0.48 &&
          job.detourFrom === undefined
        )
          job.detourFrom = Math.max(0.14, job.progress);
      }
    }
    return this.snapshot();
  }
  setWorkerAvailable(id: WorkerId, available: boolean): SandboxSnapshot {
    if (available) this.unavailable.delete(id);
    else this.unavailable.add(id);
    return this.snapshot();
  }

  snapshot(): SandboxSnapshot {
    const placed = this.jobs.filter((job) => job.state === "complete").length;
    const active = this.jobs.filter((job) => job.state === "active");
    const phaseIndex = this.complete
      ? 5
      : this.elapsed === 0
        ? 0
        : active.some((job) => this.held(job))
          ? 3
          : active.some((job) => job.joint)
            ? 2
            : active.some((job) => stage(job) === 2)
              ? 4
              : 1;
    const status: SceneStatus = {
      phaseIndex,
      phaseLabel: [
        "01 / PLAN READY",
        "02 / DISPATCH",
        "03 / HANDOFF",
        "04 / HOLD",
        "05 / ASSEMBLE",
        "06 / COMPLETE",
      ][phaseIndex],
      title: this.complete
        ? "Selected work complete."
        : this.elapsed === 0
          ? "Choose a scenario and start."
          : phaseIndex === 3
            ? "A task is holding. Other work can continue."
            : "Work follows your scenario.",
      description:
        "Interactive concept simulation. Robot motion and coordination messages are illustrative.",
      progress: placed / this.jobs.length,
      partsPlaced: placed,
      handoffs: this.jobs.filter((job) => job.progress >= 0.48).length,
      workers: (Object.keys(roles) as WorkerId[]).map((id) => {
        const job = active.find((candidate) => actors(candidate).includes(id));
        return {
          id,
          role: roles[id],
          battery: Math.max(38, 94 - this.elapsed * (id === "S1" ? 0.1 : 0.22)),
          status: this.unavailable.has(id)
            ? "Unavailable"
            : this.complete
              ? "Complete"
              : job && this.held(job)
                ? "Holding"
                : job
                  ? "Working"
                  : this.elapsed === 0
                    ? "Ready"
                    : id === "I1"
                      ? "Scanning"
                      : id === "S1"
                        ? "Service ready"
                        : "Waiting",
          task: this.unavailable.has(id)
            ? "Paused by scenario control"
            : job
              ? `${job.courier === id ? "Deliver" : job.joint ? "Joint placement" : "Place"} ${job.part}`
              : this.complete
                ? "Scenario complete"
                : id === "I1"
                  ? "Inspect the workcell"
                  : id === "S1"
                    ? "Support the workcell"
                    : "Await next assignment",
        };
      }),
      messages: [
        {
          kind: "Plan",
          text: `${this.jobs.length} selected CAD parts. Couriers ${this.config.swapCouriers ? "swapped" : "in original roles"}.`,
        },
        ...active.map((job) => ({
          kind: this.held(job) ? "Hold" : "Assign",
          text: `${actors(job).join(" + ")} → ${job.part}${this.held(job) ? `: waiting for ${actors(job).some((id) => this.unavailable.has(id)) ? "assigned robot" : "west delivery lane"}` : ""}.`,
        })),
        ...(this.route !== "direct"
          ? [
              {
                kind: "Route",
                text:
                  this.route === "blocked"
                    ? "West deliveries hold before handoff. East work can continue."
                    : "West deliveries use the outer lane.",
              },
            ]
          : []),
        ...[...this.unavailable].map((id) => ({
          kind: "Scenario",
          text: `${id} unavailable until restored by the operator.`,
        })),
        {
          kind: this.complete ? "Concept result" : "Boundary",
          text: this.complete
            ? `${placed} selected parts shown assembled.`
            : "Local authored simulation; no robot dispatch or model call.",
        },
      ],
    };
    return structuredClone({
      elapsed: this.elapsed,
      jobs: this.jobs,
      route: this.route,
      unavailable: [...this.unavailable],
      supportTime: this.supportTime,
      status,
      totalParts: this.jobs.length,
      complete: this.complete,
    });
  }
}
