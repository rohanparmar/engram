import "./sandbox.css";

type Mode = "sandbox" | "presentation";
type Route = "direct" | "blocked" | "detour";
type Worker = "C1" | "C2" | "A1" | "L1" | "I1" | "S1";
type Config = { scope: "full" | "solar" | "racks"; swapCouriers: boolean };
type Preset = "normal" | "blocked" | "outage";
type State = Config & {
  mode: Mode;
  route: Route;
  unavailable: string[];
  complete: boolean;
  totalParts: number;
};

export function mountSandboxPanel(
  host: HTMLElement,
  handlers: {
    onMode: (mode: Mode) => void;
    onApply: (config: Config, preset: Preset) => void;
    onRoute: (route: Route) => void;
    onWorker: (id: Worker, available: boolean) => void;
    onNext: () => void;
  },
): { update: (state: State) => void } {
  host.innerHTML = `
    <section class="sandbox-panel" aria-label="Concept scenario controls">
      <div class="sandbox-heading">
        <div class="sandbox-mode" role="group" aria-label="Demo mode">
          <button type="button" data-mode="sandbox" aria-pressed="true">Interactive sandbox</button>
          <button type="button" data-mode="presentation" aria-pressed="false">Guided demo</button>
        </div>
        <p class="sandbox-note">Change the plan. Introduce an incident. Explore the response.</p>
        <span class="sandbox-label">SCRIPTED SCENARIOS</span>
      </div>
      <fieldset class="sandbox-controls">
        <legend class="sr-only">Configure a scenario and control the workcell</legend>
        <form class="sandbox-setup">
          <label class="sandbox-field"><span>Starting scenario</span><select name="preset"><option value="normal">Open workcell</option><option value="blocked">Blocked west lane</option><option value="outage">C1 offline</option></select></label>
          <label class="sandbox-field"><span>Build scope</span><select name="scope"><option value="full">Full workcell</option><option value="solar">Solar arrays</option><option value="racks">Equipment racks</option></select></label>
          <label class="sandbox-swap"><input type="checkbox" name="swap" /><span>Swap courier assignments<small>C1 ⇄ C2</small></span></label>
          <div class="sandbox-apply"><button class="sandbox-primary" type="submit">Apply &amp; reset</button><span>Resets mission progress</span></div>
        </form>
        <div class="sandbox-incidents">
          <span class="sandbox-row-label">INJECT AN INCIDENT</span>
          <div class="sandbox-route-controls"><button type="button" data-action="block">Block west lane</button><button type="button" data-action="detour" disabled>Use detour</button></div>
          <div class="sandbox-worker-controls"><label class="sr-only" for="sandbox-worker">Worker availability</label><select id="sandbox-worker" name="worker"><option>C1</option><option>C2</option><option>A1</option><option>L1</option><option>I1</option><option>S1</option></select><button type="button" data-action="worker">Take offline</button></div>
          <button type="button" class="sandbox-next" data-action="next">Next task <span aria-hidden="true">→</span></button>
        </div>
      </fieldset>
      <p class="sandbox-status" role="status"></p>
    </section>
  `;

  const panel = host.querySelector<HTMLElement>(".sandbox-panel")!;
  const controls = panel.querySelector<HTMLFieldSetElement>("fieldset")!;
  const form = panel.querySelector<HTMLFormElement>("form")!;
  const preset = form.elements.namedItem("preset") as HTMLSelectElement;
  const scope = form.elements.namedItem("scope") as HTMLSelectElement;
  const swap = form.elements.namedItem("swap") as HTMLInputElement;
  const worker = panel.querySelector<HTMLSelectElement>("[name=worker]")!;
  const action = (name: string): HTMLButtonElement =>
    panel.querySelector<HTMLButtonElement>(`[data-action=${name}]`)!;
  const status = panel.querySelector<HTMLElement>(".sandbox-status")!;
  const modeButtons = panel.querySelectorAll<HTMLButtonElement>("[data-mode]");
  let state: State = {
    mode: "sandbox",
    route: "direct",
    unavailable: [],
    complete: false,
    totalParts: 28,
    scope: "full",
    swapCouriers: false,
  };
  let appliedConfig = "";

  function updateWorkerButton(): void {
    const offline = state.unavailable.includes(worker.value);
    action("worker").textContent = offline ? "Restore worker" : "Take offline";
    action("worker").setAttribute(
      "aria-label",
      offline ? `Restore ${worker.value}` : `Take ${worker.value} offline`,
    );
  }

  function update(next: State): void {
    state = next;
    const interactive = state.mode === "sandbox";
    controls.disabled = !interactive;
    panel.classList.toggle("sandbox-guided", !interactive);
    modeButtons.forEach((button) =>
      button.setAttribute(
        "aria-pressed",
        String(button.dataset.mode === state.mode),
      ),
    );
    // Rendering a new frame must not discard configuration the user is editing.
    const config = `${state.scope}:${state.swapCouriers}`;
    if (config !== appliedConfig) {
      scope.value = state.scope;
      swap.checked = state.swapCouriers;
      appliedConfig = config;
    }
    action("block").textContent =
      state.route === "direct" ? "Block west lane" : "Clear west lane";
    action("block").setAttribute(
      "aria-pressed",
      String(state.route !== "direct"),
    );
    action("detour").disabled = state.route !== "blocked";
    action("detour").setAttribute(
      "aria-pressed",
      String(state.route === "detour"),
    );
    action("next").disabled = state.complete;
    updateWorkerButton();
    const goal = {
      full: "Full workcell",
      solar: "Solar arrays",
      racks: "Equipment racks",
    }[state.scope];
    const route = {
      direct: "direct route",
      blocked: "west lane blocked",
      detour: "detour selected",
    }[state.route];
    const availability = state.unavailable.length
      ? `${state.unavailable.join(", ")} offline`
      : "all 6 workers available";
    const text = interactive
      ? `${goal} · ${state.totalParts} components · ${route} · ${availability}${state.complete ? " · Goal complete" : ""}`
      : "Guided playback · Return to the sandbox to change scenarios and worker availability.";
    if (status.textContent !== text) status.textContent = text;
  }

  modeButtons.forEach((button) =>
    button.addEventListener("click", () =>
      handlers.onMode(button.dataset.mode as Mode),
    ),
  );
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    handlers.onApply(
      { scope: scope.value as Config["scope"], swapCouriers: swap.checked },
      preset.value as Preset,
    );
  });
  action("block").addEventListener("click", () =>
    handlers.onRoute(state.route === "direct" ? "blocked" : "direct"),
  );
  action("detour").addEventListener("click", () => handlers.onRoute("detour"));
  action("worker").addEventListener("click", () =>
    handlers.onWorker(
      worker.value as Worker,
      state.unavailable.includes(worker.value),
    ),
  );
  action("next").addEventListener("click", handlers.onNext);
  worker.addEventListener("change", updateWorkerButton);
  update(state);
  return { update };
}
