import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { test } from "node:test";
const cli = new URL("../cli.mjs", import.meta.url);
const importId = "01950000-0000-7000-8000-000000000601";
const eventId = "01950000-0000-7000-8000-000000000602";
const memory = "synthetic-memory-capability-0123456789";
const evidence = "synthetic-native-evidence-capability-0123456789";
const report = {
  contract_version: "engram.native-source-evidence/draft-v1",
  import_id: importId,
  checked_at: {
    seconds: "1700000000",
    nanos: 101,
    rfc3339: "2023-11-14T22:13:20.000000101Z",
  },
  canonical_observations_available: false,
  semantic_media_decoded: false,
  request_sha256: "12".repeat(32),
  source_policy_sha256: "34".repeat(32),
  event_id: eventId,
  event_wire_sha256: "56".repeat(32),
  reference_ordinal: "0",
  evidence_id: importId,
  selector_profile: "mcap-log-time-channel-order-half-open-v0",
  content_sha256: "78".repeat(32),
  file_bytes: "18446744073709551615",
  privacy_class: "SITE_INTERNAL",
  topic: "/camera/left",
  selection: {
    start_time_ns: "9007199254740993",
    end_time_exclusive_ns: null,
    frame_start: null,
    frame_end_exclusive: null,
  },
  messages: [],
};
function run(base, input, extra = []) {
  return new Promise((resolve, reject) => {
    const child = spawn(
      process.execPath,
      [
        cli.pathname,
        "evidence",
        "--api",
        base,
        "--import",
        importId,
        "--event",
        eventId,
        "--ordinal",
        "0",
        ...extra,
      ],
      { stdio: ["pipe", "pipe", "pipe"] },
    );
    let stdout = "",
      stderr = "";
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error("CLI test deadline"));
    }, 8000);
    child.stdout.on("data", (chunk) => {
      stdout += chunk;
    });
    child.stderr.on("data", (chunk) => {
      stderr += chunk;
    });
    child.on("error", (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      resolve({ code, stdout, stderr });
    });
    child.stdin.on("error", () => {});
    if (input !== null) child.stdin.end(input);
  });
}
function denied(result, code) {
  assert.notEqual(result.code, 0);
  assert.equal(result.stdout, "");
  assert.equal(result.stderr, JSON.stringify({ error: { code } }) + "\n");
}
test("fresh evidence CLI reads two credentials from stdin and preserves selector metadata", async (t) => {
  let mode = "ok";
  let calls = 0;
  const server = createServer((req, res) => {
    calls++;
    assert.equal(
      req.url,
      `/v1/homewalk/imports/${importId}/evidence/${eventId}/0`,
    );
    assert.equal(req.headers["x-engram-memory-capability"], memory);
    assert.equal(req.headers["x-engram-evidence-capability"], evidence);
    if (mode === "denied") {
      res.writeHead(403);
      res.end(memory + evidence);
      return;
    }
    const body = structuredClone(report);
    if (mode === "private") body.locator = memory;
    if (mode === "wrong") body.event_id = importId;
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify(body));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(
    () =>
      new Promise((resolve) => {
        server.closeAllConnections();
        server.close(resolve);
      }),
  );
  const base = `http://127.0.0.1:${server.address().port}`;
  for (const input of [
    `${memory}\n${evidence}`,
    `${memory}\n${evidence}\n`,
    `${memory}\r\n${evidence}\r\n`,
  ]) {
    const result = await run(base, input);
    assert.equal(result.code, 0, result.stderr);
    assert.equal(result.stderr, "");
    assert.deepEqual(JSON.parse(result.stdout), report);
  }
  for (mode of ["denied", "private", "wrong"])
    denied(await run(base, `${memory}\n${evidence}`), "READ_UNAVAILABLE");
  assert.equal(calls, 6);
});

test("evidence CLI rejects extra, mixed, padded and incomplete credential input within its own deadline", async () => {
  for (const input of [
    "",
    memory,
    `${memory}\n`,
    ` ${memory}\n${evidence}`,
    `${memory}\n${evidence} `,
    `${memory}\n${evidence}\nthird`,
    `${memory}\n${evidence}\n\n`,
    `${memory}\r\n${evidence}\n`,
    `${memory}\n${evidence}\r\n`,
    `${memory}\r${evidence}`,
    "x".repeat(517),
    Buffer.from([0xff]),
  ]) {
    denied(await run("http://127.0.0.1:1", input), "INVALID_CAPABILITY_INPUT");
  }
  const started = performance.now();
  denied(await run("http://127.0.0.1:1", null), "INVALID_CAPABILITY_INPUT");
  assert.ok(
    performance.now() - started >= 4500,
    "actual dual-capability stdin deadline must run",
  );
  denied(
    await run("http://127.0.0.1:1", `${memory}\n${evidence}`, [
      "--capability",
      evidence,
    ]),
    "INVALID_ARGUMENTS",
  );
});

test("evidence CLI accepts its exact 516-byte input boundary", async (t) => {
  const server = createServer((req, res) => {
    assert.equal(req.headers["x-engram-memory-capability"], "m".repeat(256));
    assert.equal(req.headers["x-engram-evidence-capability"], "e".repeat(256));
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify(report));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(
    () =>
      new Promise((resolve) => {
        server.closeAllConnections();
        server.close(resolve);
      }),
  );
  const result = await run(
    `http://127.0.0.1:${server.address().port}`,
    `${"m".repeat(256)}\r\n${"e".repeat(256)}\r\n`,
  );
  assert.equal(result.code, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), report);
});
