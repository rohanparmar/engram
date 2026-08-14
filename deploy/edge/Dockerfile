FROM docker.io/library/busybox:1.37.0-uclibc@sha256:8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84 AS verifier

ARG ENGRAMD_BINARY=target/x86_64-unknown-linux-musl/release/engramd

COPY --chmod=0555 ${ENGRAMD_BINARY} /engram/bin/engramd

RUN output="$(/engram/bin/engramd --ledger-path relative.sqlite3 --health-bind 0.0.0.0:8088 --json 2>&1)"; status=$?; \
    test "${status}" -eq 1 && \
    test "${output}" = '{"schema_version":1,"event":"engramd_failed","code":"INVALID_CONFIG"}'

FROM scratch

LABEL org.opencontainers.image.title="engramd" \
      org.opencontainers.image.description="Robot-local Engram edge daemon" \
      org.opencontainers.image.source="https://github.com/generalrobotics/engram" \
      org.opencontainers.image.licenses="Apache-2.0"

COPY --from=verifier --chown=65532:65532 --chmod=0555 /engram/bin/engramd /usr/local/bin/engramd

USER 65532:65532
STOPSIGNAL SIGTERM

HEALTHCHECK --interval=10s --timeout=3s --start-period=2s --retries=3 \
  CMD ["/usr/local/bin/engramd", "--check-ready", "127.0.0.1:8088", "--json"]

ENTRYPOINT ["/usr/local/bin/engramd"]
CMD ["--ledger-path", "/var/lib/engram/edge-ledger.sqlite3", "--health-bind", "127.0.0.1:8088", "--json"]
