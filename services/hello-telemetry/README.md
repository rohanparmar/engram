# Private telemetry hello emitter

This one-shot development executable emits the private `hello.*` trace chain,
counter, histogram, and structured logs to the local OpenTelemetry Collector.
It is acceptance instrumentation, not an EMP service or a production API.

With `just dev` running, provide a throwaway 32-byte key as 64 lowercase hex
characters and execute:

```bash
export ENGRAM_TELEMETRY_PSEUDONYM_KEY_HEX=<64-hex-characters>
just telemetry-hello
```

The key is a runtime secret. Do not put it in `.env`, Git, a trace header, a
metric label, or a log. The default endpoint is the localhost OTLP/HTTP port;
the executable accepts another explicit loopback port for isolated test stacks,
but refuses remote hosts, credentials, query strings, and nonstandard ports for
the internal `otel-collector` hostname.
