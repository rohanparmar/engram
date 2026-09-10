FROM docker.io/otel/opentelemetry-collector-builder:0.159.0@sha256:9a6e1bab23e0e57cd29d344d01ec4ebbb7bb79d3ad34b8040265a38a291eb0ca AS ocb

FROM docker.io/library/golang:1.26.7-alpine3.24@sha256:28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468 AS build
WORKDIR /src
ENV GOAUTH=off \
    GOENV=off \
    GOINSECURE=none \
    GONOPROXY=none \
    GONOSUMDB=none \
    GOPRIVATE=none \
    GOPROXY=https://proxy.golang.org \
    GOSUMDB=sum.golang.org \
    GOMAXPROCS=1 \
    GOTOOLCHAIN=local \
    GOWORK=off \
    HOME=/tmp
COPY --from=ocb /usr/local/bin/ocb /usr/local/bin/ocb
COPY --chmod=0444 builder-config.yaml /src/builder-config.yaml
COPY --chmod=0444 collector.yaml /src/collector.yaml
COPY --chmod=0555 collect-module-licenses.sh /src/collect-module-licenses.sh
RUN set -eux; \
    echo 'bb69be7dec2eadf31244368ce6e260588f7f67ceacf227100fd40665af7cd493  /src/builder-config.yaml' | sha256sum -c -; \
    echo '77ddfc97b303ef6479b6f8cd00e5d09d7986a9916c1819fa0d0b5667aa897298  /src/collect-module-licenses.sh' | sha256sum -c -; \
    mkdir -p /out/licenses; \
    collector_headers="$(wget --max-redirect=0 -S -O /out/licenses/collector-LICENSE 'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector/69c0873044e80fe1f0647a0bc5afec6244bcad76/LICENSE' 2>&1)"; \
    test "$(printf '%s\n' "$collector_headers" | grep -c '^  HTTP/')" -eq 1; \
    printf '%s\n' "$collector_headers" | grep -Eq '^  HTTP/1\.[01] 200 '; \
    echo 'cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30  /out/licenses/collector-LICENSE' | sha256sum -c -; \
    contrib_license_headers="$(wget --max-redirect=0 -S -O /out/licenses/contrib-LICENSE 'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector-contrib/1120cc0714bf4d14600105e5673c3b00fe87467a/LICENSE' 2>&1)"; \
    test "$(printf '%s\n' "$contrib_license_headers" | grep -c '^  HTTP/')" -eq 1; \
    printf '%s\n' "$contrib_license_headers" | grep -Eq '^  HTTP/1\.[01] 200 '; \
    echo 'c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4  /out/licenses/contrib-LICENSE' | sha256sum -c -; \
    contrib_notice_headers="$(wget --max-redirect=0 -S -O /out/licenses/contrib-NOTICE 'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector-contrib/1120cc0714bf4d14600105e5673c3b00fe87467a/NOTICE' 2>&1)"; \
    test "$(printf '%s\n' "$contrib_notice_headers" | grep -c '^  HTTP/')" -eq 1; \
    printf '%s\n' "$contrib_notice_headers" | grep -Eq '^  HTTP/1\.[01] 200 '; \
    echo '6d7a5113049e69b6068c8304f4b2b67be17ae4a4679e1534539481cdcfda3dd9  /out/licenses/contrib-NOTICE' | sha256sum -c -; \
    /usr/local/bin/ocb --skip-compilation --config /src/builder-config.yaml; \
    cd /src/_build; \
    GOTOOLCHAIN=local go mod edit -require=golang.org/x/mod@v0.40.0; \
    GOTOOLCHAIN=local go mod tidy; \
    GOTOOLCHAIN=local go mod download; \
    GOTOOLCHAIN=local go list -deps -tags grpcnotrace . >/dev/null; \
    GOTOOLCHAIN=local go list -m all >/dev/null; \
    GOTOOLCHAIN=local go mod graph >/dev/null
