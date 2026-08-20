FROM docker.io/library/busybox:1.37.0-uclibc@sha256:8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84 AS health-probe

FROM docker.io/otel/opentelemetry-collector-contrib:0.159.0@sha256:1f2c54a30e713fac6b3ae77a1ec84010c2007e29ced8ec666214fc2f6739c1cc

USER 0:0
COPY --from=health-probe /bin/busybox /engram/bin/busybox
USER 10001:10001

LABEL org.opencontainers.image.title="Engram local OpenTelemetry Collector" \
      org.opencontainers.image.description="Digest-locked collector with a local HTTP health probe" \
      org.opencontainers.image.source="https://github.com/generalrobotics/engram" \
      org.opencontainers.image.licenses="NOASSERTION"
