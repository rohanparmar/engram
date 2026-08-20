FROM docker.io/library/postgres:18.4-trixie@sha256:3a82e1f56c8f0f5616a11103ac3d47e632c3938698946a7ad26da0df1334744a

USER 0:0
RUN set -eux; \
    apt-get update; \
    DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-install-recommends \
        "git=1:2.47.3-0+deb13u1" \
        "python3-minimal=3.13.5-1" \
        "bsdutils=1:2.41.5-0+deb13u1" \
        "libblkid1=2.41.5-0+deb13u1" \
        "liblastlog2-2=2.41.5-0+deb13u1" \
        "libmount1=2.41.5-0+deb13u1" \
        "libsmartcols1=2.41.5-0+deb13u1" \
        "libuuid1=2.41.5-0+deb13u1" \
        "login=1:4.16.0-2+really2.41.5-0+deb13u1" \
        "mount=2.41.5-0+deb13u1" \
        "util-linux=2.41.5-0+deb13u1"; \
    git --version; \
    python3 --version; \
    find /var/lib/apt/lists -mindepth 1 -delete

# The pinned upstream image includes a general-purpose gosu binary built with a
# Go runtime that has fix-available high/critical advisories. The migrator
# already defaults to postgres, but retain the official entrypoint's one safe
# transition while shadowing that stale base-layer binary with Engram's tracked
# postgres-only setpriv wrapper.
COPY --chmod=0755 db/container/gosu-wrapper.sh /usr/local/bin/gosu
COPY --chmod=0555 deploy/compose/migrator/run.sh /engram/bin/run-migration

ENV ENGRAM_PSQL_BIN=/usr/bin/psql \
    ENGRAM_PG_DUMP_BIN=/usr/bin/pg_dump

# Build-time copies require root, but migration execution only needs read access
# to the mounted checkout and network access to PostgreSQL.
USER postgres

LABEL org.opencontainers.image.title="Engram local migration runner" \
      org.opencontainers.image.description="Pinned Git, Python, and PostgreSQL client for canonical migrations" \
      org.opencontainers.image.source="https://github.com/generalrobotics/engram" \
      org.opencontainers.image.licenses="NOASSERTION"
