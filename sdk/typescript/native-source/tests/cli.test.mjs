import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { test } from "node:test";

const cli = new URL("../cli.mjs", import.meta.url);
const fixture = await readFile(
  new URL("./fixtures/measurement-response.json", import.meta.url),
  "utf8",
);
assert.equal(
  createHash("sha256").update(fixture).digest("hex"),
  "bb408798ff4b628fd54631bc020726f61cd915d9264ca9cef830e6ef75244eaf",
);
const report = JSON.parse(fixture);
const secret = "synthetic-test-capability-".repeat(3);

function run(args, input = `${secret}\n`, timeoutMs = 8000) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [cli.pathname, ...args], {
      stdio: ["pipe", "pipe", "pipe"],
    });
    let stdout = "",
      stderr = "";
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error("CLI test timed out"));
    }, timeoutMs);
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
    child.stdin.on("error", () => {});
    child.on("close", (code) => {
      clearTimeout(timer);
      resolve({ code, stdout, stderr });
    });
    if (input !== null) child.stdin.end(input);
  });
}

function refusal(result, code) {
  assert.notEqual(result.code, 0);
  assert.equal(result.stdout, "");
  assert.deepEqual(JSON.parse(result.stderr), { error: { code } });
  assert.ok(!result.stderr.includes(secret));
}

test("fresh CLI processes preserve real HTTP bytes and refuse changed authority without cached success", async (t) => {
  let mode = "ok";
  const requests = [];
  const server = createServer((req, res) => {
    requests.push({ url: req.url, headers: req.headers });
    if (mode === "denied") {
      res.writeHead(403);
      res.end(secret);
      return;
    }
    if (mode === "redirect") {
      res.writeHead(302, { location: "/leak" });
      res.end();
      return;
    }
    res.writeHead(200, {
      "content-type": "application/json",
      "cache-control": "no-store",
    });
    if (mode === "oversized") {
      res.end(" ".repeat(1_048_577));
      return;
    }
    if (mode === "invalid") {
      res.end(
        JSON.stringify({
          ...report,
          canonical_observations_available: true,
          secret,
        }),
      );
      return;
    }
    res.end(
      req.url.endsWith("/identity")
        ? JSON.stringify({
            contract_version: "engram.native-identity-explanation/draft-v1",
            import_id: report.import_id,
            checked_at: report.checked_at,
            canonical_observations_available: false,
            identity_checks: [],
          })
        : fixture,
    );
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(
    () =>
      new Promise((resolve) => {
        server.closeAllConnections();
        server.close(resolve);
      }),
  );
  const args = [
    "measurements",
    "--api",
    `http://127.0.0.1:${server.address().port}`,
    "--import",
    report.import_id,
  ];
  for (let i = 0; i < 2; i++) {
    const result = await run(args);
    assert.equal(result.code, 0, result.stderr);
    assert.equal(result.stderr, "");
    assert.deepEqual(JSON.parse(result.stdout), report);
  }
  assert.equal(requests.length, 2);
  for (const request of requests) {
    assert.equal(
      request.url,
      `/v1/homewalk/imports/${report.import_id}/measurements`,
    );
    assert.equal(request.headers["x-engram-memory-capability"], secret);
    assert.ok(!request.url.includes(secret));
  }
  const identity = await run(["identity", ...args.slice(1)]);
  assert.equal(identity.code, 0, identity.stderr);
  assert.deepEqual(JSON.parse(identity.stdout).identity_checks, []);
  for (mode of ["denied", "redirect", "invalid", "oversized"]) {
    const before = requests.length;
    refusal(await run(args), "READ_UNAVAILABLE");
    assert.equal(
      requests.length,
      before + 1,
      "no automatic retries or redirect requests",
    );
  }
});

test("CLI rejects secret arguments, unsafe origins and malformed stdin with fixed typed errors", async () => {
  const valid = [
    "measurements",
    "--api",
    "http://127.0.0.1:1",
    "--import",
    report.import_id,
  ];
  for (const args of [
    [],
    [...valid, "--capability", secret],
    [...valid, "--api", "http://evil.example"],
    [
      "measurements",
      "--api",
      "http://127.0.0.1/?secret",
      "--import",
      report.import_id,
    ],
  ]) {
    refusal(await run(args), "INVALID_ARGUMENTS");
  }
  for (const input of [
    "",
    "short",
    `${secret}\nsecond`,
    "x".repeat(259),
    `${secret}\u0000`,
  ]) {
    refusal(await run(valid, input), "INVALID_CAPABILITY_INPUT");
  }
});

test("CLI has bounded stdin and whole-response deadlines", async (t) => {
  const server = createServer((_req, res) => {
    res.writeHead(200, { "content-type": "application/json" });
    res.write("{"); // A response started, but its body never completes.
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(
    () =>
      new Promise((resolve) => {
        server.closeAllConnections();
        server.close(resolve);
      }),
  );
  const args = [
    "measurements",
    "--api",
    `http://127.0.0.1:${server.address().port}`,
    "--import",
    report.import_id,
  ];
  refusal(await run(args, null), "INVALID_CAPABILITY_INPUT");
  refusal(await run(args, `${secret}\n`, 42000), "READ_UNAVAILABLE");
});

test("identity CLI refuses undeclared fields and malformed exact identities or times", async (t) => {
  const base = {
    contract_version: "engram.native-identity-explanation/draft-v1",
    import_id: report.import_id,
    checked_at: report.checked_at,
    canonical_observations_available: false,
    identity_checks: [],
  };
  let payload = base;
  const server = createServer((_req, res) => {
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify(payload));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  t.after(
    () =>
      new Promise((resolve) => {
        server.closeAllConnections();
        server.close(resolve);
      }),
  );
  const args = [
    "identity",
    "--api",
    `http://127.0.0.1:${server.address().port}`,
    "--import",
    report.import_id,
  ];
  const unavailable = {
    candidate_id: "source-object",
    external_identity_id: "source-identity",
    status: "UNAVAILABLE",
    observed_entity_id: null,
    resolved_entity_id: null,
    hypothesis_id: null,
    review_hypothesis_id: null,
  };
  for (payload of [
    { ...base, private_data: secret },
    { ...base, identity_checks: [{ ...unavailable, private_data: secret }] },
    { ...base, checked_at: { ...base.checked_at, private_data: secret } },
    {
      ...base,
      checked_at: {
        ...base.checked_at,
        seconds: Number(base.checked_at.seconds),
      },
    },
    { ...base, checked_at: { ...base.checked_at, nanos: 1 } },
    { ...base, import_id: ` ${base.import_id} ` },
  ]) {
    refusal(await run(args), "READ_UNAVAILABLE");
  }
});