RUN --network=none set -eux; \
    cd /src/_build; \
    export CGO_ENABLED=0; \
    test "$(GOTOOLCHAIN=local go env GOOS)" = 'linux'; \
    target_arch="$(GOTOOLCHAIN=local go env GOARCH)"; \
    case "$target_arch" in \
      amd64) expected_package_count=1256; expected_package_sha256=cf315aa604c159a1714af04a036a9e7c61846e971669034e16eb2e4ceda89b24; expected_compiled_module_count=240; expected_compiled_module_sha256=5ac146f44e13775da263ffddff63cd2ca97c41de2f00559947b1662506bf53de ;; \
      arm64) expected_package_count=1252; expected_package_sha256=ac1f864cf4619daa52622dc7eabfbe09ac40b6b118b111be0be9010ecb59ed88; expected_compiled_module_count=239; expected_compiled_module_sha256=637f1f34470c4c28f0a408e248f024110f0250c02fc41cb9380792522011bba7 ;; \
      *) echo "unsupported OTel target architecture: $target_arch" >&2; exit 1 ;; \
    esac; \
    GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly GOTOOLCHAIN=local go list -m -f '{{if and (not .Main) .Dir}}{{.Path}}@{{.Version}}{{end}}' all | sed '/^$/d' | LC_ALL=C sort > /tmp/otel-source-modules; \
    test "$(wc -l < /tmp/otel-source-modules)" -eq 399; \
    echo '1d66cc758aa65b64fc533d039d41720dfe178005f9bcfdf5a9c0387b2c7ecc7e  /tmp/otel-source-modules' | sha256sum -c -; \
    GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly GOTOOLCHAIN=local go list -deps -tags grpcnotrace . | LC_ALL=C sort > /tmp/otel-compiled-packages; \
    test "$(wc -l < /tmp/otel-compiled-packages)" -eq "$expected_package_count"; \
    echo "$expected_package_sha256  /tmp/otel-compiled-packages" | sha256sum -c -; \
    GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly GOTOOLCHAIN=local go list -deps -tags grpcnotrace -f '{{with .Module}}{{if not .Main}}{{.Path}}@{{.Version}}{{end}}{{end}}' . | sed '/^$/d' | LC_ALL=C sort -u > /tmp/otel-compiled-modules; \
    test "$(wc -l < /tmp/otel-compiled-modules)" -eq "$expected_compiled_module_count"; \
    echo "$expected_compiled_module_sha256  /tmp/otel-compiled-modules" | sha256sum -c -; \
    GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly GOTOOLCHAIN=local go list -m all > /tmp/otel-resolved-modules; \
    test "$(wc -l < /tmp/otel-resolved-modules)" -eq 485; \
    echo '24a068571094139a140308dc8e212963b4f6826b48e540c713998c32a8f3c649  /tmp/otel-resolved-modules' | sha256sum -c -; \
    GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly GOTOOLCHAIN=local go mod graph | LC_ALL=C sort > /tmp/otel-module-graph; \
    test "$(wc -l < /tmp/otel-module-graph)" -eq 5067; \
    echo '311e578b7de7530e8c6477b2bf412e326c804c44081ef612ae1f0460eb7772f5  /tmp/otel-module-graph' | sha256sum -c -; \
    GOTOOLCHAIN=local go mod verify; \
    GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly GOTOOLCHAIN=local /src/collect-module-licenses.sh /out/licenses/go-modules 399 1d66cc758aa65b64fc533d039d41720dfe178005f9bcfdf5a9c0387b2c7ecc7e 483 35e30f23781cfd34c2ab985323dc8f3432dc84dd02fd8c30b200d308176f5198 25 caa52a5947c08d62f2b5b3ca898476f5cd25fd6686fee832cc8e72226474ce13; \
    echo '2d0c87f62bf33853db61ecbb83b0665d6e4c00458d21bf73fb809b46682d279f  go.mod' | sha256sum -c -; \
    echo '30c8da80c3723ced928d5085ece8e28ea110d83cb199767f9427852456698f2b  go.sum' | sha256sum -c -; \
    echo 'b40cd0711447a68e7dce6c187dc921030d10d56cd473dd334646a6de4ad6d55f  components.go' | sha256sum -c -; \
    echo 'dcfbef3ceb01337b591c2eb5e557487f835fea78eb60db0f2b618a768e56aace  main.go' | sha256sum -c -; \
    echo '0cd81e903710b93f8d16d205678aaeed914f334aaf63a2fda77eae845c7e5bd7  main_others.go' | sha256sum -c -; \
    echo '1e941b0fb681f58969660b0fc85d905f3c15a735e1212a25c76c336b604ade2c  main_windows.go' | sha256sum -c -; \
    echo '1619f66a683091b94846ad904b5ce88fcff81dfc0f9b16133456446d5ea0cd88  /src/collector.yaml' | sha256sum -c -; \
    install -D -m 0444 /src/collector.yaml /out/etc/otelcol-contrib/engram-local.yaml; \
    CGO_ENABLED=0 GOMAXPROCS=1 GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly GOTOOLCHAIN=local go build -p=1 -buildvcs=false -trimpath \
      -tags grpcnotrace -ldflags '-s -w' -o /out/otelcol-contrib .; \
    test "$(GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly GOTOOLCHAIN=local go list -m -f '{{.Version}}' golang.org/x/mod)" = 'v0.40.0'; \
    go version -m /out/otelcol-contrib | grep -F 'go1.26.7'; \
    go version -m /out/otelcol-contrib | awk '$1 == "build" && $2 == "GOOS=linux" { found = 1 } END { exit !found }'; \
    go version -m /out/otelcol-contrib | awk -v target_arch="$target_arch" '$1 == "build" && $2 == "GOARCH=" target_arch { found = 1 } END { exit !found }'; \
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
