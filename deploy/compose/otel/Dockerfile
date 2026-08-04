FROM docker.io/library/busybox:1.37.0-uclibc@sha256:8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84 AS health-probe

FROM docker.io/otel/opentelemetry-collector-contrib:0.158.0@sha256:c5918f78992ee73b0d6f0e599423ac5ec52dd5d9726733114d6eca53d5a32ed5

USER 0:0
COPY --from=health-probe /bin/busybox /engram/bin/busybox
USER 10001:10001

LABEL org.opencontainers.image.title="Engram local OpenTelemetry Collector" \
      org.opencontainers.image.description="Digest-locked collector with a local HTTP health probe" \
      org.opencontainers.image.source="https://github.com/generalrobotics/engram" \
      org.opencontainers.image.licenses="NOASSERTION"
