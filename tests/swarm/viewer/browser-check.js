async (page) => {
  await page.waitForFunction(
    () => document.querySelector("#world").dataset.assetState === "verified",
    null,
    { timeout: 15000 },
  );
  const before = await page.evaluate(() => ({
    world: { ...document.querySelector("#world").dataset },
    poses: document.querySelector("#pose-list").textContent,
    mode: document.querySelector("#mode").textContent,
    events: document.querySelector("#events").textContent,
    resources: performance.getEntriesByType("resource").map((r) => r.name),
  }));
  if (
    before.world.gaussians !== "98684" ||
    before.world.bodyVisuals !== "exact-mjcf" ||
    before.world.poseTick !== "250" ||
    before.world.poseEpoch !== "1"
  )
    throw new Error("recorded world did not load completely");
  if (
    (await page.locator("#pose-list li").count()) !== 21 ||
    !before.poses.includes("-3.00, -2.00, 0.22 m")
  )
    throw new Error("native body binding missing");
  if (
    before.mode !== "DETERMINISTIC" ||
    !before.events.includes("RECORDED_NATIVE_PHYSICS_FIXTURE")
  )
    throw new Error("fixture provenance missing");
  if (
    before.resources.some(
      (url) =>
        !url.startsWith("http://127.0.0.1:5187/") &&
        !url.startsWith("blob:http://127.0.0.1:5187/"),
    )
  )
    throw new Error("non-local runtime resource");
  await page.getByText("View settings", { exact: true }).click();
  await page.locator("#probes").uncheck();
  await page.locator("#shadows").uncheck();
  await page.locator("#probes").check();
  await page.locator("#shadows").check();
  await page.getByText("View settings", { exact: true }).click();
  const graphics = await page.evaluate(() => {
    const gl = document.querySelector("canvas").getContext("webgl2");
    const ext = gl.getExtension("WEBGL_debug_renderer_info");
    return {
      renderer: gl.getParameter(ext.UNMASKED_RENDERER_WEBGL),
      version: gl.getParameter(gl.VERSION),
      error: gl.getError(),
      userAgent: navigator.userAgent,
    };
  });
  if (graphics.error !== 0 || !graphics.renderer.includes("Apple M5 Max"))
    throw new Error("target real GPU check failed");
  return {
    status: "PASS_RECORDED_BROWSER_ONLY",
    before,
    graphics,
    probesAndShadows: "toggled without GL error",
  };
};
