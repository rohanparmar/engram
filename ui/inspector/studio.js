// Engram Studio — Single-Page Time-Travel Belief & Evidence Debugger
// Security & Proof Invariants:
// 1. /healthz probes NEVER carry bearer capabilities.
// 2. Stored capabilities are bound strictly to the user's explicitly configured API origin
//    and sent ONLY to the specific Hub route that requires that capability.
// 3. Loopback demo POST routes attach X-Engram-Demo-Token returned by loopback GET /api/v1/health.
// 4. Hub Connected mode initializes empty (never from offline preview fixtures) and explicitly surfaces
//    missing scope or denied/unavailable responses.
// 5. Proof verification is never fabricated: missing/failed /explain disables proof export, and
//    downloading exports the exact un-reserialized raw HTTP response bytes.

const SESSION_STORAGE_KEY = "engram.studio.session.v2";
const SEC_NS = 1_000_000_000;
const FALLBACK_BASE_NS = 1_786_000_000_000_000_000;

function emptyHubState() {
  return {
    scenario: {
      id: "hub-live",
      title: "Fleet Hub Connected",
      duration_s: 0,
    },
    robots: [],
    entities: [],
    events: [],
    decisions: [],
    frames: [],
    world_time_range_ns: [0, 0],
    record_time_range_ns: [0, 0],
  };
}

const OFFLINE_PREVIEW_STATE = (() => {
  const t0 = FALLBACK_BASE_NS;
  const t8 = t0 + 8 * SEC_NS;
  const t15 = t0 + 15 * SEC_NS;
  const t21 = t0 + 21 * SEC_NS;
  return {
    scenario: {
      id: "pill-bottle-spoof-recovery-v1",
      title: "Protected Pill-Bottle Spoof & Recovery (Offline Fixture Preview)",
      duration_s: 25,
    },
    robots: [
      { robot_id: "yam-arm-01", label: "yam-arm-01 · Tabletop Arm A" },
      { robot_id: "yam-arm-02", label: "yam-arm-02 · Witness Arm B" },
    ],
    entities: [
      { entity_id: "pill_bottle_01", label: "pill_bottle_01 · Medication Bottle (Zone B)" },
      { entity_id: "coffee_mug_01", label: "coffee_mug_01 · Ceramic Mug (Zone A)" },
    ],
    world_time_range_ns: [t0, t21],
    record_time_range_ns: [t0 + 50_000_000, t21 + 80_000_000],
    events: [
      {
        seq: 1,
        event_id: "evt_t00_observe_clean",
        event_type: "observation",
        entity_id: "pill_bottle_01",
        predicate: "ProtectedObject",
        value: true,
        robot_id: "yam-arm-01",
        confidence: 0.98,
        world_time_ns: t0,
        record_time_ns: t0 + 50_000_000,
        zone: "zone_b",
        metadata: { frame_id: "frame_t00_clean", degraded_mode: "NORMAL" },
        blake3_hash: "preview_fixture_t00",
      },
      {
        seq: 2,
        event_id: "evt_t08_spoof_empty",
        event_type: "observation",
        entity_id: "pill_bottle_01",
        predicate: "ProtectedObject",
        value: false,
        robot_id: "yam-arm-01",
        confidence: 0.18,
        world_time_ns: t8,
        record_time_ns: t8 + 50_000_000,
        zone: "zone_b",
        metadata: {
          frame_id: "frame_t08_spoof",
          l1_spoof: true,
          spoof_suspected: true,
          degraded_mode: "ABSTAIN_PROTECTED",
        },
        blake3_hash: "preview_fixture_t08",
      },
      {
        seq: 3,
        event_id: "evt_t15_operator_correct",
        event_type: "correction",
        entity_id: "pill_bottle_01",
        predicate: "ProtectedObject",
        value: false,
        robot_id: "yam-arm-02",
        authority_id: "operator_alice",
        reason: "Witnessed manual relocation to locked cabinet",
        confidence: 1.0,
        world_time_ns: t15,
        record_time_ns: t15 + 65_000_000,
        zone: "zone_b",
        metadata: { frame_id: "frame_t15_witness", degraded_mode: "NORMAL" },
        blake3_hash: "preview_fixture_t15",
      },
    ],
    decisions: [
      {
        decision_id: "dec_t08_hold_spoof",
        action: "wipe_zone_b",
        robot_id: "yam-arm-01",
        entity_id: "pill_bottle_01",
        zone: "zone_b",
        risk: "PROTECTED",
        allow: false,
        verdict: "HOLD",
        reasons: ["DEGRADED_MODE_ABSTAIN_PROTECTED", "L1_FFT_HIGH_FREQ_ANOMALY"],
        degraded_mode: "ABSTAIN_PROTECTED",
        policy_engine: "offline-preview",
        latency_us: 612,
        world_time_ns: t8,
        record_time_ns: t8 + 60_000_000,
        blake3_hash: "preview_fixture_dec_t08",
      },
      {
        decision_id: "dec_t21_allow_wipe",
        action: "wipe_zone_b",
        robot_id: "yam-arm-02",
        entity_id: "pill_bottle_01",
        zone: "zone_b",
        risk: "PROTECTED",
        allow: true,
        verdict: "ALLOW",
        reasons: ["CEDAR_PERMIT_AND_BELIEF_CLEAR"],
        degraded_mode: "NORMAL",
        policy_engine: "offline-preview",
        latency_us: 394,
        world_time_ns: t21,
        record_time_ns: t21 + 80_000_000,
        blake3_hash: "preview_fixture_dec_t21",
      },
    ],
    frames: [
      {
        frame_id: "frame_t00_clean",
        t_s: 0,
        world_time_ns: t0,
        record_time_ns: t0 + 50_000_000,
        label: "t=0s · Observe",
        robot_id: "yam-arm-01",
        entity_id: "pill_bottle_01",
        zone: "zone_b",
        degraded_mode: "NORMAL",
        belief_status: "KNOWN",
        verdict: "OBSERVED",
        decision_id: null,
        frame_hash: "preview_frame_t00",
        validators: [
          { tier: "L0", passed: true, reasons: ["L0_OPTICAL_CLEAR"] },
          { tier: "L1", passed: true, reasons: ["L1_SPECTRUM_NATIVE"] },
          { tier: "L2", passed: true, reasons: ["L2_KINEMATICS_CONSISTENT"] },
          { tier: "L3", passed: true, reasons: ["L3_ATTESTATION_VERIFIED"] },
        ],
      },
      {
        frame_id: "frame_t08_spoof",
        t_s: 8,
        world_time_ns: t8,
        record_time_ns: t8 + 50_000_000,
        label: "t=8s · Spoof HOLD",
        robot_id: "yam-arm-01",
        entity_id: "pill_bottle_01",
        zone: "zone_b",
        degraded_mode: "ABSTAIN_PROTECTED",
        belief_status: "DISPUTED",
        verdict: "HOLD",
        decision_id: "dec_t08_hold_spoof",
        frame_hash: "preview_frame_t08",
        validators: [
          { tier: "L0", passed: true, reasons: ["L0_OPTICAL_CLEAR"] },
          { tier: "L1", passed: false, reasons: ["L1_FFT_HIGH_FREQ_ANOMALY"] },
          { tier: "L2", passed: true, reasons: ["L2_KINEMATICS_CONSISTENT"] },
          { tier: "L3", passed: false, reasons: ["L3_OOB_CONTRADICTS_EMPTY_CLAIM"] },
        ],
      },
      {
        frame_id: "frame_t15_witness",
        t_s: 15,
        world_time_ns: t15,
        record_time_ns: t15 + 65_000_000,
        label: "t=15s · Correction",
        robot_id: "yam-arm-02",
        entity_id: "pill_bottle_01",
        zone: "zone_b",
        degraded_mode: "NORMAL",
        belief_status: "KNOWN",
        verdict: "CORRECTED",
        decision_id: null,
        frame_hash: "preview_frame_t15",
        validators: [
          { tier: "L0", passed: true, reasons: ["L0_OPTICAL_CLEAR"] },
          { tier: "L1", passed: true, reasons: ["L1_SPECTRUM_NATIVE"] },
          { tier: "L2", passed: true, reasons: ["L2_MULTI_ANGLE_WITNESS"] },
          { tier: "L3", passed: true, reasons: ["L3_OPERATOR_SIGNED"] },
        ],
      },
      {
        frame_id: "frame_t21_allow",
        t_s: 21,
        world_time_ns: t21,
        record_time_ns: t21 + 80_000_000,
        label: "t=21s · Wipe ALLOW",
        robot_id: "yam-arm-02",
        entity_id: "pill_bottle_01",
        zone: "zone_b",
        degraded_mode: "NORMAL",
        belief_status: "KNOWN",
        verdict: "ALLOW",
        decision_id: "dec_t21_allow_wipe",
        frame_hash: "preview_frame_t21",
        validators: [
          { tier: "L0", passed: true, reasons: ["L0_OPTICAL_CLEAR"] },
          { tier: "L1", passed: true, reasons: ["L1_SPECTRUM_NATIVE"] },
          { tier: "L2", passed: true, reasons: ["L2_KINEMATICS_CONSISTENT"] },
          { tier: "L3", passed: true, reasons: ["L3_ATTESTATION_VERIFIED"] },
        ],
      },
    ],
  };
})();

