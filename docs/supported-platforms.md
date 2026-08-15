# Supported development platforms

Engram's core development toolchain is versioned once and resolved for four
host targets. A platform is only promoted beyond the status below after its
bootstrap and root gates run on that architecture.

| Host | Architecture | Status | Runtime boundary |
|---|---|---|---|
| glibc Linux | x86_64 | Supported | CI uses Ubuntu 24.04; Ubuntu 26.04 is the canonical ROS host. |
| glibc Linux | arm64 | Supported | Locked binaries exist; Ubuntu 26.04 is the canonical ROS host. |
| macOS | x86_64 | Supported for core work | Run ROS Lyrical in the Linux environment. |
| macOS | arm64 | Supported for core work | Run ROS Lyrical in the Linux environment. |
| Windows | any | Unsupported | Use a supported Linux environment. |

Alpine and other musl-based Linux distributions are not supported by this lock;
the Node and managed Python entries resolve GNU/glibc artifacts. Linux arm64 is
locked and its devcontainer image builds, but native root-gate CI remains a
required M0-006 backfill before the milestone can claim full arm64 validation.

`mise.lock` records resolution metadata for the four supported host targets.
`versions.lock` is the cross-language authority for exact versions, bootstrap
checksums, package integrity, source URLs, and multi-architecture container
digests. Native manifests duplicate only the pin they own; the conformance test
fails if a duplicate differs.

## Bootstrap and devcontainer

Run `./scripts/bootstrap.sh` on a first checkout, or `just bootstrap` when a
compatible `just` executable is already available. The bootstrap needs Git and
either Docker or curl, stores mise and all managed tools under the ignored
repository `.cache/mise/<platform>/` directory, checks the mise asset SHA-256
before executing it, and runs lock and version validation. Platform-specific
roots prevent bind-mounted macOS tools from being mistaken for Linux tools in
the devcontainer. Bootstrap does not use Homebrew, `sudo`, a
global npm prefix, or shell-profile edits.

The devcontainer starts from the exact multi-architecture mise image recorded
in `versions.lock`; it already supplies Git and the bootstrap transport. The
container is a core-language environment, not a ROS binary environment.

## ROS and Python boundary

ROS 2 Lyrical's canonical binary platform is Ubuntu 26.04 on amd64 and arm64.
That operating-system base is recorded by index and per-architecture digest in
`versions.lock`. ROS and `rclpy` use Ubuntu's system Python 3.14. Engram's model,
validation, benchmark, and SDK workspace uses the isolated mise/uv Python
3.12.13 runtime. Never merge those site-packages or install ROS Python packages
into `.venv`; adapter tasks must exercise the boundary explicitly.

The M3-008 build boundary uses the Docker Official Image
`ros:lyrical-ros-base-resolute`, also locked by OCI index plus amd64 and arm64
manifest digests in `versions.lock`. The mutable tag is provenance only; builds
must use the digest-qualified reference. On 2026-08-15 the locked arm64 image
started locally and reported `ROS_DISTRO=lyrical`; this proves the image/runtime
selection only, not adapter behavior, hardware support, or amd64 execution.

The current devcontainer does not claim ROS readiness. The ROS adapter and
deployment tasks must consume the locked Ubuntu base, install OS packages from
an immutable snapshot or a published image digest, and record native or clearly
identified emulated evidence for both architectures.

## Updating a pin

1. Change the reviewed value and source in `versions.lock`.
2. Update every native manifest containing the same pin.
3. Refresh `mise.lock` for all four supported host targets.
4. Regenerate only the dependency lockfiles affected by manifest changes.
5. Run `just bootstrap`, `just lint`, `just test`, and
   `just container-digest-check-remote`.
6. Record compatibility evidence, rejected alternatives, architecture coverage,
   and rollback guidance in the task report and engineering ledger.

Do not follow a floating tool channel, container tag, package-manager alias, or
unpinned Buf plugin. M0-004 owns language generator/plugin selection; the
intentional empty plugin list in `buf.gen.yaml` makes that deferral explicit.
