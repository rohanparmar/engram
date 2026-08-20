FROM docker.io/otel/opentelemetry-collector-builder:0.159.0@sha256:9a6e1bab23e0e57cd29d344d01ec4ebbb7bb79d3ad34b8040265a38a291eb0ca AS ocb

FROM docker.io/library/golang:1.26.7-alpine3.24@sha256:28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468 AS build
WORKDIR /src
COPY --from=ocb /usr/local/bin/ocb /usr/local/bin/ocb
COPY --chmod=0444 collector.yaml /src/collector.yaml
RUN set -eux; \
    verify_safe_archive() { \
      archive="$1"; \
      tar -tzf "$archive" > /tmp/engram-archive-paths || return 1; \
      awk '{ count = split($0, part, "/"); if (substr($0, 1, 1) == "/" || count < 2 || part[1] == "" || part[1] == "." || part[1] == "..") exit 1; for (position = 2; position <= count; position++) if (part[position] == ".." || part[position] == "." || (part[position] == "" && position < count)) exit 1 } END { if (NR == 0) exit 1 }' /tmp/engram-archive-paths || return 1; \
      tar -tvzf "$archive" > /tmp/engram-archive-types || return 1; \
      awk 'substr($1, 1, 1) != "-" && substr($1, 1, 1) != "d" { exit 1 } END { if (NR == 0) exit 1 }' /tmp/engram-archive-types || return 1; \
    }; \
    wget -O /tmp/collector-release.tar.gz 'https://codeload.github.com/open-telemetry/opentelemetry-collector-releases/tar.gz/f817832365a9a2b829bc7c25feffcf8834585dea'; \
    echo 'f87a7e33ece91c80aabfffd12170ffacbb91589f679651ab884839c9f5d9e112  /tmp/collector-release.tar.gz' | sha256sum -c -; \
    verify_safe_archive /tmp/collector-release.tar.gz; \
    mkdir -p /tmp/collector-release /out; \
    tar -xzf /tmp/collector-release.tar.gz -C /tmp/collector-release --strip-components=1; \
    echo 'c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4  /tmp/collector-release/LICENSE' | sha256sum -c -; \
    echo '8fd3ab37d90fe9a55169932668f8df866219df555f4d7f86d017c348469b5eda  /tmp/collector-release/distributions/otelcol-contrib/manifest.yaml' | sha256sum -c -; \
    wget -O /tmp/obi-source.tar.gz 'https://github.com/open-telemetry/opentelemetry-ebpf-instrumentation/releases/download/v0.10.0/obi-v0.10.0-source-generated.tar.gz'; \
    echo '151ef5d04bff9660743148ff20d5c833222b0b45ab15245a2968a3f7f4366dec  /tmp/obi-source.tar.gz' | sha256sum -c -; \
    verify_safe_archive /tmp/obi-source.tar.gz; \
    mkdir -p /tmp/collector-release/internal/obi-src; \
    tar -xzf /tmp/obi-source.tar.gz -C /tmp/collector-release/internal/obi-src --strip-components=1; \
    cd /tmp/collector-release/distributions/otelcol-contrib; \
    /usr/local/bin/ocb --skip-compilation --config manifest.yaml; \
    cd _build; \
    GOTOOLCHAIN=local go mod edit -require=golang.org/x/mod@v0.40.0; \
    GOTOOLCHAIN=local go mod tidy; \
    GOTOOLCHAIN=local go mod download; \
    GOTOOLCHAIN=local go mod verify; \
    echo 'af647985b25f7167bfe3a0a380eba117a032267696def15a2e9a21f29bc83692  go.mod' | sha256sum -c -; \
    echo 'dd2152fd91626f41158ca6888cd3712b7fd27bf2359a42d31e5effb9f0f2769c  go.sum' | sha256sum -c -; \
    echo '1619f66a683091b94846ad904b5ce88fcff81dfc0f9b16133456446d5ea0cd88  /src/collector.yaml' | sha256sum -c -; \
    install -m 0444 /tmp/collector-release/LICENSE /out/LICENSE; \
    install -D -m 0444 /src/collector.yaml /out/etc/otelcol-contrib/engram-local.yaml
RUN set -eux; \
    cd /tmp/collector-release/distributions/otelcol-contrib/_build; \
    CGO_ENABLED=0 GOMAXPROCS=1 GOTOOLCHAIN=local go build -p=1 -buildvcs=false -trimpath \
      -tags grpcnotrace -ldflags '-s -w' -o /out/otelcol-contrib .; \
    test "$(GOTOOLCHAIN=local go list -m -f '{{.Version}}' golang.org/x/mod)" = 'v0.40.0'; \
    go version -m /out/otelcol-contrib | grep -F 'go1.26.7'; \
    go version -m /out/otelcol-contrib | grep -F 'golang.org/x/mod' | grep -F 'v0.40.0' | grep -F 'h1:hUv+3cXcdRHz08UmSiOob7sadHig73uo5bkXxQ/tvUs='; \
    test "$(/out/otelcol-contrib --version)" = 'otelcol-contrib version 0.159.0'

FROM docker.io/otel/opentelemetry-collector-contrib:0.159.0@sha256:1f2c54a30e713fac6b3ae77a1ec84010c2007e29ced8ec666214fc2f6739c1cc AS upstream

FROM docker.io/library/busybox:1.37.0-uclibc@sha256:8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84 AS health-probe

FROM scratch
ENV OTELCOL_VERSION=0.159.0
LABEL org.opencontainers.image.title="Engram local OpenTelemetry Collector" \
      org.opencontainers.image.description="Official Contrib manifest source build for Engram local Compose" \
      org.opencontainers.image.url="https://opentelemetry.io" \
      org.opencontainers.image.documentation="https://opentelemetry.io/docs/collector" \
      org.opencontainers.image.source="https://github.com/open-telemetry/opentelemetry-collector-releases" \
      org.opencontainers.image.vendor="OpenTelemetry Authors" \
      org.opencontainers.image.licenses="NOASSERTION" \
      org.opencontainers.image.version="0.159.0"
COPY --from=upstream /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=health-probe /bin/busybox /engram/bin/busybox
COPY --from=build /out/otelcol-contrib /otelcol-contrib
COPY --from=build /out/LICENSE /usr/share/licenses/opentelemetry-collector/LICENSE
COPY --from=build /out/etc/otelcol-contrib /etc/otelcol-contrib
EXPOSE 4317 4318 8889 13133
USER 10001:10001
ENTRYPOINT ["/otelcol-contrib"]
CMD ["--config", "/etc/otelcol-contrib/engram-local.yaml"]