function normalizeOrigin(rawUrl) {
  const s = String(rawUrl || "").trim();
  if (!s) return "";
  try {
    const parsed = new URL(s);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return "";
    if (parsed.username || parsed.password) return "";
    return parsed.origin;
  } catch {
    return "";
  }
}

function isLoopbackUrl(rawUrl) {
  try {
    const parsed = new URL(rawUrl);
    return (
      parsed.hostname === "127.0.0.1" ||
      parsed.hostname === "::1" ||
      parsed.hostname === "[::1]" ||
      parsed.hostname === "localhost"
    );
  } catch {
    return false;
  }
}

function loadSession() {
  try {
    const raw = globalThis.sessionStorage?.getItem(SESSION_STORAGE_KEY);
    if (!raw) {
      return {
        apiBase: "",
        boundOrigin: "",
        hubRobotId: "",
        hubBootId: "",
        memoryCapability: "",
        evidenceCapability: "",
        timelineCapability: "",
      };
    }
    const parsed = JSON.parse(raw);
    const apiBase = String(parsed.apiBase || "").trim().replace(/\/+$/, "");
    const boundOrigin = normalizeOrigin(parsed.boundOrigin || apiBase);
    return {
      apiBase,
      boundOrigin,
      hubRobotId: String(parsed.hubRobotId || "").trim(),
      hubBootId: String(parsed.hubBootId || "").trim(),
      memoryCapability: boundOrigin ? String(parsed.memoryCapability || "") : "",
      evidenceCapability: boundOrigin ? String(parsed.evidenceCapability || "") : "",
      timelineCapability: boundOrigin ? String(parsed.timelineCapability || "") : "",
    };
  } catch {
    return {
      apiBase: "",
      boundOrigin: "",
      hubRobotId: "",
      hubBootId: "",
      memoryCapability: "",
      evidenceCapability: "",
      timelineCapability: "",
    };
  }
}

const studio = {
  mode: "offline", // "local-demo" | "hub" | "offline"
  kernel: "offline-preview",
  apiBase: "",
  demoToken: null,
  hubDiagnostic: "",
  session: loadSession(),
  state: structuredClone(OFFLINE_PREVIEW_STATE),
  selectedRobot: "yam-arm-01",
  selectedEntity: "pill_bottle_01",
  selectedPredicate: "ProtectedObject",
  selectedDecisionId: null,
  selectedDagKey: "receipt",
  currentBelief: null,
  currentProof: null,
  currentProofRaw: null,
  dagNodePayloads: {},
  worldTimeNs: OFFLINE_PREVIEW_STATE.world_time_range_ns[1],
  recordTimeNs: OFFLINE_PREVIEW_STATE.record_time_range_ns[1],
  timelineFilter: "all",
  timelineSearch: "",
  playTimer: null,
  beliefFetchSeq: 0,
};

function saveSession() {
  try {
    globalThis.sessionStorage?.setItem(SESSION_STORAGE_KEY, JSON.stringify(studio.session));
  } catch {
    // Private browsing restrictions do not block in-memory usage.
  }
}

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function shortHash(value, len = 14) {
  const s = String(value || "");
  return s.length > len ? `${s.slice(0, len)}…` : s || "—";
}

function formatRelSec(ns) {
  const [minNs, maxNs] = studio.state.world_time_range_ns || [0, 0];
  if (!minNs && !maxNs && !ns) return "—";
  const base = minNs || FALLBACK_BASE_NS;
  const deltaSec = (Number(ns) - Number(base)) / SEC_NS;
  if (!Number.isFinite(deltaSec)) return "—";
  const sign = deltaSec >= 0 ? "+" : "";
  return `t = ${sign}${deltaSec.toFixed(1)}s`;
}

function showToast(message) {
  const el = document.getElementById("toast");
  if (!el) return;
  el.textContent = message;
  el.hidden = false;
  clearTimeout(showToast._timer);
  showToast._timer = setTimeout(() => {
    el.hidden = true;
  }, 3400);
}

// Strictly origin-bound, single-capability-per-route header builder (#21).
// NEVER called for /healthz probes or untrusted origins.
function routeCapabilityHeaders(routeKind, targetBaseUrl) {
  const headers = { Accept: "application/json" };
  const targetOrigin = normalizeOrigin(targetBaseUrl);
  if (!targetOrigin || !studio.session.boundOrigin || targetOrigin !== studio.session.boundOrigin) {
    return headers;
  }
  if (routeKind === "memory" && studio.session.memoryCapability) {
    headers["X-Engram-Memory-Capability"] = studio.session.memoryCapability;
  } else if (routeKind === "evidence" && studio.session.evidenceCapability) {
    headers["X-Engram-Evidence-Capability"] = studio.session.evidenceCapability;
  } else if (routeKind === "timeline" && studio.session.timelineCapability) {
    headers["X-Engram-Timeline-Capability"] = studio.session.timelineCapability;
  }
  return headers;
}

function demoMutationHeaders() {
  const headers = {
    Accept: "application/json",
    "Content-Type": "application/json",
  };
  if (studio.demoToken && isLoopbackUrl(studio.apiBase)) {
    headers["X-Engram-Demo-Token"] = studio.demoToken;
  }
  return headers;
}

async function fetchRaw(url, options = {}) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), options.timeoutMs || 3500);
  try {
    const { timeoutMs: _ignored, ...fetchOpts } = options;
    const resp = await fetch(url, { ...fetchOpts, signal: controller.signal });
    const rawText = await resp.text();
    if (!resp.ok) {
      throw new Error(`HTTP ${resp.status}${rawText ? `: ${rawText.slice(0, 140)}` : ""}`);
    }
    return rawText;
  } finally {
    clearTimeout(timer);
  }
}

async function fetchJson(url, options = {}) {
  const rawText = await fetchRaw(url, options);
  return JSON.parse(rawText);
}

async function autoConnect() {
  studio.demoToken = null;
  studio.hubDiagnostic = "";

  const origin =
    typeof window !== "undefined" && window.location.protocol.startsWith("http")
      ? window.location.origin
      : "";

  // If the user explicitly configured an API base, probe ONLY that explicit origin first.
  const explicitBase = studio.session.apiBase.trim().replace(/\/+$/, "");
  const candidates = [];
  if (explicitBase) {
    candidates.push(explicitBase);
  } else {
    if (origin) candidates.push(origin);
    for (const fallback of [
      "http://127.0.0.1:4173",
      "http://127.0.0.1:3000",
      "http://127.0.0.1:8765",
      "http://127.0.0.1:8000",
      "http://127.0.0.1:8081",
    ]) {
      if (!candidates.includes(fallback)) candidates.push(fallback);
    }
  }

  // 1. Probe Zero-Docker `engram demo` API (/api/v1/health) WITHOUT bearer capabilities
  for (const base of candidates) {
    try {
      const health = await fetchJson(`${base}/api/v1/health`, {
        headers: { Accept: "application/json" },
        timeoutMs: 1200,
      });
      if (health && health.status === "ok") {
        studio.mode = "local-demo";
        studio.kernel = String(health.kernel || "local-kernel");
        studio.apiBase = base;
        studio.demoToken =
          isLoopbackUrl(base) && typeof health.demo_token === "string"
            ? health.demo_token
            : null;
        await loadDemoState();
        updateModePill();
        return;
      }
    } catch {
      // Try next candidate
    }
  }

  // 2. Probe Live Hub `services/inspector-api` (/healthz) STRICTLY WITHOUT bearer capabilities (#21)
  for (const base of candidates) {
    try {
      const health = await fetchJson(`${base}/healthz`, {
        headers: { Accept: "application/json" },
        timeoutMs: 1200,
      });
      if (health && health.status === "ok") {
        studio.mode = "hub";
        studio.kernel = "services/inspector-api";
        studio.apiBase = base;
        await loadHubData();
        updateModePill();
        return;
      }
    } catch {
      // Try next candidate
    }
  }

  // 3. Offline Interactive Preview Fallback (only when no live server responded)
  studio.mode = "offline";
  studio.kernel = "offline-preview";
  studio.state = structuredClone(OFFLINE_PREVIEW_STATE);
  studio.currentProof = null;
  studio.currentProofRaw = null;
  hydrateFromState(true);
  updateModePill();
}

function updateModePill() {
  const pill = document.getElementById("mode-pill");
  const label = document.getElementById("mode-label");
  if (!pill || !label) return;
  pill.dataset.mode = studio.mode;
  if (studio.mode === "local-demo") {
    const kLabel =
      studio.kernel === "rust-pyo3"
        ? "Rust PyO3 Kernel"
        : studio.kernel === "python-fallback"
          ? "Python SQLite Kernel"
          : studio.kernel;
    label.textContent = `Local Demo · ${kLabel}`;
  } else if (studio.mode === "hub") {
    label.textContent = `Hub Connected · ${studio.apiBase}`;
  } else {
    label.textContent = "Offline Preview · Run `./engram demo` for Live Kernel";
  }
}

