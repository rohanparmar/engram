import { bytesHex } from "../presentation.ts";
import type { Worker } from "../presentation.ts";

function actorLabel(value: string): string {
  if (!value) return "Unavailable";
  const id = bytesHex(value, 16);
  return `${id.slice(0, 8)}-${id.slice(8, 12)}-${id.slice(12, 16)}-${id.slice(16, 20)}-${id.slice(20)}`;
}

export function workerDetails(worker: Worker, roster: Worker[]) {
  const { telemetry: t } = worker;
  const owner = roster.find(
    (w) => w.telemetry.robotId === worker.taskOwnerRobotId,
  );
  return {
    name: t.robotName,
    role: t.role,
    parked: t.parkedReplacement,
    task: worker.taskName || "No current reservation",
    status: worker.taskStatus.replaceAll("_", " ").toLowerCase(),
    owner: owner
      ? `${owner.telemetry.robotName} · fence ${worker.assignmentFence}`
      : "Unassigned",
    actor: actorLabel(worker.workerActorId),
    energy: t.energy
      ? `${(t.energy.socFraction * 100).toFixed(1)}% ± ${(t.energy.socErrorFraction * 100).toFixed(1)} pp · estimate`
      : "Unavailable",
    electrical: t.energy
      ? `${t.energy.packName} · ${t.energy.voltageV.toFixed(1)} ± ${t.energy.voltageErrorV.toFixed(1)} V · ${t.energy.currentA.toFixed(2)} ± ${t.energy.currentErrorA.toFixed(2)} A`
      : "No public energy reading",
    custody: t.custody
      ? [
          t.custody.attachedPartName &&
            `Attached: ${t.custody.attachedPartName}`,
          t.custody.supportedPartName &&
            `Supported: ${t.custody.supportedPartName}`,
        ]
          .filter(Boolean)
          .join(" · ") || "No cargo observed"
      : "Unavailable",
    service: t.service
      ? `Native ${t.service.phase}${t.service.reason ? ` · ${t.service.reason}` : ""}`
      : "Unavailable",
    serviceExecution: t.service?.executionId ?? "Unavailable",
    health: "Unavailable — no public diagnostic",
  };
}

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  text = "",
  className = "",
) {
  const value = document.createElement(tag);
  value.textContent = text;
  value.className = className;
  return value;
}

export function renderWorkers(container: HTMLElement, workers: Worker[]): void {
  const expanded = new Set(
    Array.from(
      container.querySelectorAll<HTMLDetailsElement>("details[open]"),
      (e) => e.dataset.robotId,
    ),
  );
  if (!workers.length) {
    container.replaceChildren(
      element("li", "Worker telemetry unavailable in this snapshot.", "muted"),
    );
    return;
  }
  const ordered = [...workers].sort(
    (a, b) =>
      Number(a.telemetry.parkedReplacement) -
      Number(b.telemetry.parkedReplacement),
  );
  container.replaceChildren(
    ...ordered.map((worker) => {
      const display = workerDetails(worker, workers);
      const card = element(
        "li",
        "",
        `worker-card${display.parked ? " worker-parked" : ""}`,
      );
      card.dataset.robotName = display.name;
      const header = element("div", "", "worker-heading");
      header.append(
        element("strong", display.name),
        element(
          "span",
          display.parked
            ? `${display.role} · Parked replacement`
            : display.role,
          "worker-role",
        ),
      );
      const task = element("div", display.task, "worker-task");
      if (display.status)
        task.append(
          element(
            "span",
            display.status,
            worker.taskStatus === "OUTCOME_UNKNOWN"
              ? "worker-status worker-unknown"
              : "worker-status",
          ),
        );
      const energy = element("div", display.energy, "worker-energy");
      energy.title = display.electrical;
      if (worker.telemetry.energy) {
        const meter = element("meter");
        meter.min = 0;
        meter.max = 1;
        meter.value = worker.telemetry.energy.socFraction;
        meter.setAttribute(
          "aria-label",
          `${display.name} estimated state of charge`,
        );
        energy.prepend(meter);
      }
      const details = element("details", "", "worker-details");
      details.dataset.robotId = worker.telemetry.robotId;
      details.open = expanded.has(worker.telemetry.robotId);
      details.append(element("summary", "Custody, service and ownership"));
      const readings = element("dl");
      for (const [label, value] of [
        ["Custody · native", display.custody],
        ["Service · native", display.service],
        ["Health", display.health],
        ["Task owner", display.owner],
        ["Worker actor", display.actor],
        ["Electrical", display.electrical],
        ["Service execution", display.serviceExecution],
      ]) {
        const row = element("div");
        row.append(element("dt", label), element("dd", value));
        readings.append(row);
      }
      details.append(readings);
      card.append(
        header,
        task,
        energy,
        element(
          "div",
          `Service: ${display.service} · Health unavailable`,
          "worker-condition",
        ),
        details,
      );
      return card;
    }),
  );
}
