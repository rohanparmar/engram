# engramd deployment

The systemd unit and OCI build are deployment candidates for running `engramd`
without a Hub. Both provide an absolute SQLite ledger path, bind health only to
loopback, and deliver `SIGTERM` for the daemon's durable shutdown path.

## systemd

Install `engramd.service` at `/etc/systemd/system/engramd.service` and a static
Linux `engramd` binary at `/usr/local/bin/engramd`. `DynamicUser` keeps the
process non-root; `StateDirectory=engram` creates the only writable persistent
directory under the otherwise read-only host filesystem view.

The unit denies non-loopback IP traffic. A later sync task must replace that
deny rule with the narrow approved Hub destination before enabling sync.

## OCI

The final scratch image deliberately accepts only a prebuilt static Linux
binary:

```sh
cargo build --locked --release --target x86_64-unknown-linux-musl \
  --package engram-edge --bin engramd
docker build --file deploy/edge/Dockerfile \
  --platform linux/amd64 \
  --tag engramd:m3-002-candidate .
```

For another static target, pass its repository-relative binary path as
`--build-arg ENGRAMD_BINARY=...` and select its matching `--platform`. Before
the scratch copy, the build executes the supplied binary on that target
platform in a repository-pinned multi-arch BusyBox stage. It requires exit
code `1` and the exact redacted
`INVALID_CONFIG` JSON receipt for a deliberately invalid invocation. A wrong
architecture, missing dynamic loader, or incompatible command contract fails
the image build.

The final `scratch` stage is Docker's empty sentinel rather than a mutable
registry image. Publish the resulting image and deploy its immutable digest,
never the candidate tag:

```sh
docker tag engramd:m3-002-candidate registry.example/engramd:m3-002-candidate
docker push registry.example/engramd:m3-002-candidate
docker buildx imagetools inspect registry.example/engramd:m3-002-candidate
sudo install -d -o 65532 -g 65532 -m 0750 /var/lib/engram
docker run --detach --name engramd --network none --read-only \
  --user 65532:65532 --cap-drop ALL \
  --security-opt no-new-privileges=true \
  --mount type=bind,src=/var/lib/engram,dst=/var/lib/engram \
  registry.example/engramd@sha256:<published-digest>
docker exec engramd /usr/local/bin/engramd \
  --check-ready 127.0.0.1:8088 --json
```

The explicit state mount is required; Docker does not correct its host
ownership. Health remains container-local on `127.0.0.1:8088`; it is not a
remotely exposed admin interface. The image `HEALTHCHECK` uses the same bounded
readiness command and fails closed unless `/ready` reports `OFFLINE_READY`, a
ready ledger, and a disconnected Hub.
