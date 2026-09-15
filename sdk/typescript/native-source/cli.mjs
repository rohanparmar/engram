#!/usr/bin/env node
import {
  openNativeIdentityReport,
  openNativeMeasurementReport,
  readNativeSourceEvidence,
  readNativeHumanTeaching,
} from "./client.js";

class CliError extends Error {
  constructor(code) {
    super(code);
    this.code = code;
  }
}

function argumentsForRead(args) {
  const [operation, ...options] = args;
  const evidenceRead = operation === "evidence";
  const teachingRead = operation === "teaching";
  if (
    !["identity", "measurements", "evidence", "teaching"].includes(operation) ||
    options.length !== (evidenceRead ? 8 : teachingRead ? 6 : 4)
  ) {
    throw new CliError("INVALID_ARGUMENTS");
  }
  const allowed = evidenceRead
    ? ["--api", "--import", "--event", "--ordinal"]
    : teachingRead
      ? ["--api", "--import", "--assertion"]
      : ["--api", "--import"];
  const values = new Map();
  for (let index = 0; index < options.length; index += 2) {
    const key = options[index];
    if (!allowed.includes(key) || values.has(key)) {
      throw new CliError("INVALID_ARGUMENTS");
    }
    values.set(key, options[index + 1]);
  }
  const base = values.get("--api");
  const importId = values.get("--import");
  if (
    !base ||
    base.length > 2048 ||
    !/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(
      importId ?? "",
    )
  ) {
    throw new CliError("INVALID_ARGUMENTS");
  }
  let url;
  try {
    url = new URL(base);
  } catch {
    throw new CliError("INVALID_ARGUMENTS");
  }
  if (
    !["http:", "https:"].includes(url.protocol) ||
    !["localhost", "127.0.0.1", "[::1]"].includes(url.hostname) ||
    url.username ||
    url.password ||
    url.search ||
    url.hash ||
    url.pathname !== "/"
  ) {
    throw new CliError("INVALID_ARGUMENTS");
  }
  const eventId = values.get(teachingRead ? "--assertion" : "--event");
  const ordinal = values.get("--ordinal");
  if (
    (evidenceRead || teachingRead) &&
    !/^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(
      eventId ?? "",
    )
  )
    throw new CliError("INVALID_ARGUMENTS");
  if (
    evidenceRead &&
    (!/^(0|[1-9][0-9]{0,2})$/.test(ordinal ?? "") || Number(ordinal) > 255)
  )
    throw new CliError("INVALID_ARGUMENTS");
  return { operation, base: url.origin, importId, eventId, ordinal };
}

async function readCapabilities(evidenceRead) {
  if (process.stdin.isTTY) throw new CliError("INVALID_CAPABILITY_INPUT");
  const chunks = [];
  let size = 0;
  let joined;
  const timer = setTimeout(
    () => process.stdin.destroy(new Error("input deadline")),
    5000,
  );
  try {
    for await (const chunk of process.stdin) {
      size += chunk.length;
      if (size > (evidenceRead ? 516 : 258)) {
        chunk.fill(0);
        throw new CliError("INVALID_CAPABILITY_INPUT");
      }
      chunks.push(chunk);
    }
    joined = Buffer.concat(chunks);
    const input = new TextDecoder("utf-8", { fatal: true }).decode(joined);
    const content = input.replace(/\r?\n$/, "");
    const tokens = evidenceRead ? content.split(/\r?\n/) : [content];
    if (
      tokens.length !== (evidenceRead ? 2 : 1) ||
      tokens.some((token) => !/^[\x21-\x7e]{32,256}$/.test(token))
    )
      throw new CliError("INVALID_CAPABILITY_INPUT");
    if (evidenceRead && input.includes("\r\n") && /(?<!\r)\n/.test(input))
      throw new CliError("INVALID_CAPABILITY_INPUT");
    return tokens;
  } catch {
    throw new CliError("INVALID_CAPABILITY_INPUT");
  } finally {
    clearTimeout(timer);
    process.stdin.destroy();
    for (const chunk of chunks) chunk.fill(0);
    joined?.fill(0);
  }
}

async function main() {
  const { operation, base, importId, eventId, ordinal } = argumentsForRead(
    process.argv.slice(2),
  );
  const [token, evidenceToken] = await readCapabilities(
    operation === "evidence",
  );
  let report;
  try {
    const read =
      operation === "identity"
        ? openNativeIdentityReport
        : openNativeMeasurementReport;
    report =
      operation === "evidence"
        ? await readNativeSourceEvidence(
            base,
            importId,
            eventId,
            ordinal,
            token,
            evidenceToken,
          )
        : operation === "teaching"
          ? await readNativeHumanTeaching(base, importId, eventId, token)
          : await read(base, importId, token);
  } catch {
    // Upstream errors can contain URLs or response bytes. Never print them.
    throw new CliError("READ_UNAVAILABLE");
  }
  await new Promise((resolve, reject) => {
    process.stdout.once("error", reject);
    process.stdout.write(`${JSON.stringify(report)}\n`, (error) =>
      error ? reject(error) : resolve(),
    );
  });
}

try {
  await main();
} catch (error) {
  const code = error instanceof CliError ? error.code : "OUTPUT_UNAVAILABLE";
  process.stderr.write(`${JSON.stringify({ error: { code } })}\n`);
  process.exitCode = 1;
}
