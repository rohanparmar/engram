FROM docker.io/library/golang:1.26.7-alpine3.24@sha256:28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468 AS source
WORKDIR /src
RUN set -eux; \
    wget -O /tmp/grafana.tar.gz 'https://codeload.github.com/grafana/grafana/tar.gz/afdab62868c728d60df3f87657e68c8ed6dbb926'; \
    echo '59b0200efb84a58af857aa252cebeb696ca725c503bae0384c20759cb951035e  /tmp/grafana.tar.gz' | sha256sum -c -; \
    tar -tzf /tmp/grafana.tar.gz > /tmp/grafana-paths; \
    awk -v root='grafana-afdab62868c728d60df3f87657e68c8ed6dbb926' '{ count = split($0, part, "/"); if (substr($0, 1, 1) == "/" || count < 2 || part[1] != root || seen[$0]++) exit 1; for (position = 2; position <= count; position++) if (part[position] == ".." || part[position] == "." || (part[position] == "" && position < count)) exit 1 } END { if (NR != 26405) exit 1 }' /tmp/grafana-paths; \
    tar -tvzf /tmp/grafana.tar.gz > /tmp/grafana-types; \
    awk '{ type = substr($1, 1, 1); if (type != "-" && type != "d" && type != "l") exit 1; if (type == "-") regular_bytes += $3; if (type == "l") symlinks++ } END { if (NR != 26405 || regular_bytes != 192229208 || symlinks != 7) exit 1 }' /tmp/grafana-types; \
    test "$(awk 'substr($1, 1, 1) == "l" { print $6 " -> " $8 }' /tmp/grafana-types)" = "$(printf '%s\n' \
      'grafana-afdab62868c728d60df3f87657e68c8ed6dbb926/pkg/plugins/manager/testdata/includes-symlinks/extra -> dashboards/extra' \
      'grafana-afdab62868c728d60df3f87657e68c8ed6dbb926/pkg/plugins/manager/testdata/includes-symlinks/symlink_to_txt -> text.txt' \
      'grafana-afdab62868c728d60df3f87657e68c8ed6dbb926/pkg/plugins/manager/testdata/symbolic-plugin-dirs/plugin -> ../includes-symlinks' \
      'grafana-afdab62868c728d60df3f87657e68c8ed6dbb926/pkg/services/provisioning/dashboards/testdata/test-dashboards/symlink -> containing-id/' \
      'grafana-afdab62868c728d60df3f87657e68c8ed6dbb926/pkg/tests/apis/provisioning/testdata/all-panels.json -> ../../../../../devenv/dev-dashboards/all-panels.json' \
      'grafana-afdab62868c728d60df3f87657e68c8ed6dbb926/pkg/tests/apis/provisioning/testdata/text-options.json -> ../../../../../devenv/dev-dashboards/panel-text/text-options.json' \
      'grafana-afdab62868c728d60df3f87657e68c8ed6dbb926/pkg/tests/apis/provisioning/testdata/timeline-demo.json -> ../../../../../devenv/dev-dashboards/panel-timeline/timeline-demo.json')"; \
    tar -xzf /tmp/grafana.tar.gz --strip-components=1; \
    echo '0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0  LICENSE' | sha256sum -c -; \
    echo '26c2be4f150d276dd179fc2b67d936409868795924b81df39c45b8dd89ec43a1  LICENSING.md' | sha256sum -c -; \
    echo '78cf8b70fbfde43dbc26e91f9b9039b52afcbc5ca0b5b3dcdfb226d275849ee4  NOTICE.md' | sha256sum -c -; \
    echo 'b669e1d9117852ee7326a58efd1b374008611ab2bb5dca44f647e13926cf0053  go.mod' | sha256sum -c -; \
    echo '6b0ccec1509f39bff8ed87b7e3a8189f195a33e1bab9732fdb85d9216b788c13  go.sum' | sha256sum -c -; \
    echo '9866e69a60551cafd0815b4cdbeffde88f5c0b4dfe944ad54b29c695a2f65146  go.work' | sha256sum -c -; \
    echo '0519186c572010eae745d062ec1a00fb993bd8ac6108e4053c647cbe0bfb640b  go.work.sum' | sha256sum -c -; \
    echo 'b0add0dfe62158b7ed39ce8584c98de0f75fae299668fe3dc4b4c095fb4ec5ef  package.json' | sha256sum -c -; \
    echo '13cf30424845e28122d4eca6315f87fcc2d307dbc0e182a44ee628b3f51fcb19  yarn.lock' | sha256sum -c -; \
    echo 'd7e9bb2f44b949ffdd9a26ba1e828cfcd6b11693fa721f9c831eb546b3821606  .yarnrc.yml' | sha256sum -c -; \
    echo '31cb07af197fac43b14bf97a8a03a7010dda364ec8d8b78b0d3d437fdf41a072  .yarn/releases/yarn-4.15.0.cjs' | sha256sum -c -; \
    echo '561c88cf127457a9a8c8a7d0fa8c30b9950c703e1ff63e75247b5cd7126fc93f  conf/sample.ini' | sha256sum -c -; \
    echo '87ff9943d0bcfd691b29783a5f8263f8833b612ff77664539f269f1719875aed  scripts/webpack/webpack.prod.ts' | sha256sum -c -