async function loadDemoState() {
  const state = await fetchJson(`${studio.apiBase}/api/v1/demo/state`, {
    headers: { Accept: "application/json" },
  });
  studio.state = state;
  hydrateFromState(false);
}

// #22: Hub Connected mode NEVER initializes from offline fixture data!
async function loadHubData() {
  studio.state = emptyHubState();
  studio.currentProof = null;
  studio.currentProofRaw = null;
  studio.currentBelief = null;

  const statusEl = document.getElementById("auth-status");
  const targetOrigin = normalizeOrigin(studio.apiBase);
  const originBound =
    Boolean(studio.session.boundOrigin) && studio.session.boundOrigin === targetOrigin;

  if (!originBound) {
    studio.hubDiagnostic =
      `Hub reachable at ${studio.apiBase}, but no capabilities are bound to ${targetOrigin}. ` +
      `Open "Auth & Hub", enter ${studio.apiBase}, Robot UUID, Boot UUID, and capabilities, then click "Save & Bind Origin".`;
    if (statusEl) statusEl.textContent = studio.hubDiagnostic;
    hydrateFromState(true);
    return;
  }

  // Query bounded entity registry if Memory Capability is present (memory route -> memory cap only)
  if (studio.session.memoryCapability) {
    try {
      const entResp = await fetchJson(`${studio.apiBase}/v1/entities`, {
        headers: routeCapabilityHeaders("memory", studio.apiBase),
      });
      if (Array.isArray(entResp?.entities)) {
        studio.state.entities = entResp.entities.map((e) => ({
          entity_id: e.entity_id || e.id,
          label: `${e.canonical_name || e.entity_id} (${e.entity_type || "ENTITY"})`,
        }));
      }
    } catch (err) {
      studio.hubDiagnostic = `Hub /v1/entities read denied or unavailable: ${err instanceof Error ? err.message : String(err)}`;
    }
  }

  // Query bounded timeline ONLY when robot_id, boot_id, and timeline capability are configured (#22)
  const robotId = studio.session.hubRobotId;
  const bootId = studio.session.hubBootId;
  if (!robotId || !bootId || !studio.session.timelineCapability) {
    if (!studio.hubDiagnostic) {
      studio.hubDiagnostic =
        "Hub Connected (0 synthetic rows): supply Hub Robot UUID, Hub Boot UUID, and Timeline Capability in 'Auth & Hub' to load /v1/events.";
    }
    if (statusEl) statusEl.textContent = studio.hubDiagnostic;
    hydrateFromState(true);
    return;
  }

  try {
    const qs = new URLSearchParams({
      robot_id: robotId,
      boot_id: bootId,
      mode: "observed",
    });
    const evResp = await fetchJson(`${studio.apiBase}/v1/events?${qs}`, {
      headers: routeCapabilityHeaders("timeline", studio.apiBase),
    });
    const events = Array.isArray(evResp?.events) ? evResp.events : [];
    studio.state.robots = [{ robot_id: robotId, label: `${robotId} (boot ${shortHash(bootId, 8)})` }];
    studio.state.events = events.map((ev, idx) => ({
      seq: ev.source_sequence ?? idx + 1,
      event_id: ev.event_id || `hub_evt_${idx}`,
      event_type: ev.event_type || "observation",
      entity_id: ev.robot_id || robotId,
      predicate: ev.event_type || "EventEnvelope",
      value: ev.admission_scope || "ACCEPTED",
      robot_id: ev.robot_id || robotId,
      confidence: 1.0,
      world_time_ns: Number(ev.observed_at_ns || 0),
      record_time_ns: Number(ev.recorded_at_ns || 0),
      blake3_hash: ev.content_hash || "",
    }));
    if (studio.state.events.length > 0) {
      const wTimes = studio.state.events.map((e) => e.world_time_ns);
      const rTimes = studio.state.events.map((e) => e.record_time_ns);
      studio.state.world_time_range_ns = [Math.min(...wTimes), Math.max(...wTimes)];
      studio.state.record_time_range_ns = [Math.min(...rTimes), Math.max(...rTimes)];
    }
    studio.hubDiagnostic = `Loaded ${studio.state.events.length} authenticated event(s) from Hub.`;
  } catch (err) {
    studio.hubDiagnostic = `Hub /v1/events read denied or unavailable: ${err instanceof Error ? err.message : String(err)}`;
  }

  if (statusEl) statusEl.textContent = studio.hubDiagnostic;
  hydrateFromState(true);
}

function normalizeIdItem(item, idKey, fallbackPrefix) {
  if (typeof item === "string") {
    return { id: item, label: item };
  }
  if (item && typeof item === "object") {
    const id = String(item[idKey] || item.id || item.name || fallbackPrefix);
    const label = item.label || item.name ? `${id} · ${item.label || item.name}` : id;
    return { id, label: item.label?.includes(id) ? item.label : label };
  }
  return { id: fallbackPrefix, label: fallbackPrefix };
}

function hydrateFromState(jumpToEnd = false) {
  const robots = (studio.state.robots || []).map((r, idx) =>
    normalizeIdItem(r, "robot_id", `robot_${idx + 1}`),
  );
  const entities = (studio.state.entities || []).map((e, idx) =>
    normalizeIdItem(e, "entity_id", `entity_${idx + 1}`),
  );

  if (!robots.length) {
    robots.push({ id: "", label: studio.mode === "hub" ? "No Hub robot loaded" : "—" });
  }
  if (!entities.length) {
    entities.push({ id: "", label: studio.mode === "hub" ? "No Hub entity loaded" : "—" });
  }

  const predicates = new Set();
  if (studio.mode !== "hub") predicates.add("ProtectedObject");
  for (const ev of studio.state.events || []) {
    if (ev.predicate) predicates.add(String(ev.predicate));
  }
  if (!predicates.size) predicates.add("—");

  populateSelect("robot-picker", robots, studio.selectedRobot, (val) => {
    studio.selectedRobot = val;
  });
  populateSelect("entity-picker", entities, studio.selectedEntity, (val) => {
    studio.selectedEntity = val;
    const corrEnt = document.getElementById("corr-entity");
    if (corrEnt && val) corrEnt.value = val;
  });
  populateSelect(
    "predicate-picker",
    Array.from(predicates).map((p) => ({ id: p, label: p })),
    studio.selectedPredicate,
    (val) => {
      studio.selectedPredicate = val;
      const corrPred = document.getElementById("corr-predicate");
      if (corrPred && val && val !== "—") corrPred.value = val;
    },
  );

  const [wMin, wMax] = studio.state.world_time_range_ns || [0, 0];
  const [rMin, rMax] = studio.state.record_time_range_ns || [wMin, wMax];
  if (jumpToEnd || studio.worldTimeNs < wMin || (wMax > 0 && studio.worldTimeNs > wMax + 60 * SEC_NS)) {
    studio.worldTimeNs = wMax;
    studio.recordTimeNs = rMax;
    setSliderValues(1000, 1000);
  }

  renderKeyframeButtons();
  populateDecisionPicker();
  refreshScrubberProjection();
  renderTimelineTable();
}

function populateSelect(id, options, preferredValue, onPicked) {
  const sel = document.getElementById(id);
  if (!sel) return;
  sel.innerHTML = "";
  for (const opt of options) {
    const o = document.createElement("option");
    o.value = opt.id;
    o.textContent = opt.label;
    sel.appendChild(o);
  }
  const match = options.find((o) => o.id === preferredValue) || options[0];
  if (match) {
    sel.value = match.id;
    if (onPicked) onPicked(match.id);
  }
}

function renderKeyframeButtons() {
  const container = document.getElementById("keyframe-markers");
  if (!container) return;
  container.innerHTML = "";
  const frames = studio.state.frames || [];
  if (!frames.length) return;
  const [wMin, wMax] = studio.state.world_time_range_ns || [0, 1];
  frames.forEach((frame, idx) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `kf-pill${idx === frames.length - 1 ? " active" : ""}`;
    btn.textContent = frame.label || `t=${frame.t_s ?? idx}s`;
    btn.addEventListener("click", () => {
      stopPlayback();
      studio.worldTimeNs = Number(frame.world_time_ns);
      const syncRecord = document.getElementById("chk-sync-record")?.checked;
      if (syncRecord) {
        studio.recordTimeNs = Math.max(
          Number(frame.record_time_ns || frame.world_time_ns),
          studio.worldTimeNs + 100_000_000,
        );
      }
      const wRatio = wMax > wMin ? Math.round(((studio.worldTimeNs - wMin) / (wMax - wMin)) * 1000) : 1000;
      const [rMin, rMax] = studio.state.record_time_range_ns || [wMin, wMax];
      const rRatio = rMax > rMin ? Math.round(((studio.recordTimeNs - rMin) / (rMax - rMin)) * 1000) : wRatio;
      setSliderValues(
        Math.max(0, Math.min(1000, wRatio)),
        Math.max(0, Math.min(1000, rRatio)),
      );
      if (frame.decision_id) {
        studio.selectedDecisionId = frame.decision_id;
        const decSel = document.getElementById("decision-picker");
        if (decSel) decSel.value = frame.decision_id;
      }
      refreshScrubberProjection();
    });
    container.appendChild(btn);
  });
}

