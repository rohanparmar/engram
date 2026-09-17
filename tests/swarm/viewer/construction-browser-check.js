async (page) => {
  const expectedTick = "EXPECTED_NATIVE_TICK";
  const expectedBodies = EXPECTED_NATIVE_BODIES;
  await page.waitForFunction(
    (tick) =>
      document.querySelector("#world").dataset.assetState === "verified" &&
      document.querySelector("#world").dataset.poseTick === tick,
    expectedTick,
    { timeout: 15000 },
  );
  const observed = await page.evaluate(() => {
    const gl = document.querySelector("canvas").getContext("webgl2");
    const ext = gl.getExtension("WEBGL_debug_renderer_info");
    return {
      world: { ...document.querySelector("#world").dataset },
      bodies: [...document.querySelectorAll("#pose-list li")].map((li) => ({
        name: li.querySelector("span").textContent,
        position: li.querySelector("code").textContent,
      })),
      mode: document.querySelector("#mode").textContent,
      events: document.querySelector("#events").textContent,
      source: document.querySelector("#provenance").textContent,
      resources: performance
        .getEntriesByType("resource")
        .map((r) =>
          r.name.startsWith("data:") ? r.name.split(",", 1)[0] : r.name,
        ),
      renderer: ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : "unknown",
      webgl: gl.getParameter(gl.VERSION),
      glError: gl.getError(),
      browser: navigator.userAgent,
      viewport: [innerWidth, innerHeight, devicePixelRatio],
    };
  });
  if (
    observed.world.gaussians !== "98684" ||
    observed.world.sceneId !== "construction-worksite-v1" ||
    observed.world.bodyVisuals !== "exact-mjcf" ||
    observed.world.poseTick !== expectedTick ||
    observed.bodies.length !== 49 ||
    observed.bodies.filter((body) => body.name.startsWith("part.")).length !==
      28
  )
    throw new Error("native construction presentation incomplete");
  const actualPositions = new Map(
    observed.bodies.map((b) => [b.name, b.position]),
  );
  if (expectedBodies.some((b) => actualPositions.get(b.name) !== b.position))
    throw new Error("rendered body values differ from original native frame");
  if (
    observed.mode !== "DETERMINISTIC" ||
    !observed.events.includes("RECORDED_NATIVE_PHYSICS_FIXTURE") ||
    !observed.source.includes("AUTHORED") ||
    observed.glError !== 0 ||
    !observed.renderer.includes("Apple M5 Max")
  )
    throw new Error("recorded provenance or real launch GPU missing");
  const origin = page.url().split("/").slice(0, 3).join("/");
  if (
    observed.resources.some(
      (url) =>
        !url.startsWith(`${origin}/`) &&
        !url.startsWith(`blob:${origin}/`) &&
        url !== "data:application/wasm;base64" &&
        url !== "data:application/octet-stream;base64",
    )
  )
    throw new Error("non-local runtime asset");
  const start = JSON.stringify(observed.bodies);
  await page.waitForTimeout(500);
  const later = await page.evaluate(() =>
    [...document.querySelectorAll("#pose-list li")].map((li) => ({
      name: li.querySelector("span").textContent,
      position: li.querySelector("code").textContent,
    })),
  );
  if (JSON.stringify(later) !== start)
    throw new Error("unchanged native snapshot must not animate body poses");
  return { status: "PASS_RECORDED_CONSTRUCTION_BROWSER_ONLY", ...observed };
};
