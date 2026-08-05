const STORAGE_KEY = "engram.inspector.apiBase";

export function normalizeApiBase(value) {
  const raw = String(value ?? "").trim();
  if (!raw) throw new Error("API base URL is required.");
  let url;
  try {
    url = new URL(raw);
  } catch {
    throw new Error("API base URL must be a valid URL.");
  }
  if (!new Set(["http:", "https:"]).has(url.protocol)) {
    throw new Error("API base URL must use HTTP or HTTPS.");
  }
  if (url.username || url.password) {
    throw new Error("API base URL must not contain credentials.");
  }
  url.search = "";
  url.hash = "";
  url.pathname = url.pathname.replace(/\/+$/, "");
  return url.href.replace(/\/$/, "");
}

export async function probeHealth(apiBase, fetcher = globalThis.fetch) {
  if (typeof fetcher !== "function") {
    throw new Error("Fetch is unavailable in this browser.");
  }
  const base = normalizeApiBase(apiBase);
  const response = await fetcher(`${base}/healthz`, {
    method: "GET",
    headers: { Accept: "application/json" },
  });
  let body;
  try {
    body = await response.json();
  } catch {
    throw new Error(
      `Health endpoint returned non-JSON data (HTTP ${response.status}).`,
    );
  }
  if (!response.ok) {
    throw new Error(`Health endpoint returned HTTP ${response.status}.`);
  }
  if (body?.status !== "ok") {
    throw new Error("Health endpoint did not return status=ok.");
  }
  return { base, status: body.status };
}

function bindRuntimeProbe(documentRef, storage = globalThis.localStorage) {
  const form = documentRef.querySelector("#runtime-form");
  const input = documentRef.querySelector("#api-base");
  const chip = documentRef.querySelector("#runtime-chip");
  const message = documentRef.querySelector("#runtime-message");
  if (!form || !input || !chip || !message) return;

  try {
    const stored = storage?.getItem(STORAGE_KEY);
    if (stored) input.value = normalizeApiBase(stored);
  } catch {
    // Storage is a convenience only; health probing remains available.
  }

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    chip.textContent = "CHECKING";
    chip.dataset.state = "idle";
    message.textContent = "Probing the loopback health receipt…";
    message.dataset.state = "idle";
    try {
      const result = await probeHealth(input.value);
      input.value = result.base;
      try {
        storage?.setItem(STORAGE_KEY, result.base);
      } catch {
        // A blocked storage write does not change the runtime receipt.
      }
      chip.textContent = "ONLINE";
      chip.dataset.state = "online";
      message.textContent = `Engram replied status=ok at ${result.base}/healthz.`;
      message.dataset.state = "online";
    } catch (error) {
      chip.textContent = "OFFLINE";
      chip.dataset.state = "offline";
      message.textContent =
        error instanceof Error ? error.message : "Health probe failed.";
      message.dataset.state = "offline";
    }
  });
}

if (typeof document !== "undefined") {
  bindRuntimeProbe(document);
}