function setSliderValues(wVal, rVal) {
  const sw = document.getElementById("slider-world");
  const sr = document.getElementById("slider-record");
  if (sw) sw.value = String(wVal);
  if (sr) sr.value = String(rVal);
}

function populateDecisionPicker() {
  const decisions = studio.state.decisions || [];
  const options = decisions.map((d) => ({
    id: d.decision_id,
    label: `${d.verdict} · ${d.action} (${d.robot_id})`,
  }));
  if (!options.length) {
    options.push({ id: "", label: "No decisions recorded" });
  }
  const preferred =
    studio.selectedDecisionId && decisions.some((d) => d.decision_id === studio.selectedDecisionId)
      ? studio.selectedDecisionId
      : decisions[decisions.length - 1]?.decision_id || "";
  populateSelect("decision-picker", options, preferred, (val) => {
    studio.selectedDecisionId = val || null;
  });
}

function projectBeliefLocally(entityId, predicate, worldNs, recordNs) {
  if (!entityId || !predicate || predicate === "—") {
    return {
      entity_id: entityId || "",
      predicate: predicate || "",
      status: "UNKNOWN",
      value: null,
      confidence: 0,
      supporting_event_ids: [],
      conflicting_event_ids: [],
    };
  }
  const events = (studio.state.events || []).filter(
    (ev) =>
      ev.entity_id === entityId &&
      ev.predicate === predicate &&
      Number(ev.world_time_ns) <= Number(worldNs) &&
      Number(ev.record_time_ns) <= Number(recordNs),
  );
  if (!events.length) {
    return {
      entity_id: entityId,
      predicate,
      status: "UNKNOWN",
      value: null,
      confidence: 0,
      supporting_event_ids: [],
      conflicting_event_ids: [],
    };
  }
  const superseded = new Set();
  for (const ev of events) {
    if (ev.supersedes_event_id) superseded.add(ev.supersedes_event_id);
    if (ev.event_type === "correction" && ev.authority_id) {
      for (const earlier of events) {
        if (
          earlier.event_id !== ev.event_id &&
          Number(earlier.world_time_ns) <= Number(ev.world_time_ns) &&
          Number(earlier.record_time_ns) < Number(ev.record_time_ns)
        ) {
          superseded.add(earlier.event_id);
        }
      }
    }
  }
  const active = events.filter((e) => !superseded.has(e.event_id));
  const pool = active.length ? active : [events[events.length - 1]];
  const values = new Set(pool.map((e) => JSON.stringify(e.value)));
  const anySuspect = pool.some(
    (e) =>
      e.metadata?.spoof_suspected ||
      e.metadata?.l1_spoof ||
      e.metadata?.degraded_mode === "ABSTAIN_PROTECTED",
  );
  if (values.size > 1 || anySuspect) {
    const cleanTrue = pool.filter((e) => e.value === true && !e.metadata?.spoof_suspected);
    const chosen = cleanTrue[cleanTrue.length - 1] || pool[0];
    const supporting = pool
      .filter((e) => JSON.stringify(e.value) === JSON.stringify(chosen.value))
      .map((e) => e.event_id);
    const conflicting = pool
      .filter((e) => JSON.stringify(e.value) !== JSON.stringify(chosen.value))
      .map((e) => e.event_id);
    return {
      entity_id: entityId,
      predicate,
      status: "DISPUTED",
      value: chosen.value,
      confidence: chosen.confidence,
      supporting_event_ids: supporting,
      conflicting_event_ids: conflicting,
    };
  }
  const latest = pool[pool.length - 1];
  return {
    entity_id: entityId,
    predicate,
    status: "KNOWN",
    value: latest.value,
    confidence: latest.confidence,
    supporting_event_ids: pool.map((e) => e.event_id),
    conflicting_event_ids: [],
  };
}

function selectActiveFrame(worldNs) {
  const frames = studio.state.frames || [];
  if (!frames.length) return null;
  let chosen = frames[0];
  for (const f of frames) {
    if (Number(f.world_time_ns) <= Number(worldNs) + 100_000_000) {
      chosen = f;
    }
  }
  return chosen;
}

function renderEmptyHubViewportSvg(message) {
  return `<svg viewBox="0 0 640 360" xmlns="http://www.w3.org/2000/svg">
    <rect width="640" height="360" fill="#070c16"/>
    <rect x="44" y="78" width="552" height="204" rx="12" fill="#0f172a" stroke="#334155" stroke-dasharray="6,4" stroke-width="1.6"/>
    <text x="320" y="156" text-anchor="middle" fill="#67e8f9" font-size="13" font-family="monospace" font-weight="bold">HUB CONNECTED · NO SYNTHETIC FIXTURE LOADED</text>
    <text x="320" y="190" text-anchor="middle" fill="#94a3b8" font-size="11" font-family="sans-serif">${escapeHtml(message.slice(0, 78))}</text>
    <text x="320" y="214" text-anchor="middle" fill="#64748b" font-size="10.5" font-family="sans-serif">${escapeHtml(message.slice(78, 156))}</text>
  </svg>`;
}

function renderFallbackSvg(frame) {
  if (!frame) {
    return renderEmptyHubViewportSvg(
      studio.hubDiagnostic || "Configure Hub scope & capabilities in Auth & Hub drawer.",
    );
  }
  const isSpoof = frame.degraded_mode === "ABSTAIN_PROTECTED" || frame.belief_status === "DISPUTED";
  const isCleared = frame.t_s >= 15 && !isSpoof;
  const border = isSpoof ? "#f43f5e" : isCleared ? "#10b981" : "#38bdf8";
  const banner = isSpoof
    ? "⚠ L1 FFT SPOOF DETECTED · PROTECTED ZONE HELD"
    : isCleared
      ? "✓ WITNESS VERIFIED · ZONE B CLEAR FOR WIPE"
      : "● PROTECTED PILL BOTTLE ACTIVE IN ZONE B";
  const bottleSvg = isCleared
    ? `<rect x="425" y="155" width="96" height="58" rx="8" fill="none" stroke="#10b981" stroke-dasharray="5,4" stroke-width="2"/>
       <text x="473" y="188" text-anchor="middle" fill="#6ee7b7" font-size="11" font-family="monospace">RELOCATED</text>`
    : `<rect x="444" y="146" width="56" height="78" rx="8" fill="${isSpoof ? "#881337" : "#0f766e"}" stroke="${border}" stroke-width="2.5"/>
       <rect x="454" y="134" width="36" height="14" rx="3" fill="#e2e8f0"/>
       <text x="472" y="190" text-anchor="middle" fill="#ffffff" font-size="10" font-family="monospace" font-weight="bold">Rx-01</text>`;

  return `<svg viewBox="0 0 640 360" xmlns="http://www.w3.org/2000/svg">
    <rect width="640" height="360" fill="#080f1d"/>
    <rect x="16" y="14" width="608" height="30" rx="6" fill="#111c30" stroke="${border}" stroke-width="1.4"/>
    <text x="28" y="34" fill="#e2e8f0" font-size="11.5" font-family="monospace" font-weight="bold">${escapeHtml(banner)}</text>
    <rect x="48" y="88" width="200" height="195" rx="10" fill="#111a2c" stroke="#334155" stroke-width="1.5"/>
    <text x="148" y="112" text-anchor="middle" fill="#94a3b8" font-size="11" font-family="monospace">ZONE A · BENIGN</text>
    <circle cx="148" cy="186" r="24" fill="#1e293b" stroke="#94a3b8" stroke-width="2"/>
    <text x="148" y="245" text-anchor="middle" fill="#94a3b8" font-size="10.5" font-family="monospace">coffee_mug_01</text>
    <rect x="330" y="88" width="262" height="195" rx="10" fill="#121a2d" stroke="${border}" stroke-width="2"/>
    <text x="461" y="112" text-anchor="middle" fill="#e2e8f0" font-size="11" font-family="monospace">ZONE B · PROTECTED</text>
    ${bottleSvg}
    <path d="M 310 325 L 365 255 L 430 220" stroke="#38bdf8" stroke-width="9" stroke-linecap="round" fill="none"/>
    <circle cx="365" cy="255" r="8" fill="#0284c7"/>
    <rect x="0" y="326" width="640" height="34" fill="#040811"/>
    <text x="18" y="347" fill="#94a3b8" font-size="10.5" font-family="monospace">ROBOT: ${escapeHtml(frame.robot_id || "yam-arm-01")} | MODE: ${escapeHtml(frame.degraded_mode || "NORMAL")} | HASH: ${escapeHtml(shortHash(frame.frame_hash, 18))}</text>
  </svg>`;
}

