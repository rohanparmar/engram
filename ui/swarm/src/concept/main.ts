import "./style.css";
import { ConceptWorld } from "./world.ts";

import { DURATION } from "./scenario.ts";
import { Sandbox, type SandboxConfig } from "./sandbox.ts";
import { mountSandboxPanel } from "./sandbox-panel.ts";
import "./theme.css";
const chapters = [
  {
    time: 0,
    label: "Design",
    detail: "Site layout + CAD",
    owner: "Codex",
    camera: "cad",
  },
  {
    time: 25,
    label: "Prepare",
    detail: "Bases + masts",
    owner: "C1 · C2 · A1",
    camera: "overview",
  },
  {
    time: 75,
    label: "Assemble",
    detail: "Panel handoffs",
    owner: "A1 + L1",
    camera: "handoff",
  },
  {
    time: 105,
    label: "Adapt",
    detail: "Reroute delivery",
    owner: "Codex · C1",
    camera: "service",
  },
  {
    time: 130,
    label: "Inspect",
    detail: "Racks + final pass",
    owner: "A1 · I1",
    camera: "overview",
  },
  {
    time: 155,
    label: "Complete",
    detail: "Workcell assembled",
    owner: "All workers",
    camera: "overview",
  },
] as const;
const workerRoles = [
  ["C1", "Cargo", "#b95025"],
  ["C2", "Cargo", "#386674"],
  ["L1", "Lift", "#386674"],
  ["A1", "Assembly", "#b95025"],
  ["I1", "Inspection", "#526f55"],
  ["S1", "Service", "#586c70"],
] as const;
const icons = {
  play: '<svg viewBox="0 0 20 20" aria-hidden="true"><path fill="currentColor" d="m6 3 11 7-11 7z"/></svg>',
  pause:
    '<svg viewBox="0 0 20 20" aria-hidden="true"><path fill="currentColor" d="M5 3h4v14H5zm7 0h4v14h-4z"/></svg>',
  replay:
    '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M4 7a7 7 0 1 1-.5 5M4 2v5h5"/></svg>',
  upload:
    '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 13V3m-4 4 4-4 4 4M3 12v5h14v-5"/></svg>',
  cube: '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="m10 2 7 4v8l-7 4-7-4V6zm0 8 7-4M3 6l7 4v8"/></svg>',
  close:
    '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="m5 5 10 10M15 5 5 15"/></svg>',
};

function robotIcon(role: string): string {
  const shape =
    role === "Lift"
      ? '<path d="M24 30V9h5v21m0-10h9v4h-9M10 31h22v7H10z"/><path d="M36 24v7h-7"/>'
      : role === "Assembly"
        ? '<path d="M12 36h24v-5H12zm12-5-7-10 8-12 10 7-4 7m-6-14 4-4M31 23l5 3"/><circle cx="17" cy="21" r="3"/>'
        : role === "Inspection"
          ? '<path d="M12 29h24v9H12zm12 0V18m-7 0h14V9H17z"/><circle cx="24" cy="14" r="2"/><path d="m10 12-4-3m32 3 4-3"/>'
          : role === "Service"
            ? '<path d="M10 24h27v13H10zm5 0V14h10v10m5 0V9m-3 0h6m-14 19v5m-3-2.5h6"/>'
            : '<path d="M9 24h30v12H9zm5 0V13h20v11m-14-11v11m8-11v11"/>';
  return `<svg viewBox="0 0 48 48" aria-hidden="true">${shape}<circle cx="14" cy="39" r="3"/><circle cx="34" cy="39" r="3"/></svg>`;
}

