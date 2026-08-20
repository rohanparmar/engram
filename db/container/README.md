# Database container provenance

`Dockerfile` is an Engram-owned, minimal extension of the exact Docker Official
PostgreSQL 18.4 Trixie image. M0-007 builds it for tests; it does not publish an
image.

## Locked inputs

| Input | Exact value |
|---|---|
| PostgreSQL base index | `docker.io/library/postgres:18.4-trixie@sha256:3a82e1f56c8f0f5616a11103ac3d47e632c3938698946a7ad26da0df1334744a` |
| Linux amd64 base child | `sha256:d93de42662696f278fb34354b06fdaa90ad7ca3106d6f72fbd01d16da006d2cf` |
| Linux arm64 base child | `sha256:f1dd3522a7fde8bf8e505f42583ecdc00b4967a4b94d32ba1f890d118fe17335` |
| PostgreSQL | `18.4` / upstream `REL_18_4` revision `f5cc81719e6da4cbdb1f797c48b693e91018153a` |
| PostGIS | `postgresql-18-postgis-3=3.6.4+dfsg-2.pgdg13+1` and scripts at the same version; upstream revision `e174f9c3c7576f6a4eba6f98f5f7cf0f13cfeb3a` |
| pgvector | `postgresql-18-pgvector=0.8.6-1.pgdg13+1`; upstream revision `8ee86c96f0fd72390f890aa8a336fda6d3ab4c6c` |
| Debian `util-linux` security set | All nine installed binary packages pinned to fixed source release `2.41.5-0+deb13u1`; `login` retains its Debian epoch/compatibility prefix |
| Docker Official Image recipe | revision `d71f5241e97ebf5c6e6e37e3043ab542132550f2` |
| Data directory | `/var/lib/postgresql/18/docker` |

`versions.lock` is the reviewed duplicate-pin authority. The static container
gate requires the Dockerfile base and all twelve package strings to equal those
locks. Package versions are literals rather than caller-overridable build
arguments; the file needs no external Dockerfile syntax frontend. The build
uses `--no-install-recommends`, performs no distribution upgrade, and removes
apt index files after installation.

## Build-time package receipts

Every image contains:

- `/usr/share/doc/engram/database-direct-packages.manifest`, copied from the
  package index metadata used by that build and including package, version,
  architecture, `.deb` filename, size, and SHA-256; and
- `/usr/share/doc/engram/database-installed-packages.manifest`, the complete
  installed `dpkg-query` package/version inventory.

The current local native `linux/arm64` receipt contains all twelve packages.
Selected extension artifacts are:

| Package | Repository artifact | Size | SHA-256 |
|---|---|---:|---|
| PostGIS | `pool/main/p/postgis/postgresql-18-postgis-3_3.6.4+dfsg-2.pgdg13+1_arm64.deb` | 3,541,164 | `a5fb4075b1693cde0349880a60aefb261fbfb899425ba98ee8e08ee39140d435` |
| PostGIS scripts | `pool/main/p/postgis/postgresql-18-postgis-3-scripts_3.6.4+dfsg-2.pgdg13+1_all.deb` | 1,298,480 | `a48ad28d22e0bc2afbb31f0a5aad53617594862fe0c884e4996e9852b4cda31d` |
| pgvector | `pool/main/p/pgvector/postgresql-18-pgvector_0.8.6-1.pgdg13+1_arm64.deb` | 240,652 | `e22d18cba71b5ae656a5f4b458cb59951866ef835e69e5ad1385777c91b1126b` |

These are evidence from one native arm64 build, not amd64 artifacts, published
image digests, or a multiarchitecture release. BuildKit's local image IDs and
attestation-manifest IDs are mutable local cache identities and are not release
identifiers.

## Reproducibility boundary

Exact version equality prevents silent upgrades, but PostgreSQL's Debian/PGDG
repositories are rolling package repositories. An exact version can be garbage
collected, and transitive Debian dependency resolution still observes repository
state at build time. The direct receipts and installed manifest make the result
auditable; they do not make the build offline-hermetic or permanently
rebuildable.

M0-011 must add complete dependency/license/vulnerability scanning and define a
snapshot or mirror strategy. M12-006 must perform clean native amd64 and arm64
release builds, emit complete SPDX/CycloneDX SBOM and provenance, sign with
Cosign or the accepted release signer, publish the image, and then lock the
resulting Engram image index and child digests. Until that gate passes, there is
no released Engram database image.

## License boundary

The OCI `org.opencontainers.image.licenses` label is `NOASSERTION`. A Debian-
derived image contains many packages and cannot truthfully be described by only
the Engram, PostgreSQL, PostGIS, and pgvector licenses.

Known direct components include Engram's Apache-2.0 Dockerfile, PostgreSQL under
the PostgreSQL License, PostGIS under GPL-2.0-or-later, and pgvector under the
PostgreSQL License. Debian package copyright files remain authoritative for the
base and transitive packages. The installed-package manifest is an inventory,
not a complete license conclusion or SBOM; M0-011 and M12-006 own those gates.