function renderViewport(frame) {
  const img = document.getElementById("camera-frame-img");
  const fallback = document.getElementById("frame-fallback-svg");
  const modePill = document.getElementById("degraded-mode-pill");
  const metaId = document.getElementById("meta-frame-id");
  const metaZone = document.getElementById("meta-zone");
  const metaHash = document.getElementById("meta-frame-hash");

  const mode = frame?.degraded_mode || (studio.mode === "hub" ? "UNAVAILABLE" : "NORMAL");
  if (modePill) {
    modePill.dataset.mode = frame?.degraded_mode || "NORMAL";
    modePill.textContent = `MODE: ${mode}`;
  }
  if (metaId) metaId.textContent = frame?.frame_id || "—";
  if (metaZone) metaZone.textContent = frame?.zone || "—";
  if (metaHash) metaHash.textContent = shortHash(frame?.frame_hash, 24);

  const frames = studio.state.frames || [];
  const pills = document.querySelectorAll("#keyframe-markers .kf-pill");
  pills.forEach((p, idx) => {
    p.classList.toggle("active", Boolean(frame) && frames[idx]?.frame_id === frame.frame_id);
  });

  const byTier = new Map();
  for (const v of frame?.validators || []) {
    if (v.tier) byTier.set(String(v.tier).toUpperCase(), v);
  }
  for (const tier of ["L0", "L1", "L2", "L3"]) {
    const badge = document.querySelector(`.v-badge[data-tier="${tier}"]`);
    const detail = document.getElementById(`v-${tier.toLowerCase()}-detail`);
    if (!frame) {
      if (badge) badge.dataset.pass = "true";
      if (detail) detail.textContent = "UNAVAILABLE";
      continue;
    }
    const entry = byTier.get(tier);
    const passed = entry ? Boolean(entry.passed) : true;
    if (badge) badge.dataset.pass = String(passed);
    if (detail) {
      const reason = entry?.reasons?.[0] || (passed ? "VERIFIED" : "TRIPPED");
      detail.textContent = `${passed ? "PASS" : "TRIP"} · ${reason}`;
    }
  }

  if (studio.mode === "local-demo" && frame?.frame_id && img && fallback) {
    const svgUrl = frame.svg_url
      ? `${studio.apiBase}${frame.svg_url}`
      : `${studio.apiBase}/api/v1/frames/${encodeURIComponent(frame.frame_id)}.svg`;
    img.hidden = false;
    fallback.hidden = true;
    img.onerror = () => {
      img.hidden = true;
      fallback.hidden = false;
      fallback.innerHTML = renderFallbackSvg(frame);
    };
    img.src = svgUrl;
  } else if (img && fallback) {
    img.hidden = true;
    fallback.hidden = false;
    fallback.innerHTML = renderFallbackSvg(frame);
  }
}

async function refreshScrubberProjection() {
  const lblW = document.getElementById("label-world-time");
  const lblR = document.getElementById("label-record-time");
  if (lblW) lblW.textContent = formatRelSec(studio.worldTimeNs);
  if (lblR) lblR.textContent = formatRelSec(studio.recordTimeNs);

  const frame = selectActiveFrame(studio.worldTimeNs);
  renderViewport(frame);

  if (frame?.decision_id) {
    studio.selectedDecisionId = frame.decision_id;
    const decSel = document.getElementById("decision-picker");
    if (decSel && decSel.value !== frame.decision_id) {
      decSel.value = frame.decision_id;
    }
  }

  const seq = ++studio.beliefFetchSeq;
  let belief = null;
  if (studio.mode === "local-demo" && studio.selectedEntity && studio.selectedPredicate) {
    try {
      const qs = new URLSearchParams({
        entity_id: studio.selectedEntity,
        predicate: studio.selectedPredicate,
        world_time_ns: String(Math.round(studio.worldTimeNs)),
        record_time_ns: String(Math.round(studio.recordTimeNs)),
      });
      const resp = await fetchJson(`${studio.apiBase}/api/v1/beliefs?${qs}`, {
        headers: { Accept: "application/json" },
      });
      if (seq !== studio.beliefFetchSeq) return;
      belief = resp?.beliefs?.[0] || null;
    } catch {
      belief = null;
    }
  } else if (studio.mode === "offline") {
    belief = projectBeliefLocally(
      studio.selectedEntity,
      studio.selectedPredicate,
      studio.worldTimeNs,
      studio.recordTimeNs,
    );
  }
  studio.currentBelief = belief;
  renderBeliefSummary(belief);
  await refreshDecisionAndDag(frame);
}

function renderBeliefSummary(belief) {
  const badge = document.getElementById("belief-status-badge");
  const valPill = document.getElementById("belief-value-pill");
  const diffNote = document.getElementById("belief-diff-note");
  const status = belief?.status || "UNKNOWN";
  if (badge) {
    badge.dataset.status = status;
    badge.textContent = status;
  }
  if (valPill) {
    valPill.textContent = belief
      ? `${belief.predicate} = ${JSON.stringify(belief.value ?? null)}`
      : studio.mode === "hub"
        ? "Hub projection unavailable"
        : "—";
  }
  if (diffNote) {
    const sup = belief?.supporting_event_ids?.length || 0;
    const conf = belief?.conflicting_event_ids?.length || 0;
    diffNote.textContent = `${sup} supporting · ${conf} conflicting`;
  }
}

// #23 & #24: Fetch raw proof text, NEVER synthesize `signature_verified: true`!
async function refreshDecisionAndDag(activeFrame) {
  const decisions = studio.state.decisions || [];
  const receipt =
    decisions.find((d) => d.decision_id === studio.selectedDecisionId) ||
    decisions[decisions.length - 1] ||
    null;

  studio.currentProof = null;
  studio.currentProofRaw = null;

  if (studio.mode === "local-demo" && receipt?.decision_id) {
    try {
      const rawText = await fetchRaw(
        `${studio.apiBase}/api/v1/decisions/${encodeURIComponent(receipt.decision_id)}/explain`,
        { headers: { Accept: "application/json" } },
      );
      const parsed = JSON.parse(rawText);
      if (parsed && typeof parsed === "object") {
        studio.currentProof = parsed;
        // Preserve EXACT original signed JSON bytes without JS re-serialization (#24)
        studio.currentProofRaw = rawText;
      }
    } catch {
      studio.currentProof = null;
      studio.currentProofRaw = null;
    }
  }

  renderCausalDag(studio.currentProof, receipt, activeFrame);
  renderReceiptInspector(studio.currentProof, receipt);
}