document.querySelector<HTMLDivElement>("#app")!.innerHTML = `
  <header class="app-header">
    <a class="brand" href="./concept.html" aria-label="Engram concept home"><span class="brand-mark" aria-hidden="true"><i></i><i></i><i></i></span><span>engram<span class="brand-separator">/</span><span class="brand-subtitle">swarm studio</span></span></a>
    <div class="header-context"><span class="tiny-square"></span> A shared world. A coordinated workforce.</div>
    <span class="concept-badge"><span></span> SCRIPTED CONCEPT</span>
  </header>

  <main>
    <div class="mission-heading">
      <div><div class="eyebrow">CONSTRUCTION STUDY <span>001 / SOLAR</span></div><h1>From a plan to a place<span>.</span></h1></div>
      <div class="mission-brief"><strong>Solar workcell</strong><span>Four solar arrays. Two equipment racks.</span></div>
    </div>

    <div id="sandbox-panel"></div>
    <div class="workspace">
      <section class="stage-column" aria-label="Construction concept simulation">
        <div class="scene-shell">
          <div id="world" aria-label="Interactive 3D workcell; drag to orbit and scroll to zoom"></div>
          <div class="scene-topbar">
            <div class="scene-label"><span class="signal-dot"></span><strong>WORKCELL / 01</strong><span class="scene-label-divider"></span><span id="scene-mode">LAYOUT PREVIEW</span></div>
            <button id="open-environment" class="environment-button">${icons.upload}<span>Import world</span></button>
          </div>
          <div class="scene-tools" aria-label="Scene display controls">
            <button id="ghosts" class="scene-tool is-selected" aria-pressed="true" title="Toggle the CAD target overlay">${icons.cube}<span>CAD overlay</span><span class="toggle-indicator"></span></button>
            <span class="scene-tool-divider"></span>
            <button id="auto-camera" class="scene-tool is-selected" aria-pressed="true" title="Let the camera follow each chapter"><span class="camera-dot"></span><span>Auto camera</span></button>
          </div>
          <section id="cad-workspace" class="cad-workspace" aria-label="Illustrative CAD workspace operated by Codex" data-step="0">
            <div class="cad-window-bar"><span class="cad-window-icon" aria-hidden="true">⊞</span><strong>CAD workspace <span>· Codex</span></strong><span class="cad-window-dot" aria-hidden="true"></span></div>
            <div class="cad-file-tab">solar-workcell.cad <span>ILLUSTRATIVE</span></div>
            <div class="cad-desktop">
              <ol class="cad-feature-tree" aria-label="CAD feature tree"><li data-feature="0"><span>⌑</span> Site sketch</li><li data-feature="1" data-scope="solar"><span>▧</span> Solar arrays <small>×4</small></li><li data-feature="1" data-scope="racks"><span>▤</span> Equipment racks <small>×2</small></li><li data-feature="2"><span>┄</span> Service lanes</li></ol>
              <svg class="cad-plan-preview" viewBox="0 0 120 100" aria-hidden="true"><defs><pattern id="cad-grid" width="10" height="10" patternUnits="userSpaceOnUse"><path d="M10 0H0V10" fill="none" stroke="#30554f" stroke-width="0.4" /></pattern></defs><rect width="120" height="100" fill="url(#cad-grid)" /><path class="cad-boundary" d="M10 12h100v76H10z" /><g class="cad-assemblies"><path data-scope="solar" d="M18 22h17v20H18zm22 0h17v20H40zm22 0h17v20H62zm22 0h17v20H84z" /><path data-scope="solar" d="M26 22v20m22-20v20m22-20v20m22-20v20M18 32h17m5 0h17m5 0h17m5 0h17" /><path data-scope="racks" d="M18 62h17v15H18zm22 0h17v15H40z" /></g><path class="cad-lanes" d="M14 51h92M106 22v55" /><path class="cad-axis" d="M6 92h10M6 92V82" /><circle class="cad-sketch-point" cx="10" cy="12" r="2" /><circle class="cad-sketch-point" cx="110" cy="88" r="2" /></svg>
            </div>
            <div class="cad-active-tool"><span>ACTIVE TOOL</span><strong id="cad-tool">Footprint sketch</strong><small id="cad-operation">Define the shared construction site</small></div>
            <div class="cad-export"><div><span id="cad-export-label">Assembly target</span><strong id="cad-export-count">28 components</strong></div><div class="cad-export-track"><span id="cad-export-progress"></span></div></div>
          </section>
          <div class="scene-caption">
            <div class="caption-step"><span id="phase-number">01</span><span class="caption-rule"></span><span id="phase-label">DESIGN</span></div>
            <h2 id="phase-title">Designing the workcell.</h2>
            <p id="phase-description">Codex turns the site brief into a CAD layout and a shared work plan.</p>
          </div>
          <div class="scene-scale" aria-hidden="true"><span></span><small>WORKCELL VIEW</small></div>
          <div id="scene-error" class="scene-error" role="alert" hidden></div>
          <div class="camera-bar" aria-label="Camera views">
            <span>VIEW</span>
            <button data-camera="overview" aria-pressed="false">Overview</button>
            <button data-camera="cad" class="is-selected" aria-pressed="true">Plan</button>
            <button data-camera="handoff" aria-pressed="false">Handoff</button>
            <button data-camera="service" aria-pressed="false">Service</button>
          </div>
        </div>

        <div class="playback-panel" aria-label="Simulation playback">
          <div class="playback-controls">
            <button id="play-pause" class="play-button" aria-label="Pause simulation">${icons.pause}</button>
            <button id="replay" class="icon-button replay-button" aria-label="Replay from start" title="Replay (R)">${icons.replay}</button>
            <div class="playback-time"><span id="time-current">00:00</span><span id="time-total">/ 02:45</span></div>
            <div class="timeline-wrap"><input id="timeline" type="range" min="0" max="165" value="0" step="0.1" aria-label="Simulation time" /><div class="timeline-ticks" aria-hidden="true">${chapters
              .slice(1)
              .map(
                ({ time }) =>
                  `<i style="left:${(time / DURATION) * 100}%"></i>`,
              )
              .join("")}</div></div>
            <label class="speed-control"><span class="sr-only">Playback speed</span><select id="speed" aria-label="Playback speed"><option value="0.5">0.5×</option><option value="1" selected>1×</option><option value="2">2×</option><option value="4">4×</option></select></label>
          </div>
          <nav class="chapter-list" aria-label="Mission chapters">${chapters.map((chapter, index) => `<button data-chapter="${index}" class="chapter${index === 0 ? " is-current" : ""}" ${index === 0 ? 'aria-current="step"' : ""}><span class="chapter-index">0${index + 1}</span><span>${chapter.label}</span><small>${formatTime(chapter.time)}</small></button>`).join("")}</nav>
        </div>
      </section>

      <aside class="mission-control" aria-label="Codex mission control">
        <div class="control-heading"><div class="codex-avatar" aria-hidden="true">⌘</div><div><span class="eyebrow">COORDINATION LAYER</span><h2>Codex <span>/ Mission control</span></h2></div><span class="control-light" aria-hidden="true"></span></div>
        <div class="mission-summary"><div class="summary-label"><span>WORKCELL ASSEMBLY</span><span id="progress-percent">0%</span></div><div class="progress-track"><span id="mission-progress"></span></div><div class="mission-metrics"><div><strong><span id="parts-placed">0</span><small> / <span id="parts-total">28</span></small></strong><span>components placed</span></div><div><strong id="handoffs">0</strong><span>cargo handoffs</span></div><div><strong>06</strong><span>specialists</span></div></div></div>
        <div class="plan-section"><div class="section-heading"><h3>Shared work plan</h3><span id="plan-count">6 CHAPTERS</span></div><ol class="task-flow">${chapters.map((chapter, index) => `<li data-task="${index}" class="${index === 0 ? "is-active" : ""}"><span class="task-node">${String(index + 1).padStart(2, "0")}</span><div><strong>${chapter.detail}</strong><span>${chapter.owner}</span></div><span class="task-state">${index === 0 ? "ACTIVE" : "QUEUED"}</span></li>`).join("")}</ol></div>
        <div class="activity-section"><div class="section-heading"><h3>Illustrative activity</h3><span class="activity-symbol" aria-hidden="true">↳</span></div><ol id="activity-feed" class="activity-feed" aria-label="Scripted tool calls and outcomes"></ol><div class="activity-footnote"><span></span>Scripted tool calls & outcomes</div></div>
      </aside>
    </div>

    <section class="fleet-section" aria-labelledby="fleet-heading"><div class="fleet-heading"><h2 id="fleet-heading">The workforce <span>06 SPECIALISTS</span></h2><p>One shared plan. Distinct capabilities.</p></div><div class="worker-grid">${workerRoles.map(([id, role, color]) => `<article class="worker-card" id="worker-${id}" style="--worker-color:${color}"><div class="worker-top"><div class="robot-icon">${robotIcon(role)}</div><div class="worker-identity"><h3>${id}<span>${role}</span></h3><span class="worker-status">Standing by</span></div><span class="worker-dot" aria-hidden="true"></span></div><p class="worker-task">Awaiting the site plan</p><div class="worker-footer"><span class="battery-icon" aria-hidden="true"><i></i></span><span class="battery-value">100%</span><span class="worker-energy">illustrative energy</span></div></article>`).join("")}</div></section>
  </main>

  <footer class="app-footer"><span><span class="footer-mark">E</span> An Engram concept study <span class="footer-separator">/</span> Scripted motion, assignments & outcomes</span><span class="keyboard-hints"><kbd>SPACE</kbd> play / pause <kbd>R</kbd> replay <span class="footer-separator">·</span> Drag to orbit</span></footer>

  <dialog id="environment-dialog" aria-labelledby="environment-title"><form method="dialog" class="dialog-close-form"><button class="icon-button" aria-label="Close environment settings">${icons.close}</button></form><div class="eyebrow">SCENE ENVIRONMENT</div><h2 id="environment-title">Bring your world.</h2><p class="dialog-intro">Import a downloaded World Labs Marble scene as the backdrop for the solar workcell.</p><div class="environment-state"><span class="signal-dot"></span><div><strong id="environment-name">Temporary layout preview</strong><p id="environment-status" role="status">No Marble world has been imported.</p></div></div><label class="file-control"><span>${icons.upload}<strong>Choose splat environment</strong><small>SPZ, RAD, PLY or SPLAT</small></span><input id="world-file" type="file" accept=".spz,.rad,.ply,.splat" /></label><label class="file-control secondary"><span>${icons.cube}<strong>Choose collider mesh</strong><small>Optional GLB</small></span><input id="collider-file" type="file" accept=".glb" /></label><p id="collider-status" class="collider-status" role="status">No collider mesh imported.</p><fieldset class="alignment-controls"><legend>Align the imported scene</legend><div><label for="world-scale">Scale</label><input id="world-scale" type="number" min="0.001" max="1000" step="0.1" value="1" /><span>×</span></div><div><label for="world-height">Height</label><input id="world-height" type="number" min="-1000" max="1000" step="0.25" value="0" /><span>m</span></div><div><label for="world-yaw">Rotation</label><input id="world-yaw" type="number" min="-360" max="360" step="5" value="0" /><span>°</span></div><div><label for="world-x">Offset X</label><input id="world-x" type="number" min="-10000" max="10000" step="0.5" value="0" /><span>m</span></div><div><label for="world-z">Offset Z</label><input id="world-z" type="number" min="-10000" max="10000" step="0.5" value="0" /><span>m</span></div></fieldset><label class="flip-control"><input id="world-flip" type="checkbox" /> Flip vertical axis <span>180° on X</span></label><p class="dialog-note">Standalone RAD files are supported; chunked RAD packages need their companion assets. Files are read locally in this browser. The workcell choreography is scripted; imported geometry does not make the concept a physics simulation.</p></dialog>
`;

