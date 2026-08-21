FROM docker.io/otel/opentelemetry-collector-builder:0.159.0@sha256:9a6e1bab23e0e57cd29d344d01ec4ebbb7bb79d3ad34b8040265a38a291eb0ca AS ocb

FROM docker.io/library/golang:1.26.7-alpine3.24@sha256:28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468 AS build
WORKDIR /src
ENV GOPROXY=https://proxy.golang.org \
    GOSUMDB=sum.golang.org \
    GOTOOLCHAIN=local
COPY --from=ocb /usr/local/bin/ocb /usr/local/bin/ocb
COPY --chmod=0444 builder-config.yaml /src/builder-config.yaml
COPY --chmod=0444 collector.yaml /src/collector.yaml
RUN set -eux; \
    echo 'bb69be7dec2eadf31244368ce6e260588f7f67ceacf227100fd40665af7cd493  /src/builder-config.yaml' | sha256sum -c -; \
    mkdir -p /out/licenses; \
    wget -O /out/licenses/collector-LICENSE 'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector/69c0873044e80fe1f0647a0bc5afec6244bcad76/LICENSE'; \
    echo 'cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30  /out/licenses/collector-LICENSE' | sha256sum -c -; \
    wget -O /out/licenses/contrib-LICENSE 'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector-contrib/1120cc0714bf4d14600105e5673c3b00fe87467a/LICENSE'; \
    echo 'c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4  /out/licenses/contrib-LICENSE' | sha256sum -c -; \
    wget -O /out/licenses/contrib-NOTICE 'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector-contrib/1120cc0714bf4d14600105e5673c3b00fe87467a/NOTICE'; \
    echo '6d7a5113049e69b6068c8304f4b2b67be17ae4a4679e1534539481cdcfda3dd9  /out/licenses/contrib-NOTICE' | sha256sum -c -; \
    /usr/local/bin/ocb --skip-compilation --config /src/builder-config.yaml; \
    cd /src/_build; \
    GOTOOLCHAIN=local go mod edit -require=golang.org/x/mod@v0.40.0; \
    GOTOOLCHAIN=local go mod tidy; \
    GOTOOLCHAIN=local go mod download all; \
    GOTOOLCHAIN=local go mod verify; \
    echo '2d0c87f62bf33853db61ecbb83b0665d6e4c00458d21bf73fb809b46682d279f  go.mod' | sha256sum -c -; \
    echo 'ffaa0d225bc3f7651b6cc0d964406965fa18a6a525f07fd67f2072e8880a7bd7  go.sum' | sha256sum -c -; \
    echo '1619f66a683091b94846ad904b5ce88fcff81dfc0f9b16133456446d5ea0cd88  /src/collector.yaml' | sha256sum -c -; \
    install -D -m 0444 /src/collector.yaml /out/etc/otelcol-contrib/engram-local.yaml
RUN set -eux; \
    cd /src/_build; \
    CGO_ENABLED=0 GOMAXPROCS=1 GOTOOLCHAIN=local go build -p=1 -buildvcs=false -trimpath \
      -tags grpcnotrace -ldflags '-s -w' -o /out/otelcol-contrib .; \
    test "$(GOTOOLCHAIN=local go list -m -f '{{.Version}}' golang.org/x/mod)" = 'v0.40.0'; \
    go version -m /out/otelcol-contrib | grep -F 'go1.26.7'; \
    if go version -m /out/otelcol-contrib | grep -F 'golang.org/x/mod'; then exit 1; fi; \
    test "$(/out/otelcol-contrib --version)" = 'otelcol-contrib version 0.159.0'

FROM docker.io/otel/opentelemetry-collector-contrib:0.159.0@sha256:1f2c54a30e713fac6b3ae77a1ec84010c2007e29ced8ec666214fc2f6739c1cc AS upstream

FROM docker.io/library/busybox:1.37.0-uclibc@sha256:8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84 AS health-probe

FROM scratch
ENV OTELCOL_VERSION=0.159.0
LABEL org.opencontainers.image.title="Engram local OpenTelemetry Collector" \
      org.opencontainers.image.description="Minimal OCB source build for Engram local Compose" \
      org.opencontainers.image.url="https://opentelemetry.io" \
      org.opencontainers.image.documentation="https://opentelemetry.io/docs/collector" \
      org.opencontainers.image.source="https://github.com/generalrobotics/engram" \
      org.opencontainers.image.vendor="Engram Authors" \
      org.opencontainers.image.licenses="NOASSERTION" \
      org.opencontainers.image.version="0.159.0"
COPY --from=upstream /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=health-probe /bin/busybox /engram/bin/busybox
COPY --from=build /out/otelcol-contrib /otelcol-contrib
COPY --from=build /out/licenses /usr/share/licenses/opentelemetry-collector
COPY --from=build /out/etc/otelcol-contrib /etc/otelcol-contrib
EXPOSE 4317 4318 8889 13133
USER 10001:10001
ENTRYPOINT ["/otelcol-contrib"]
CMD ["--config", "/etc/otelcol-contrib/engram-local.yaml"]