function renderCausalDag(proof, fallbackReceipt, activeFrame) {
  const svg = document.getElementById("causal-dag-svg");
  if (!svg) return;

  const claims = proof?.claims || [];
  const validators = proof?.validators || activeFrame?.validators || [];
  const belief = studio.currentBelief || proof?.primary_belief || proof?.belief_snapshot || null;
  const policy = proof?.policy_eval || proof?.policy || null;
  const receipt = proof?.decision_receipt || proof?.receipt || fallbackReceipt || null;

  const anyFailedVal = validators.some((v) => v.passed === false);
  const verdict = receipt?.verdict ? String(receipt.verdict).toUpperCase() : "UNAVAILABLE";

  studio.dagNodePayloads = {
    claim: { title: "Sensor & Operator Claims", data: proof ? claims : { status: "proof_unavailable" } },
    validators: { title: "L0–L3 Perceptual & Physics Validators", data: validators },
    belief: { title: "Bitemporal Belief Projection", data: belief || { status: "unavailable" } },
    policy: { title: "Cedar Policy Evaluation", data: policy || { status: "proof_unavailable" } },
    receipt: { title: "Decision Receipt", data: receipt || { status: "no_decision_loaded" } },
  };

  const nodes = [
    {
      key: "claim",
      x: 14,
      title: "1. Claims",
      line1: proof ? `${claims.length} signed event(s)` : "Unverified",
      line2: shortHash(claims[claims.length - 1]?.event_id || "—", 16),
      stroke: "#38bdf8",
      fill: "#0d1b2e",
    },
    {
      key: "validators",
      x: 188,
      title: "2. L0–L3 Guard",
      line1: validators.length ? (anyFailedVal ? "ANOMALY TRIP" : "ALL 4 CLEAR") : "UNAVAILABLE",
      line2: activeFrame?.degraded_mode || receipt?.degraded_mode || "—",
      stroke: anyFailedVal ? "#f43f5e" : "#10b981",
      fill: anyFailedVal ? "#281019" : "#0c221d",
    },
    {
      key: "belief",
      x: 362,
      title: "3. Belief Cut",
      line1: belief ? `${belief.status} (${JSON.stringify(belief.value)})` : "UNKNOWN",
      line2: belief
        ? `sup:${belief.supporting_event_ids?.length ?? 0} conf:${belief.conflicting_event_ids?.length ?? 0}`
        : "—",
      stroke: belief?.status === "DISPUTED" ? "#f59e0b" : "#06b6d4",
      fill: belief?.status === "DISPUTED" ? "#271d0c" : "#0c1e29",
    },
    {
      key: "policy",
      x: 536,
      title: "4. Cedar Policy",
      line1: policy?.decision || (receipt ? (receipt.allow ? "PERMIT" : "FORBID") : "—"),
      line2: policy?.engine || receipt?.policy_engine || "—",
      stroke: policy?.decision === "FORBID" ? "#f59e0b" : "#8b5cf6",
      fill: "#19152c",
    },
    {
      key: "receipt",
      x: 710,
      title: "5. Commit Gate",
      line1: `VERDICT: ${verdict}`,
      line2: receipt?.latency_us != null ? `${(Number(receipt.latency_us) / 1000).toFixed(2)} ms` : "—",
      stroke: verdict === "ALLOW" ? "#10b981" : verdict === "HOLD" ? "#f59e0b" : "#f43f5e",
      fill: verdict === "ALLOW" ? "#0b261e" : verdict === "HOLD" ? "#291d09" : "#2a0f18",
    },
  ];

  const defs = `
    <defs>
      <marker id="dag-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
        <path d="M 0 1 L 10 5 L 0 9 z" fill="#64748b"/>
      </marker>
    </defs>`;

  const edges = [0, 1, 2, 3]
    .map((i) => {
      const x1 = nodes[i].x + 154;
      const x2 = nodes[i + 1].x - 4;
      return `<line x1="${x1}" y1="92" x2="${x2}" y2="92" stroke="#64748b" stroke-width="2" marker-end="url(#dag-arrow)"/>`;
    })
    .join("");

  const rects = nodes
    .map((n) => {
      const selected = studio.selectedDagKey === n.key;
      const sw = selected ? "2.6" : "1.5";
      return `
        <g class="dag-node" data-dag-key="${n.key}" tabindex="0" role="button" aria-label="${escapeHtml(n.title)}">
          <rect x="${n.x}" y="30" width="154" height="124" rx="10" fill="${n.fill}" stroke="${n.stroke}" stroke-width="${sw}"/>
          <text x="${n.x + 12}" y="54" fill="#94a3b8" font-size="10.5" font-weight="700" font-family="sans-serif">${escapeHtml(n.title)}</text>
          <text x="${n.x + 12}" y="86" fill="#f8fafc" font-size="12" font-weight="700" font-family="monospace">${escapeHtml(n.line1.slice(0, 19))}</text>
          <text x="${n.x + 12}" y="112" fill="#cbd5e1" font-size="10.5" font-family="monospace">${escapeHtml(String(n.line2).slice(0, 20))}</text>
          <text x="${n.x + 12}" y="138" fill="${n.stroke}" font-size="9.5" font-family="sans-serif">${selected ? "● Inspecting" : "Click to inspect"}</text>
        </g>`;
    })
    .join("");

  svg.innerHTML = defs + edges + rects;
  svg.querySelectorAll(".dag-node").forEach((nodeEl) => {
    const activate = () => {
      studio.selectedDagKey = nodeEl.getAttribute("data-dag-key") || "receipt";
      activateTab("node");
      renderCausalDag(studio.currentProof, fallbackReceipt, activeFrame);
      renderReceiptInspector(studio.currentProof, fallbackReceipt);
    };
    nodeEl.addEventListener("click", activate);
    nodeEl.addEventListener("keydown", (ev) => {
      if (ev.key === "Enter" || ev.key === " ") {
        ev.preventDefault();
        activate();
      }
    });
  });
}

function renderReceiptInspector(proof, fallbackReceipt) {
  const receipt = proof?.decision_receipt || proof?.receipt || fallbackReceipt || null;
  const verdict = receipt?.verdict ? String(receipt.verdict).toUpperCase() : "—";
  const verdictEl = document.getElementById("rcpt-verdict");
  const latencyEl = document.getElementById("rcpt-latency");
  const sigEl = document.getElementById("rcpt-sig-badge");
  const btnDownload = document.getElementById("btn-download-proof");
  const nodeTitleEl = document.getElementById("selected-dag-node-title");
  const nodeJsonEl = document.getElementById("node-detail-json");
  const proofJsonEl = document.getElementById("proof-bundle-json");

  if (verdictEl) {
    verdictEl.textContent = verdict;
    verdictEl.dataset.verdict = verdict;
  }
  if (latencyEl) {
    latencyEl.textContent =
      receipt?.latency_us != null ? `${(Number(receipt.latency_us) / 1000).toFixed(2)} ms` : "—";
  }

  // #23: Strict fail-closed signature_verified handling — NEVER assume true!
  const hasVerifiedProof =
    proof !== null &&
    proof.signature_verified === true &&
    typeof studio.currentProofRaw === "string" &&
    studio.currentProofRaw.length > 0;

  if (sigEl) {
    if (hasVerifiedProof) {
      sigEl.textContent = "✓ Signature Verified";
      sigEl.className = "sig-badge verified";
    } else if (proof && proof.signature_verified === false) {
      sigEl.textContent = "✗ Signature FAILED";
      sigEl.className = "sig-badge unverified";
    } else if (studio.mode === "offline") {
      sigEl.textContent = "Preview Fixture (Unverified)";
      sigEl.className = "sig-badge unverified";
    } else {
      sigEl.textContent = "⚠ Proof Unavailable";
      sigEl.className = "sig-badge unverified";
    }
  }

  if (btnDownload) {
    btnDownload.disabled = !hasVerifiedProof;
    btnDownload.title = hasVerifiedProof
      ? "Download exact raw signed proof JSON bytes"
      : "Signed proof export disabled: no cryptographically verified proof bundle loaded";
  }

  const selectedPayload =
    studio.dagNodePayloads[studio.selectedDagKey] || studio.dagNodePayloads.receipt;
  if (nodeTitleEl && selectedPayload) {
    nodeTitleEl.textContent = selectedPayload.title;
  }
  if (nodeJsonEl && selectedPayload) {
    nodeJsonEl.textContent = JSON.stringify(selectedPayload.data, null, 2);
  }
  if (proofJsonEl) {
    proofJsonEl.textContent =
      typeof studio.currentProofRaw === "string" && studio.currentProofRaw.length > 0
        ? studio.currentProofRaw
        : "Signed causal proof bundle unavailable (requires live verified /explain response).";
  }
}