function element<T extends HTMLElement = HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

function formatTime(seconds: number): string {
  const value = Math.floor(seconds);
  return `${Math.floor(value / 60)
    .toString()
    .padStart(2, "0")}:${(value % 60).toString().padStart(2, "0")}`;
}

async function start(): Promise<void> {
  const world = new ConceptWorld(element("world"));
  await world.initialized;
  const query = new URLSearchParams(location.search);
  const requestedTime = Number(query.get("t") ?? 0);
  let time = Number.isFinite(requestedTime)
    ? Math.max(0, Math.min(DURATION, requestedTime))
    : 0;
  let mode: "sandbox" | "presentation" =
    query.get("mode") === "presentation" ? "presentation" : "sandbox";
  let config: SandboxConfig = { scope: "full", swapCouriers: false };
  let preset: "normal" | "blocked" | "outage" = "normal";
  const sandbox = new Sandbox(config);
  let frame = sandbox.snapshot();
  let playing =
    mode === "presentation" &&
    query.get("autoplay") !== "0" &&
    !matchMedia("(prefers-reduced-motion: reduce)").matches &&
    time < DURATION;
  let speed = 1;
  let autoCamera = true;
  let priorPhase = -1;
  let lastMessages = "";
  let previousFrame = performance.now();
  let nextUiUpdate = 0;
  let animationFrame = 0;
  const timeline = element<HTMLInputElement>("timeline");
  const playButton = element<HTMLButtonElement>("play-pause");
  const environmentDialog = element<HTMLDialogElement>("environment-dialog");

  const taskFlow = document.querySelector<HTMLOListElement>(".task-flow")!;
  const guidedPlan = taskFlow.innerHTML;
  let lastPlan = "";
  const panel = mountSandboxPanel(element("sandbox-panel"), {
    onMode(nextMode) {
      mode = nextMode;
      playing = false;
      priorPhase = -1;
      lastPlan = "";
      taskFlow.innerHTML = guidedPlan;
      render();
      updatePlayButton();
    },
    onApply(nextConfig, nextPreset) {
      config = nextConfig;
      preset = nextPreset;
      resetSandbox();
    },
    onRoute(route) {
      frame = sandbox.setRoute(route);
      render();
    },
    onWorker(id, available) {
      frame = sandbox.setWorkerAvailable(id, available);
      render();
    },
    onNext() {
      playing = false;
      frame = sandbox.next();
      render();
      updatePlayButton();
    },
  });

  function resetSandbox(): void {
    frame = sandbox.reset(config);
    if (preset === "blocked") frame = sandbox.setRoute("blocked");
    if (preset === "outage") frame = sandbox.setWorkerAvailable("C1", false);
    playing = false;
    priorPhase = -1;
    previousFrame = performance.now();
    render();
    updatePlayButton();
  }

  function updatePlayButton(): void {
    playButton.innerHTML = playing ? icons.pause : icons.play;
    playButton.setAttribute(
      "aria-label",
      playing
        ? "Pause simulation"
        : mode === "sandbox"
          ? "Run scenario"
          : "Play simulation",
    );
    playButton.title = `${playing ? "Pause" : "Play"} (Space)`;
    document.body.classList.toggle("is-playing", playing);
  }

  function selectCamera(name: (typeof chapters)[number]["camera"]): void {
    world.setCamera(name);
    document
      .querySelectorAll<HTMLButtonElement>("[data-camera]")
      .forEach((button) => {
        const selected = button.dataset.camera === name;
        button.classList.toggle("is-selected", selected);
        button.setAttribute("aria-pressed", String(selected));
      });
  }

  function render(updateUi = true): void {
    const interactive = mode === "sandbox";
    const status = interactive ? world.setSandbox(frame) : world.setTime(time);
    const totalParts = interactive ? frame.totalParts : 28;
    if (status.phaseIndex !== priorPhase) {
      priorPhase = status.phaseIndex;
      if (autoCamera)
        selectCamera(chapters[status.phaseIndex]?.camera ?? "overview");
      updateUi = true;
    }
    if (!updateUi) return;
    const cadWorkspace = element("cad-workspace");
    cadWorkspace.hidden = interactive ? frame.elapsed > 0 : time >= 25;
    cadWorkspace
      .querySelectorAll<HTMLElement | SVGElement>("[data-scope]")
      .forEach((part) => {
        part.style.display =
          interactive &&
          config.scope !== "full" &&
          part.dataset.scope !== config.scope
            ? "none"
            : "";
      });
    if (!cadWorkspace.hidden) {
      const step = interactive ? 3 : Math.min(3, Math.floor(time / 6));
      const tools = [
        ["Footprint sketch", "Define the shared construction site"],
        ["Parametric assemblies", "Place four arrays and two equipment racks"],
        ["Service lane layout", "Reserve access between the assemblies"],
        [
          "Export construction plan",
          "Package components for the shared task plan",
        ],
      ];
      cadWorkspace.dataset.step = String(step);
      element("cad-tool").textContent = interactive
        ? "Scenario plan ready"
        : tools[step][0];
      element("cad-operation").textContent = interactive
        ? "Choose a scenario, then run or step through the work"
        : tools[step][1];
      cadWorkspace
        .querySelectorAll<HTMLElement>("[data-feature]")
        .forEach((feature) => {
          const featureStep = Number(feature.dataset.feature);
          feature.classList.toggle("is-current", featureStep === step);
          feature.classList.toggle("is-ready", featureStep < step);
        });
      const exported = interactive
        ? totalParts
        : Math.floor(Math.min(1, Math.max(0, (time - 18) / 6)) * 28);
      element("cad-export-label").textContent = interactive
        ? "Selected CAD parts"
        : step === 3
          ? "Scripted export"
          : "Assembly target";
      element("cad-export-count").textContent =
        step === 3 ? `${exported} / ${totalParts} components` : "28 components";
      element("cad-export-progress").style.width =
        `${(exported / totalParts) * 100}%`;
    }
    panel.update({
      mode,
      route: frame.route,
      unavailable: frame.unavailable,
      complete: frame.complete,
      totalParts,
      ...config,
    });
    document.body.dataset.mode = mode;
    element("time-current").textContent = formatTime(
      interactive ? frame.elapsed : time,
    );
    element("time-total").textContent = interactive ? "elapsed" : "/ 02:45";
    element("replay").setAttribute(
      "aria-label",
      interactive ? "Reset scenario" : "Replay from start",
    );
    element("replay").title = interactive ? "Reset scenario (R)" : "Replay (R)";
    element("parts-total").textContent = String(totalParts);
    timeline.disabled = interactive;
    timeline.max = interactive ? "100" : String(DURATION);
    timeline.value = String(interactive ? status.progress * 100 : time);
    timeline.style.setProperty(
      "--playhead",
      `${(interactive ? status.progress : time / DURATION) * 100}%`,
    );
    timeline.setAttribute(
      "aria-label",
      interactive ? "Scenario completion" : "Simulation time",
    );
    timeline.setAttribute(
      "aria-valuetext",
      interactive
        ? `${status.partsPlaced} of ${totalParts} parts`
        : `${formatTime(time)} of 02:45`,
    );
    document.querySelector<HTMLElement>(".chapter-list")!.hidden = interactive;
    document.querySelector<HTMLElement>(".timeline-ticks")!.hidden =
      interactive;
    document.querySelector<HTMLElement>(".mission-brief span")!.textContent =
      interactive && config.scope === "solar"
        ? "Four solar arrays. 16 components."
        : interactive && config.scope === "racks"
          ? "Two equipment racks. 12 components."
          : "Four solar arrays. Two equipment racks.";
    document.querySelector<HTMLElement>(
      ".activity-footnote",
    )!.lastChild!.textContent = interactive
      ? "Simulated decisions & outcomes"
      : "Scripted tool calls & outcomes";
    element("activity-feed").setAttribute(
      "aria-label",
      interactive
        ? "Simulated decisions and outcomes"
        : "Scripted tool calls and outcomes",
    );
    if (interactive) {
      const assemblies = [
        ...new Set(frame.jobs.map((job) => job.part.split(".")[0])),
      ];
      const plan = assemblies.map((name) => {
        const batch = frame.jobs.filter((job) =>
          job.part.startsWith(`${name}.`),
        );
        const placed = batch.filter((job) => job.state === "complete").length;
        const active = batch.find((job) => job.state === "active");
        const held =
          active &&
          status.workers.some(
            (worker) =>
              [
                active.courier,
                active.worker,
                ...(active.joint ? ["L1"] : []),
              ].includes(worker.id as typeof active.worker) &&
              ["Holding", "Unavailable"].includes(worker.status),
          );
        return { name, placed, total: batch.length, active, held };
      });
      const key = JSON.stringify(
        plan.map((row) => ({
          ...row,
          active: row.active && {
            part: row.active.part,
            courier: row.active.courier,
            worker: row.active.worker,
            joint: row.active.joint,
          },
        })),
      );
      if (key !== lastPlan) {
        lastPlan = key;
        taskFlow.replaceChildren(
          ...plan.map((row, index) => {
            const item = document.createElement("li");
            item.className =
              row.placed === row.total
                ? "is-complete"
                : row.active
                  ? "is-active"
                  : "";
            item.innerHTML = `<span class="task-node">${String(index + 1).padStart(2, "0")}</span><div><strong>${row.name.replace("solar-", "Solar array ").replace("rack-", "Equipment rack ")}</strong><span></span></div><span class="task-state"></span>`;
            item.querySelector("div span")!.textContent = row.active
              ? `${row.active.courier} → ${row.active.joint ? "A1 + L1" : row.active.worker} · ${row.placed}/${row.total}`
              : `${row.placed} / ${row.total} components`;
            item.querySelector(".task-state")!.textContent =
              row.placed === row.total
                ? "DONE"
                : row.held
                  ? "HELD"
                  : row.active
                    ? "ACTIVE"
                    : "QUEUED";
            return item;
          }),
        );
      }
      element("plan-count").textContent = `${assemblies.length} ASSEMBLIES`;
    } else element("plan-count").textContent = "6 CHAPTERS";
    element("phase-number").textContent = String(
      status.phaseIndex + 1,
    ).padStart(2, "0");
    element("phase-label").textContent = status.phaseLabel;
    element("phase-title").textContent = status.title;
    element("phase-description").textContent = status.description;
    const percent = Math.round(Math.max(0, Math.min(1, status.progress)) * 100);
    element("progress-percent").textContent = `${percent}%`;
    element("mission-progress").style.width = `${percent}%`;
    element("parts-placed").textContent = String(status.partsPlaced);
    element("handoffs").textContent = String(status.handoffs);

    document
      .querySelectorAll<HTMLButtonElement>("[data-chapter]")
      .forEach((button, index) => {
        button.classList.toggle("is-current", index === status.phaseIndex);
        button.classList.toggle("is-complete", index < status.phaseIndex);
        if (index === status.phaseIndex)
          button.setAttribute("aria-current", "step");
        else button.removeAttribute("aria-current");
      });
    document
      .querySelectorAll<HTMLElement>("[data-task]")
      .forEach((task, index) => {
        const done = index < status.phaseIndex || time >= DURATION;
        task.classList.toggle(
          "is-active",
          index === status.phaseIndex && !done,
        );
        task.classList.toggle("is-complete", done);
        task.querySelector(".task-state")!.textContent = done
          ? "DONE"
          : index === status.phaseIndex
            ? "ACTIVE"
            : "QUEUED";
      });
    for (const worker of status.workers) {
      const card = document.getElementById(`worker-${worker.id}`);
      if (!card) continue;
      card.querySelector(".worker-status")!.textContent = worker.status;
      card.querySelector(".worker-task")!.textContent = worker.task;
      card.querySelector<HTMLElement>(".worker-task")!.title = worker.task;
      const battery = Math.round(Math.max(0, Math.min(100, worker.battery)));
      card.querySelector(".battery-value")!.textContent = `${battery}%`;
      card.querySelector<HTMLElement>(".battery-icon i")!.style.width =
        `${battery}%`;
    }
    const messagesKey = JSON.stringify(status.messages);
    if (messagesKey !== lastMessages) {
      lastMessages = messagesKey;
      element("activity-feed").replaceChildren(
        ...status.messages.slice(-5).map((message) => {
          const item = document.createElement("li");
          const kind = document.createElement("span");
          kind.className = "activity-kind";
          kind.textContent = message.kind;
          const text = document.createElement("p");
          text.textContent = message.text;
          item.append(kind, text);
          return item;
        }),
      );
      element("activity-feed").scrollTop =
        element("activity-feed").scrollHeight;
    }
  }

  function seek(seconds: number): void {
    if (mode !== "presentation") return;
    time = Math.max(0, Math.min(DURATION, seconds));
    if (time >= DURATION) playing = false;
    previousFrame = performance.now();
    render();
    updatePlayButton();
  }

  function togglePlayback(): void {
    if (mode === "sandbox" && frame.complete) resetSandbox();
    else if (mode === "presentation" && time >= DURATION) seek(0);
    playing = !playing;
    previousFrame = performance.now();
    updatePlayButton();
  }

  function replay(): void {
    if (mode === "sandbox") {
      resetSandbox();
      return;
    }
    seek(0);
    playing = true;
    updatePlayButton();
  }

  playButton.addEventListener("click", togglePlayback);
  element("replay").addEventListener("click", replay);
  timeline.addEventListener("input", () => seek(Number(timeline.value)));
  element<HTMLSelectElement>("speed").addEventListener("change", (event) => {
    speed = Number((event.target as HTMLSelectElement).value);
  });
  document
    .querySelectorAll<HTMLButtonElement>("[data-chapter]")
    .forEach((button) => {
      button.addEventListener("click", () =>
        seek(chapters[Number(button.dataset.chapter)].time),
      );
    });
  document
    .querySelectorAll<HTMLButtonElement>("[data-camera]")
    .forEach((button) => {
      button.addEventListener("click", () => {
        autoCamera = false;
        element("auto-camera").classList.remove("is-selected");
        element("auto-camera").setAttribute("aria-pressed", "false");
        selectCamera(
          button.dataset.camera as (typeof chapters)[number]["camera"],
        );
      });
    });
  element("auto-camera").addEventListener("click", () => {
    autoCamera = !autoCamera;
    element("auto-camera").classList.toggle("is-selected", autoCamera);
    element("auto-camera").setAttribute("aria-pressed", String(autoCamera));
    if (autoCamera) selectCamera(chapters[priorPhase]?.camera ?? "overview");
  });
  element("ghosts").addEventListener("click", () => {
    const visible = element("ghosts").getAttribute("aria-pressed") !== "true";
    world.setGhosts(visible);
    element("ghosts").classList.toggle("is-selected", visible);
    element("ghosts").setAttribute("aria-pressed", String(visible));
  });
  document.addEventListener("keydown", (event) => {
    if (
      event.repeat ||
      event.metaKey ||
      event.ctrlKey ||
      event.altKey ||
      environmentDialog.open
    )
      return;
    if (
      event.target instanceof Element &&
      event.target.closest(
        "input, select, textarea, button, a, [contenteditable]",
      )
    )
      return;
    if (event.code === "Space") {
      event.preventDefault();
      togglePlayback();
    } else if (event.key.toLowerCase() === "r") {
      event.preventDefault();
      replay();
    }
  });

  element("open-environment").addEventListener("click", () =>
    environmentDialog.showModal(),
  );
  const worldInput = element<HTMLInputElement>("world-file");
  const colliderInput = element<HTMLInputElement>("collider-file");
  function applyEnvironmentTransform(): void {
    const fields = ["world-scale", "world-height", "world-yaw"].map((id) =>
      element<HTMLInputElement>(id),
    );
    if (fields.some((field) => !field.checkValidity() || field.value === ""))
      return;
    world.setEnvironmentTransform(
      Number(fields[0].value),
      Number(fields[1].value),
      Number(fields[2].value),
    );
    const offsets = ["world-x", "world-z"].map((id) =>
      element<HTMLInputElement>(id),
    );
    if (offsets.every((field) => field.checkValidity() && field.value !== "")) {
      world.setEnvironmentOffset(
        Number(offsets[0].value),
        Number(offsets[1].value),
      );
    }
    world.setEnvironmentFlip(element<HTMLInputElement>("world-flip").checked);
  }
  for (const id of [
    "world-scale",
    "world-height",
    "world-yaw",
    "world-x",
    "world-z",
    "world-flip",
  ]) {
    element(id).addEventListener("input", applyEnvironmentTransform);
  }
  worldInput.addEventListener("change", async () => {
    const file = worldInput.files?.[0];
    if (!file) return;
    worldInput.disabled = true;
    colliderInput.disabled = true;
    element("environment-status").textContent = "Loading splat environment…";
    try {
      await world.loadWorld(file);
      element("collider-status").textContent =
        "No collider mesh imported. Select the mesh for this world.";
      applyEnvironmentTransform();
      element("environment-name").textContent = file.name;
      element("environment-status").textContent =
        "Imported locally. Adjust the alignment controls to position the scene.";
      element("scene-mode").textContent = "IMPORTED WORLD";
      element("open-environment").querySelector("span")!.textContent =
        "World settings";
    } catch (error) {
      element("environment-status").textContent =
        `Import failed: ${error instanceof Error ? error.message : "Unable to read this file."}`;
    } finally {
      worldInput.disabled = false;
      colliderInput.disabled = false;
      worldInput.value = "";
    }
  });
  colliderInput.addEventListener("change", async () => {
    const file = colliderInput.files?.[0];
    if (!file) return;
    colliderInput.disabled = true;
    worldInput.disabled = true;
    element("collider-status").textContent = "Loading collider mesh…";
    try {
      await world.loadCollider(file);
      applyEnvironmentTransform();
      element("collider-status").textContent =
        `${file.name} — imported as a visual alignment reference.`;
    } catch (error) {
      element("collider-status").textContent =
        `Import failed: ${error instanceof Error ? error.message : "Unable to read this file."}`;
    } finally {
      colliderInput.disabled = false;
      worldInput.disabled = false;
      colliderInput.value = "";
    }
  });

  function tick(now: number): void {
    const elapsed = Math.min((now - previousFrame) / 1000, 0.1);
    previousFrame = now;
    if (playing) {
      if (mode === "sandbox") frame = sandbox.advance(elapsed * speed);
      else time = Math.min(DURATION, time + elapsed * speed);
      if (mode === "sandbox" ? frame.complete : time >= DURATION) {
        playing = false;
        updatePlayButton();
      }
      render(now >= nextUiUpdate || !playing);
      if (now >= nextUiUpdate) nextUiUpdate = now + 100;
    }
    animationFrame = requestAnimationFrame(tick);
  }

  render();
  updatePlayButton();
  animationFrame = requestAnimationFrame(tick);
  window.addEventListener("pagehide", (event) => {
    if (event.persisted) return;
    cancelAnimationFrame(animationFrame);
    world.dispose();
  });
}

void start().catch((error: unknown) => {
  const panel = element("scene-error");
  panel.hidden = false;
  panel.textContent = `The 3D scene could not start. ${error instanceof Error ? error.message : "Check that WebGL is available in this browser."}`;
  document
    .querySelectorAll<HTMLButtonElement | HTMLInputElement | HTMLSelectElement>(
      "main button, main input, main select",
    )
    .forEach((control) => {
      control.disabled = true;
    });
});
