FROM docker.io/library/golang:1.26.7-alpine3.24@sha256:28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468 AS build
WORKDIR /src
RUN set -eux; \
    wget -O /tmp/nats-server.tar.gz 'https://codeload.github.com/nats-io/nats-server/tar.gz/d3bc0453384d00d37991b084263e59af828fa90d'; \
    echo 'f8987be0f99c560e18730651561d36600ce026b7561947670a4653f9815ed06f  /tmp/nats-server.tar.gz' | sha256sum -c -; \
    tar -xzf /tmp/nats-server.tar.gz --strip-components=1; \
    GOTOOLCHAIN=local go mod download; \
    GOTOOLCHAIN=local go mod verify; \
    CGO_ENABLED=0 GOTOOLCHAIN=local go build -buildvcs=false -trimpath \
      -ldflags '-s -w -X github.com/nats-io/nats-server/v2/server.gitCommit=d3bc0453384d00d37991b084263e59af828fa90d -X github.com/nats-io/nats-server/v2/server.serverVersion=v2.14.5' \
      -o /out/nats-server .; \
    test "$(/out/nats-server --version)" = 'nats-server: v2.14.5'; \
    go version -m /out/nats-server | grep -F 'go1.26.7'; \
    install -D -m 0444 LICENSE /out/LICENSE

FROM docker.io/library/nats:2.14.5-alpine@sha256:d4ac35882ac65aff236cd65b9d3fa4d24332c681e1a85f94eedccd3cdd65b1da AS upstream

FROM docker.io/library/alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce
ENV NATS_SERVER=2.14.5
LABEL org.opencontainers.image.title="Engram NATS Server" \
      org.opencontainers.image.description="Source-rebuilt NATS for Engram local Compose" \
      org.opencontainers.image.url="https://nats.io" \
      org.opencontainers.image.documentation="https://docs.nats.io" \
      org.opencontainers.image.source="https://github.com/nats-io/nats-server" \
      org.opencontainers.image.vendor="NATS.io" \
      org.opencontainers.image.licenses="NOASSERTION" \
      org.opencontainers.image.version="2.14.5"
RUN addgroup -S -g 1000 nats \
    && adduser -S -D -H -h /nonexistent -u 1000 -G nats nats \
    && install -d -o root -g root -m 0555 /etc/nats \
    && install -d -o nats -g nats -m 0750 /data
COPY --from=upstream /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=upstream /usr/share/zoneinfo /usr/share/zoneinfo
COPY --from=upstream /usr/local/bin/docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh
COPY --chmod=0444 nats-server.conf /etc/nats/nats-server.conf
COPY --from=build /out/nats-server /usr/local/bin/nats-server
COPY --from=build /out/LICENSE /usr/share/licenses/nats/LICENSE
EXPOSE 4222 8222 6222
USER 1000:1000
ENTRYPOINT ["docker-entrypoint.sh"]
CMD ["nats-server", "--config", "/etc/nats/nats-server.conf"]
