import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { normalizeApiBase, probeHealth } from "../app.js";

test("product overview normalizes and probes the exact health receipt", async () => {
  assert.equal(
    normalizeApiBase(" http://127.0.0.1:8081///?ignored=1#x "),
    "http://127.0.0.1:8081",
  );
  assert.throws(() => normalizeApiBase("file:///tmp/engram"), /HTTP or HTTPS/);
  assert.throws(
    () => normalizeApiBase("http://user:secret@127.0.0.1:8081"),
    /credentials/,
  );

  const requests = [];
  const receipt = await probeHealth(
    "http://127.0.0.1:8081/",
    async (url, options) => {
      requests.push({ url, options });
      return {
        ok: true,
        status: 200,
        async json() {
          return { status: "ok" };
        },
      };
    },
  );
  assert.deepEqual(receipt, { base: "http://127.0.0.1:8081", status: "ok" });
  assert.deepEqual(requests, [
    {
      url: "http://127.0.0.1:8081/healthz",
      options: { method: "GET", headers: { Accept: "application/json" } },
    },
  ]);
});

test("product overview rejects malformed and unhealthy receipts", async () => {
  await assert.rejects(
    probeHealth("http://127.0.0.1:8081", async () => ({
      ok: true,
      status: 200,
      async json() {
        return { status: "starting" };
      },
    })),
    /status=ok/,
  );
  await assert.rejects(
    probeHealth("http://127.0.0.1:8081", async () => ({
      ok: false,
      status: 503,
      async json() {
        return { error: "unavailable" };
      },
    })),
    /HTTP 503/,
  );
});

test("product overview links the bounded sync Inspector without claiming fleet control", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  assert.match(html, /href="\.\/app\/sync\/"/);
  assert.match(html, /HUB SYNCHRONIZATION/);
  assert.match(html, /BOUNDED READ/);
  assert.match(html, /Connectivity[\s\S]*Unknown/);
  assert.match(html, /Controls[\s\S]*Unavailable/);
});