FROM source AS go-build
RUN set -eux; \
    GOTOOLCHAIN=local go mod download; \
    GOTOOLCHAIN=local go mod verify; \
    test "$(GOWORK=go.work GOTOOLCHAIN=local go mod graph | LC_ALL=C sort | sha256sum | awk '{print $1}')" = '54ac7bfaf8c5ed7d05cb6008b0d440c3160d05d0907b644478dc16c8c10cdd03'; \
    test "$(GOWORK=go.work GOTOOLCHAIN=local go mod graph | wc -l | tr -d ' ')" = '38589'; \
    CGO_ENABLED=0 GOMAXPROCS=2 GOTOOLCHAIN=local go build -p=2 -buildvcs=false -trimpath -tags oss \
      -ldflags '-s -w -X main.version=13.1.4 -X main.commit=afdab62868c728d60df3f87657e68c8ed6dbb926 -X main.buildBranch=v13.1.x -X main.buildstamp=1786721587' \
      -o /out/grafana ./pkg/cmd/grafana; \
    test "$(/out/grafana -v)" = 'grafana version 13.1.4'; \
    go version -m /out/grafana | grep -F 'go1.26.7'; \
    go version -m /out/grafana | grep -F 'github.com/grafana/tempo' | grep -F 'v1.5.1-0.20260427112133-525d1bab07e0'

FROM docker.io/library/node:24.19.0-alpine3.23@sha256:244cc2b53f46f9e876304391d17682b0ddae9ac33491f4857e25e35a36ba7995 AS js-build
ENV NODE_OPTIONS=--max_old_space_size=5000 \
    NO_SOURCEMAP=1
WORKDIR /src
RUN apk add --no-cache build-base=0.5-r3 make=4.4.1-r3 python3=3.12.14-r0
COPY --from=source /src /src
RUN set -eux; \
    test "$(node --version)" = 'v24.19.0'; \
    test "$(node .yarn/releases/yarn-4.15.0.cjs --version)" = '4.15.0'; \
    sed -i 's/new CssMinimizerPlugin()/new CssMinimizerPlugin({ parallel: false })/' scripts/webpack/webpack.prod.ts; \
    echo '7c59bf6d10c5ddf3888bfb18fbeab7f9c800d52d85b8b150302c5476f6f39313  scripts/webpack/webpack.prod.ts' | sha256sum -c -; \
    test "$(awk '/^[^ #].*:$/{ count++ } END { print count }' yarn.lock)" = '3127'; \
    test "$(grep -c '^  checksum: ' yarn.lock)" = '2891'; \
    node .yarn/releases/yarn-4.15.0.cjs install --immutable; \
    node .yarn/releases/yarn-4.15.0.cjs build; \
    test -s manifest.json; \
    test -s manifest-react19.json; \
    test -s public/build/assets-manifest.json; \
    test -s public/build/assets-manifest-react19.json; \
    test -z "$(find public/build -type f -name '*.map' -print -quit)"

FROM docker.io/library/alpine:3.23.5@sha256:fd791d74b68913cbb027c6546007b3f0d3bc45125f797758156952bc2d6daf40
ENV PATH=/usr/share/grafana/bin:$PATH \
    GF_PATHS_CONFIG=/etc/grafana/grafana.ini \
    GF_PATHS_DATA=/var/lib/grafana \
    GF_PATHS_HOME=/usr/share/grafana \
    GF_PATHS_LOGS=/var/log/grafana \
    GF_PATHS_PLUGINS=/var/lib/grafana/plugins \
    GF_PATHS_PROVISIONING=/etc/grafana/provisioning
LABEL org.opencontainers.image.title="Engram Grafana" \
      org.opencontainers.image.description="Source-rebuilt bundled-plugin-free Grafana for Engram local Compose" \
      org.opencontainers.image.url="https://grafana.com/oss/grafana" \
      org.opencontainers.image.documentation="https://grafana.com/docs/grafana/latest/" \
      org.opencontainers.image.source="https://github.com/grafana/grafana" \
      org.opencontainers.image.vendor="Grafana Labs" \
      org.opencontainers.image.licenses="NOASSERTION" \
      org.opencontainers.image.version="13.1.4"
RUN apk add --no-cache ca-certificates=20260611-r0 tzdata=2026c-r0 \
    && adduser -S -D -H -h /usr/share/grafana -u 472 -G root grafana \
    && install -d -o root -g root -m 0555 /usr/share/grafana /usr/share/grafana/bin \
    && install -d -o root -g root -m 0555 /usr/share/grafana/data/plugins-bundled \
    && install -d -o root -g root -m 0555 /etc/grafana /etc/grafana/provisioning \
    && install -d -o grafana -g root -m 0750 /var/lib/grafana /var/lib/grafana/plugins /var/log/grafana
COPY --from=go-build /out/grafana /usr/share/grafana/bin/grafana
COPY --from=source /src/conf /usr/share/grafana/conf
COPY --from=js-build /src/public /usr/share/grafana/public
COPY --from=source /src/conf/sample.ini /etc/grafana/grafana.ini
COPY --from=source /src/LICENSE /usr/share/licenses/grafana/LICENSE
COPY --from=source /src/LICENSING.md /usr/share/licenses/grafana/LICENSING.md
COPY --from=source /src/NOTICE.md /usr/share/licenses/grafana/NOTICE.md
WORKDIR /usr/share/grafana
EXPOSE 3000
USER 472:0
ENTRYPOINT ["/usr/share/grafana/bin/grafana"]
CMD ["server", "--homepath=/usr/share/grafana", "--config=/etc/grafana/grafana.ini"]
