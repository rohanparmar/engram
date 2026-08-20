FROM docker.io/library/golang:1.26.7-alpine3.24@sha256:28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468 AS build
WORKDIR /src
RUN set -eux; \
    wget -O /tmp/temporal.tar.gz 'https://codeload.github.com/temporalio/temporal/tar.gz/19a774302c613da9adc4436ab14278ccdca8e0a5'; \
    echo 'e034c4ff9ef8ae7d4a326bddb9f6793bee6255285cc19f9b58874d8ee21eb3e8  /tmp/temporal.tar.gz' | sha256sum -c -; \
    tar -tzf /tmp/temporal.tar.gz > /tmp/temporal-paths; \
    awk -v root='temporal-19a774302c613da9adc4436ab14278ccdca8e0a5' '{ count = split($0, part, "/"); if (substr($0, 1, 1) == "/" || count < 2 || part[1] != root || $0 ~ /[[:space:]]/ || seen[$0]++) exit 1; for (position = 2; position <= count; position++) if (part[position] == ".." || part[position] == "." || (part[position] == "" && position < count)) exit 1 } END { if (NR != 4040) exit 1 }' /tmp/temporal-paths; \
    tar -tvzf /tmp/temporal.tar.gz > /tmp/temporal-types; \
    awk '{ type = substr($1, 1, 1); if (type != "-" && type != "d" && type != "l") exit 1; if (type == "-") regular_bytes += $3; if (type == "l") symlinks++ } END { if (NR != 4040 || regular_bytes != 32737304 || symlinks != 2) exit 1 }' /tmp/temporal-types; \
    test "$(awk 'substr($1, 1, 1) == "l" { print $6 " -> " $8 }' /tmp/temporal-types)" = "$(printf '%s\n' 'temporal-19a774302c613da9adc4436ab14278ccdca8e0a5/config/development.yaml -> development-sqlite.yaml' 'temporal-19a774302c613da9adc4436ab14278ccdca8e0a5/schema/elasticsearch/visibility/index_template_v7.json -> ./versioned/v14/index_template_v7.json')"; \
    test ! -e /tmp/temporal; \
    mkdir /tmp/temporal; \
    mkdir -p /out/bin /out/licenses; \
    tar -xzf /tmp/temporal.tar.gz -C /tmp/temporal --strip-components=1; \
    cd /tmp/temporal; \
    test "$(readlink config/development.yaml)" = 'development-sqlite.yaml'; \
    test "$(readlink -f config/development.yaml)" = '/tmp/temporal/config/development-sqlite.yaml'; \
    test -f config/development-sqlite.yaml; \
    test "$(readlink schema/elasticsearch/visibility/index_template_v7.json)" = './versioned/v14/index_template_v7.json'; \
    test "$(readlink -f schema/elasticsearch/visibility/index_template_v7.json)" = '/tmp/temporal/schema/elasticsearch/visibility/versioned/v14/index_template_v7.json'; \
    test -f schema/elasticsearch/visibility/versioned/v14/index_template_v7.json; \
    echo '6aab9afd99ceb1dcaf6a0d91386b46baef9bce17ae4006044e0f231e31430b69  LICENSE' | sha256sum -c -; \
    echo '5ecf425f4a0b7ac4ba5919914a669ced33f3f1c46d2fd27eaba455a2c2617864  go.mod' | sha256sum -c -; \
    echo '5278f88a4a32cd24a7b88f2fbe9150936c4fd6ec0a0f8f331842d7cfbc497f0a  go.sum' | sha256sum -c -; \
    GOTOOLCHAIN=local go mod edit -require=golang.org/x/net@v0.56.0 -require=golang.org/x/text@v0.39.0 -require=google.golang.org/grpc@v1.82.1; \
    GOTOOLCHAIN=local go mod tidy; \
    GOTOOLCHAIN=local go mod download; \
    GOTOOLCHAIN=local go mod verify; \
    echo '79be90fbefac4f53f60e20defee3b9b013278b5c8204a7b440aace9d9c5dccab  go.mod' | sha256sum -c -; \
    echo 'bdb4071c3e5e6b3e54d33ac179d2c32056f8abe840286c9468ed4ff6736dbec8  go.sum' | sha256sum -c -; \
    for pair in temporal-cassandra-tool:./cmd/tools/cassandra temporal-sql-tool:./cmd/tools/sql temporal-elasticsearch-tool:./cmd/tools/elasticsearch tdbg:./cmd/tools/tdbg; do name="${pair%%:*}"; package="${pair#*:}"; CGO_ENABLED=0 GOMAXPROCS=2 GOTOOLCHAIN=local go build -p=2 -buildvcs=false -trimpath -ldflags '-s -w' -o "/out/bin/$name" "$package"; done; \
    cp -R schema /out/schema; \
    install -m 0444 LICENSE /out/licenses/temporal-LICENSE; \
    wget -O /tmp/temporal-cli.tar.gz 'https://codeload.github.com/temporalio/cli/tar.gz/1d8f321f3fccdca740d359a8ae5704b5bb35ff01'; \
    echo 'ef18af8e1262e088de881a3c569173f09187f1c631042923e6c201e1f1723bdd  /tmp/temporal-cli.tar.gz' | sha256sum -c -; \
    tar -tzf /tmp/temporal-cli.tar.gz > /tmp/temporal-cli-paths; \
    awk -v root='cli-1d8f321f3fccdca740d359a8ae5704b5bb35ff01' '{ count = split($0, part, "/"); if (substr($0, 1, 1) == "/" || count < 2 || part[1] != root || $0 ~ /[[:space:]]/ || seen[$0]++) exit 1; for (position = 2; position <= count; position++) if (part[position] == ".." || part[position] == "." || (part[position] == "" && position < count)) exit 1 } END { if (NR != 144) exit 1 }' /tmp/temporal-cli-paths; \
    tar -tvzf /tmp/temporal-cli.tar.gz > /tmp/temporal-cli-types; \
    awk '{ type = substr($1, 1, 1); if (type != "-" && type != "d") exit 1; if (type == "-") regular_bytes += $3 } END { if (NR != 144 || regular_bytes != 1619468) exit 1 }' /tmp/temporal-cli-types; \
    test ! -e /tmp/temporal-cli; \
    mkdir /tmp/temporal-cli; \
    tar -xzf /tmp/temporal-cli.tar.gz -C /tmp/temporal-cli --strip-components=1; \
    cd /tmp/temporal-cli; \
    echo '692992f9a78f825b332d03f9b98aeb6cd5823ae884572af02e79f17327aa0612  LICENSE' | sha256sum -c -; \
    echo '62fe172d5ed3a517742028b1dc08e2fd7c8891344f5d3b5db0c7d81ddd15ed11  go.mod' | sha256sum -c -; \
    echo '9d6f79c0701d9060360bd5d624e8e51a98eb01c394bcc7bfa93d8d88727e6d80  go.sum' | sha256sum -c -; \
    GOTOOLCHAIN=local go mod edit -require=golang.org/x/net@v0.56.0 -require=golang.org/x/text@v0.39.0 -require=google.golang.org/grpc@v1.82.1; \
    GOTOOLCHAIN=local go mod tidy; \
    GOTOOLCHAIN=local go mod download; \
    GOTOOLCHAIN=local go mod verify; \
    echo '7798ac728503dc2a230ae373d1808560b279450746cc22ff8a1e4197fda22a11  go.mod' | sha256sum -c -; \
    echo '3a732d998b4b397209eac6f2ef414b20040aebb620c6d27c83ed54e0b1361bc4  go.sum' | sha256sum -c -; \
    CGO_ENABLED=0 GOMAXPROCS=2 GOTOOLCHAIN=local go build -p=2 -buildvcs=false -trimpath -ldflags '-s -w -X github.com/temporalio/cli/internal/temporalcli.Version=1.7.3' -o /out/bin/temporal ./cmd/temporal; \
    test "$(/out/bin/temporal --version)" = 'temporal version 1.7.3 (Server 1.31.2, UI 2.49.1)'; \
    install -m 0444 LICENSE /out/licenses/temporal-cli-LICENSE; \
    for binary in /out/bin/*; do go version -m "$binary" | grep -F 'go1.26.7'; go version -m "$binary" | grep -F 'golang.org/x/net' | grep -F 'v0.56.0' | grep -F 'h1:Rw8j/hFzGvJUZwNBXnAtf5sVDVt+65SK2C7IxCxZt5o='; go version -m "$binary" | grep -F 'golang.org/x/text' | grep -F 'v0.39.0' | grep -F 'h1:UbZz4pLOvn600D6Oh6GGEI6VAmndrEBLv8/6BEXzyus='; go version -m "$binary" | grep -F 'google.golang.org/grpc' | grep -F 'v1.82.1' | grep -F 'h1:NnAxzGRA0677vCa4BUkOAnO5+FfQqVl9iUXeD0IqcGE='; done

FROM docker.io/library/alpine:3.23.5@sha256:fd791d74b68913cbb027c6546007b3f0d3bc45125f797758156952bc2d6daf40
LABEL org.opencontainers.image.title="Engram Temporal Admin Tools" \
      org.opencontainers.image.description="Source-rebuilt Temporal admin tools for Engram local Compose" \
      org.opencontainers.image.url="https://temporal.io" \
      org.opencontainers.image.source="https://github.com/temporalio/temporal" \
      org.opencontainers.image.vendor="Temporal Technologies Inc." \
      org.opencontainers.image.licenses="NOASSERTION" \
      org.opencontainers.image.version="1.31.2"
RUN apk add --no-cache ca-certificates=20260611-r0 tzdata=2026c-r0 zlib=1.3.2-r0 \
    && addgroup -S -g 1000 temporal \
    && adduser -S -D -H -h /nonexistent -u 1000 -G temporal temporal
COPY --from=build /out/bin /usr/local/bin
COPY --from=build /out/schema /etc/temporal/schema
COPY --from=build /out/licenses/temporal-LICENSE /usr/share/licenses/temporal/LICENSE
COPY --from=build /out/licenses/temporal-cli-LICENSE /usr/share/licenses/temporal-cli/LICENSE
USER 1000:1000
CMD ["sh", "-c", "trap exit INT HUP TERM; sleep infinity"]