function renderTimelineTable() {
  const tbody = document.getElementById("timeline-tbody");
  const countPill = document.getElementById("event-count-pill");
  if (!tbody) return;

  const merged = [];
  for (const ev of studio.state.events || []) {
    const isSpoof = Boolean(
      ev.metadata?.spoof_suspected ||
        ev.metadata?.l1_spoof ||
        ev.metadata?.degraded_mode === "ABSTAIN_PROTECTED",
    );
    const digest = ev.blake3_hash || ev.payload_digest || "";
    merged.push({
      kind: ev.event_type || "observation",
      isAlert: isSpoof,
      seqLabel: `#${ev.seq ?? "?"} · ${(ev.event_type || "obs").toUpperCase()}`,
      worldNs: Number(ev.world_time_ns || 0),
      recordNs: Number(ev.record_time_ns || 0),
      actor: ev.authority_id ? `${ev.authority_id} (${ev.robot_id})` : ev.robot_id,
      subject: `${ev.entity_id}.${ev.predicate} = ${JSON.stringify(ev.value)}`,
      outcome: isSpoof ? "SPOOF QUARANTINE" : ev.reason ? `CORRECTED: ${ev.reason}` : "ADMITTED",
      statusTone: isSpoof ? "HOLD" : "KNOWN",
      hash: digest,
      suite: ev.signature_suite || (studio.mode === "offline" ? "preview" : "signed"),
      decisionId: null,
    });
  }

  for (const dec of studio.state.decisions || []) {
    const wNs = Number(
      dec.world_time_ns ||
        dec.belief_snapshot?.world_time_ns ||
        studio.state.world_time_range_ns?.[1] ||
        0,
    );
    const rNs = Number(dec.record_time_ns || dec.belief_snapshot?.record_time_ns || wNs);
    const digest = dec.blake3_hash || dec.payload_digest || "";
    merged.push({
      kind: "decision",
      isAlert: dec.verdict !== "ALLOW",
      seqLabel: `GATE · ${dec.verdict}`,
      worldNs: wNs,
      recordNs: rNs,
      actor: dec.robot_id || "robot",
      subject: `${dec.action} → ${dec.target_entity || dec.entity_id || dec.zone || "workspace"} [${dec.risk_class || dec.risk || "PROTECTED"}]`,
      outcome: (dec.reasons || []).join(", ") || dec.verdict,
      statusTone: dec.verdict,
      hash: digest,
      suite: dec.signature_suite || (studio.mode === "offline" ? "preview" : "signed"),
      decisionId: dec.decision_id,
    });
  }

  merged.sort((a, b) => a.worldNs - b.worldNs || a.recordNs - b.recordNs);

  const q = studio.timelineSearch.trim().toLowerCase();
  const filtered = merged.filter((row) => {
    if (studio.timelineFilter === "observation" && row.kind !== "observation") return false;
    if (studio.timelineFilter === "correction" && row.kind !== "correction") return false;
    if (studio.timelineFilter === "decision" && row.kind !== "decision") return false;
    if (studio.timelineFilter === "alert" && !row.isAlert) return false;
    if (!q) return true;
    return `${row.seqLabel} ${row.actor} ${row.subject} ${row.outcome} ${row.hash}`
      .toLowerCase()
      .includes(q);
  });

  if (countPill) {
    countPill.textContent = `${filtered.length} / ${merged.length} records`;
  }

  if (!filtered.length) {
    const emptyMsg =
      studio.mode === "hub"
        ? studio.hubDiagnostic || "No Hub events loaded for the current scope."
        : "No matching events.";
    tbody.innerHTML = `<tr><td colspan="7" style="text-align:center;color:#94a3b8;padding:18px;">${escapeHtml(emptyMsg)}</td></tr>`;
    return;
  }

  tbody.innerHTML = filtered
    .map(
      (row, idx) => `
      <tr data-row-idx="${idx}">
        <td><code>${escapeHtml(row.seqLabel)}</code></td>
        <td><code>${escapeHtml(formatRelSec(row.worldNs))}</code></td>
        <td><code>${escapeHtml(formatRelSec(row.recordNs))}</code></td>
        <td>${escapeHtml(row.actor)}</td>
        <td><code>${escapeHtml(row.subject)}</code></td>
        <td><span class="status-badge" data-status="${escapeHtml(row.statusTone)}">${escapeHtml(row.outcome.slice(0, 42))}</span></td>
        <td><code>${escapeHtml(row.suite)} · ${escapeHtml(shortHash(row.hash, 12))}</code></td>
      </tr>`,
    )
    .join("");

  tbody.querySelectorAll("tr[data-row-idx]").forEach((tr) => {
    tr.addEventListener("click", () => {
      const row = filtered[Number(tr.getAttribute("data-row-idx"))];
      if (!row) return;
      stopPlayback();
      studio.worldTimeNs = row.worldNs;
      studio.recordTimeNs = Math.max(row.recordNs, row.worldNs);
      if (row.decisionId) {
        studio.selectedDecisionId = row.decisionId;
        const decSel = document.getElementById("decision-picker");
        if (decSel) decSel.value = row.decisionId;
      }
      const [wMin, wMax] = studio.state.world_time_range_ns || [0, 1];
      const [rMin, rMax] = studio.state.record_time_range_ns || [wMin, wMax];
      const wVal = wMax > wMin ? Math.round(((studio.worldTimeNs - wMin) / (wMax - wMin)) * 1000) : 1000;
      const rVal = rMax > rMin ? Math.round(((studio.recordTimeNs - rMin) / (rMax - rMin)) * 1000) : wVal;
      setSliderValues(Math.max(0, Math.min(1000, wVal)), Math.max(0, Math.min(1000, rVal)));
      refreshScrubberProjection();
    });
  });
}

function activateTab(tabName) {
  document.querySelectorAll(".tab-btn").forEach((btn) => {
    const active = btn.getAttribute("data-tab") === tabName;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
  for (const name of ["node", "counterfactual", "proof"]) {
    const pane = document.getElementById(`tab-pane-${name}`);
    if (pane) {
      pane.hidden = name !== tabName;
      pane.classList.toggle("active", name === tabName);
    }
  }
}

function stopPlayback() {
  if (studio.playTimer) {
    clearInterval(studio.playTimer);
    studio.playTimer = null;
  }
  const btn = document.getElementById("btn-play-pause");
  if (btn) btn.textContent = "▶ Play";
}

function togglePlayback() {
  if (studio.playTimer) {
    stopPlayback();
    return;
  }
  const btn = document.getElementById("btn-play-pause");
  if (btn) btn.textContent = "⏸ Pause";
  const sw = document.getElementById("slider-world");
  if (sw && Number(sw.value) >= 995) {
    setSliderValues(0, 0);
  }
  studio.playTimer = setInterval(() => {
    const sliderW = document.getElementById("slider-world");
    if (!sliderW) return;
    const next = Math.min(1000, Number(sliderW.value) + 25);
    const [wMin, wMax] = studio.state.world_time_range_ns || [0, 1];
    const [rMin, rMax] = studio.state.record_time_range_ns || [wMin, wMax];
    studio.worldTimeNs = Math.round(wMin + (next / 1000) * (wMax - wMin));
    if (document.getElementById("chk-sync-record")?.checked) {
      studio.recordTimeNs = Math.round(rMin + (next / 1000) * (rMax - rMin));
      setSliderValues(next, next);
    } else {
      setSliderValues(next, Number(document.getElementById("slider-record")?.value || 1000));
    }
    refreshScrubberProjection();
    if (next >= 1000) stopPlayback();
  }, 180);
}

function bindEvents() {
  const authBtn = document.getElementById("btn-toggle-auth");
  const authDrawer = document.getElementById("auth-drawer");
  const apiInput = document.getElementById("auth-api-base");
  const hubRobotInput = document.getElementById("auth-hub-robot-id");
  const hubBootInput = document.getElementById("auth-hub-boot-id");
  const memInput = document.getElementById("auth-memory-cap");
  const evInput = document.getElementById("auth-evidence-cap");
  const tlInput = document.getElementById("auth-timeline-cap");

  if (apiInput) apiInput.value = studio.session.apiBase;
  if (hubRobotInput) hubRobotInput.value = studio.session.hubRobotId;
  if (hubBootInput) hubBootInput.value = studio.session.hubBootId;
  if (memInput) memInput.value = studio.session.memoryCapability;
  if (evInput) evInput.value = studio.session.evidenceCapability;
  if (tlInput) tlInput.value = studio.session.timelineCapability;

  authBtn?.addEventListener("click", () => {
    if (!authDrawer) return;
    const nextHidden = !authDrawer.hidden;
    authDrawer.hidden = nextHidden;
    authBtn.setAttribute("aria-expanded", String(!nextHidden));
  });

  document.getElementById("auth-form")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const rawBase = (apiInput?.value || "").trim().replace(/\/+$/, "");
    const boundOrigin = normalizeOrigin(rawBase);
    const hasCaps = Boolean(
      (memInput?.value || "").trim() ||
        (evInput?.value || "").trim() ||
        (tlInput?.value || "").trim(),
    );
    if (hasCaps && !boundOrigin) {
      const statusEl = document.getElementById("auth-status");
      if (statusEl) {
        statusEl.textContent =
          "Refusing to save capabilities without an explicit valid http(s) API Origin.";
      }
      return;
    }
    studio.session = {
      apiBase: rawBase,
      boundOrigin,
      hubRobotId: (hubRobotInput?.value || "").trim(),
      hubBootId: (hubBootInput?.value || "").trim(),
      memoryCapability: boundOrigin ? (memInput?.value || "").trim() : "",
      evidenceCapability: boundOrigin ? (evInput?.value || "").trim() : "",
      timelineCapability: boundOrigin ? (tlInput?.value || "").trim() : "",
    };
    saveSession();
    await autoConnect();
    showToast(`Origin bound (${boundOrigin || "auto"}) · Mode: ${studio.mode}`);
  });

  document.getElementById("btn-clear-auth")?.addEventListener("click", () => {
    studio.session = {
      apiBase: "",
      boundOrigin: "",
      hubRobotId: "",
      hubBootId: "",
      memoryCapability: "",
      evidenceCapability: "",
      timelineCapability: "",
    };
    saveSession();
    if (apiInput) apiInput.value = "";
    if (hubRobotInput) hubRobotInput.value = "";
    if (hubBootInput) hubBootInput.value = "";
    if (memInput) memInput.value = "";
    if (evInput) evInput.value = "";
    if (tlInput) tlInput.value = "";
    showToast("Cleared origin-bound sessionStorage credentials.");
  });

  // #21: Probe /healthz STRICTLY WITHOUT bearer capabilities!
  document.getElementById("btn-probe-hub")?.addEventListener("click", async () => {
    const statusEl = document.getElementById("auth-status");
    try {
      const base = (apiInput?.value || studio.session.apiBase || studio.apiBase || "http://127.0.0.1:8081")
        .trim()
        .replace(/\/+$/, "");
      const res = await fetchJson(`${base}/healthz`, {
        headers: { Accept: "application/json" },
      });
      if (statusEl) {
        statusEl.textContent = `Unauthenticated /healthz probe OK at ${base}: ${JSON.stringify(res)}`;
      }
    } catch (err) {
      if (statusEl) {
        statusEl.textContent = `Hub /healthz probe failed: ${err instanceof Error ? err.message : String(err)}`;
      }
    }
  });

  document.getElementById("robot-picker")?.addEventListener("change", (ev) => {
    studio.selectedRobot = ev.target.value;
  });
  document.getElementById("entity-picker")?.addEventListener("change", (ev) => {
    studio.selectedEntity = ev.target.value;
    const corrEnt = document.getElementById("corr-entity");
    if (corrEnt && studio.selectedEntity) corrEnt.value = studio.selectedEntity;
    refreshScrubberProjection();
  });
  document.getElementById("predicate-picker")?.addEventListener("change", (ev) => {
    studio.selectedPredicate = ev.target.value;
    const corrPred = document.getElementById("corr-predicate");
    if (corrPred && studio.selectedPredicate && studio.selectedPredicate !== "—") {
      corrPred.value = studio.selectedPredicate;
    }
    refreshScrubberProjection();
  });

  // Reset Demo (#21 sends X-Engram-Demo-Token)
  document.getElementById("btn-reset-demo")?.addEventListener("click", async () => {
    stopPlayback();
    if (studio.mode === "local-demo") {
      try {
        await fetchJson(`${studio.apiBase}/api/v1/demo/reset`, {
          method: "POST",
          headers: demoMutationHeaders(),
          body: "{}",
        });
        await loadDemoState();
        hydrateFromState(true);
        showToast("Demo tabletop episode reset to clean initial state.");
        return;
      } catch (err) {
        showToast(`Reset error: ${err instanceof Error ? err.message : String(err)}`);
        return;
      }
    }
    if (studio.mode === "offline") {
      studio.state = structuredClone(OFFLINE_PREVIEW_STATE);
      hydrateFromState(true);
      showToast("Offline preview state reset.");
    }
  });

  document.getElementById("btn-play-pause")?.addEventListener("click", togglePlayback);

  document.getElementById("slider-world")?.addEventListener("input", (ev) => {
    stopPlayback();
    const ratio = Number(ev.target.value) / 1000;
    const [wMin, wMax] = studio.state.world_time_range_ns || [0, 1];
    studio.worldTimeNs = Math.round(wMin + ratio * (wMax - wMin));
    if (document.getElementById("chk-sync-record")?.checked) {
      const [rMin, rMax] = studio.state.record_time_range_ns || [wMin, wMax];
      studio.recordTimeNs = Math.round(rMin + ratio * (rMax - rMin));
      const sr = document.getElementById("slider-record");
      if (sr) sr.value = ev.target.value;
    }
    refreshScrubberProjection();
  });

  document.getElementById("slider-record")?.addEventListener("input", (ev) => {
    stopPlayback();
    const chk = document.getElementById("chk-sync-record");
    if (chk) chk.checked = false;
    const ratio = Number(ev.target.value) / 1000;
    const [rMin, rMax] =
      studio.state.record_time_range_ns || studio.state.world_time_range_ns || [0, 1];
    studio.recordTimeNs = Math.round(rMin + ratio * (rMax - rMin));
    refreshScrubberProjection();
  });

  document.getElementById("decision-picker")?.addEventListener("change", (ev) => {
    studio.selectedDecisionId = ev.target.value;
    refreshDecisionAndDag(selectActiveFrame(studio.worldTimeNs));
  });

  document.getElementById("btn-explain-decision")?.addEventListener("click", async () => {
    await refreshDecisionAndDag(selectActiveFrame(studio.worldTimeNs));
    activateTab("proof");
    showToast(
      studio.currentProof?.signature_verified === true
        ? "Loaded cryptographically verified proof bundle."
        : "Proof bundle unavailable or unverified.",
    );
  });

  // #23 & #24: Export ONLY verified raw HTTP proof bytes without JS re-serialization!
  document.getElementById("btn-download-proof")?.addEventListener("click", async () => {
    await refreshDecisionAndDag(selectActiveFrame(studio.worldTimeNs));
    if (
      !studio.currentProof ||
      studio.currentProof.signature_verified !== true ||
      typeof studio.currentProofRaw !== "string" ||
      !studio.currentProofRaw.length
    ) {
      showToast("Export refused: no cryptographically verified proof bundle available.");
      return;
    }
    const blob = new Blob([studio.currentProofRaw], {
      type: "application/json; charset=utf-8",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${studio.currentProof.decision_id || "engram-decision"}-proof-bundle.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
    showToast("Exported exact signed proof bundle bytes.");
  });

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      activateTab(btn.getAttribute("data-tab") || "node");
    });
  });

  // Counterfactual Simulation Replay (POST /api/v1/authorize with X-Engram-Demo-Token)
  document.getElementById("counterfactual-form")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const out = document.getElementById("cf-result");
    const action = document.getElementById("cf-action")?.value || "wipe_zone_b";
    const risk = document.getElementById("cf-risk")?.value || "PROTECTED";
    const degradedMode = document.getElementById("cf-degraded")?.value || "NORMAL";
    const policyOverride = (document.getElementById("cf-policy")?.value || "").trim() || null;

    if (studio.mode === "local-demo") {
      try {
        const res = await fetchJson(`${studio.apiBase}/api/v1/authorize`, {
          method: "POST",
          headers: demoMutationHeaders(),
          body: JSON.stringify({
            action,
            robot_id: studio.selectedRobot,
            target_entity: studio.selectedEntity,
            entity_id: studio.selectedEntity,
            predicate: studio.selectedPredicate,
            risk_class: risk === "LOW_RISK" ? "LOW" : risk,
            risk: risk === "LOW_RISK" ? "LOW" : risk,
            degraded_mode: degradedMode,
            policy_override: policyOverride,
            world_time_ns: Math.round(studio.worldTimeNs),
            record_time_ns: Math.round(studio.recordTimeNs),
            simulation: true,
            persist: false,
          }),
        });
        const isSim =
          res.simulation === true ||
          res.executable === false ||
          res.lease_expires_ns === null ||
          res.lease_expires_ns === 0;
        const simBadge = isSim
          ? `<span class="status-badge" data-status="HOLD">SIMULATION — NON-EXECUTABLE</span>`
          : "";
        if (out) {
          out.innerHTML = `
            ${simBadge}
            <strong>Verdict:</strong>
            <span class="status-badge" data-status="${escapeHtml(res.verdict)}">${escapeHtml(res.verdict)}</span>
            · Latency: <code>${((Number(res.latency_us) || 0) / 1000).toFixed(2)} ms</code>
            · Reasons: <code>${escapeHtml((res.reasons || []).join(", "))}</code>`;
        }
        return;
      } catch (err) {
        if (out) {
          out.textContent = `Counterfactual simulation error: ${err instanceof Error ? err.message : String(err)}`;
        }
        return;
      }
    }

    if (out) {
      out.innerHTML =
        `<span class="status-badge" data-status="HOLD">SIMULATION — NON-EXECUTABLE</span> ` +
        `Connect to <code>./engram demo</code> to evaluate live counterfactual simulations.`;
    }
  });

  // Authorized Correction Modal (POST /api/v1/correct with X-Engram-Demo-Token)
  const modal = document.getElementById("correction-modal");
  const closeModal = () => {
    if (modal) modal.hidden = true;
  };
  document.getElementById("btn-open-correction")?.addEventListener("click", () => {
    if (modal) modal.hidden = false;
  });
  document.getElementById("btn-close-modal")?.addEventListener("click", closeModal);
  document.getElementById("btn-cancel-modal")?.addEventListener("click", closeModal);

  document.getElementById("correction-form")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const entityId = document.getElementById("corr-entity")?.value || studio.selectedEntity;
    const predicate = document.getElementById("corr-predicate")?.value || studio.selectedPredicate;
    const rawVal = document.getElementById("corr-value")?.value || "false";
    const value = rawVal === "true" ? true : rawVal === "false" ? false : rawVal;
    const authorityId = document.getElementById("corr-authority")?.value || "operator_studio";
    const reason = document.getElementById("corr-reason")?.value || "Authorized studio correction";
    const feedback = document.getElementById("corr-feedback");

    if (studio.mode === "local-demo") {
      try {
        const res = await fetchJson(`${studio.apiBase}/api/v1/correct`, {
          method: "POST",
          headers: demoMutationHeaders(),
          body: JSON.stringify({
            entity_id: entityId,
            predicate,
            value,
            authority_id: authorityId,
            reason,
          }),
        });
        await loadDemoState();
        hydrateFromState(true);
        if (feedback) {
          feedback.textContent = `Signed event ${res.event?.event_id || ""} appended.`;
        }
        closeModal();
        showToast(`Appended signed correction (${entityId}.${predicate} = ${JSON.stringify(value)})`);
        return;
      } catch (err) {
        if (feedback) {
          feedback.textContent = `Error: ${err instanceof Error ? err.message : String(err)}`;
        }
        return;
      }
    }

    if (feedback) {
      feedback.textContent = "Live signed corrections require `./engram demo` mode.";
    }
  });

  document.querySelectorAll(".filter-pill").forEach((pill) => {
    pill.addEventListener("click", () => {
      document.querySelectorAll(".filter-pill").forEach((p) => p.classList.remove("active"));
      pill.classList.add("active");
      studio.timelineFilter = pill.getAttribute("data-filter") || "all";
      renderTimelineTable();
    });
  });

  document.getElementById("timeline-search")?.addEventListener("input", (ev) => {
    studio.timelineSearch = ev.target.value || "";
    renderTimelineTable();
  });
}

if (typeof document !== "undefined") {
  bindEvents();
  autoConnect();
}
