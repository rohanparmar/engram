FROM docker.io/library/postgres:18.4-trixie@sha256:3a82e1f56c8f0f5616a11103ac3d47e632c3938698946a7ad26da0df1334744a

RUN set -eux; \
    apt-get update; \
    mkdir -p /usr/share/doc/engram; \
    for package in \
        "postgresql-18-postgis-3=3.6.4+dfsg-2.pgdg13+1" \
        "postgresql-18-postgis-3-scripts=3.6.4+dfsg-2.pgdg13+1" \
        "postgresql-18-pgvector=0.8.6-1.pgdg13+1" \
        "bsdutils=1:2.41.5-0+deb13u1" \
        "libblkid1=2.41.5-0+deb13u1" \
        "liblastlog2-2=2.41.5-0+deb13u1" \
        "libmount1=2.41.5-0+deb13u1" \
        "libsmartcols1=2.41.5-0+deb13u1" \
        "libuuid1=2.41.5-0+deb13u1" \
        "login=1:4.16.0-2+really2.41.5-0+deb13u1" \
        "mount=2.41.5-0+deb13u1" \
        "util-linux=2.41.5-0+deb13u1"; \
    do \
        apt-cache show "$package" \
            | awk '/^(Package|Version|Architecture|Filename|Size|SHA256):/'; \
        printf '\n'; \
    done > /usr/share/doc/engram/database-direct-packages.manifest; \
    DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-install-recommends \
        "postgresql-18-postgis-3=3.6.4+dfsg-2.pgdg13+1" \
        "postgresql-18-postgis-3-scripts=3.6.4+dfsg-2.pgdg13+1" \
        "postgresql-18-pgvector=0.8.6-1.pgdg13+1" \
        "bsdutils=1:2.41.5-0+deb13u1" \
        "libblkid1=2.41.5-0+deb13u1" \
        "liblastlog2-2=2.41.5-0+deb13u1" \
        "libmount1=2.41.5-0+deb13u1" \
        "libsmartcols1=2.41.5-0+deb13u1" \
        "libuuid1=2.41.5-0+deb13u1" \
        "login=1:4.16.0-2+really2.41.5-0+deb13u1" \
        "mount=2.41.5-0+deb13u1" \
        "util-linux=2.41.5-0+deb13u1"; \
    dpkg-query --show --showformat='${binary:Package}\t${Version}\n' \
        | sort > /usr/share/doc/engram/database-installed-packages.manifest; \
    find /var/lib/apt/lists -mindepth 1 -delete

# The pinned upstream image's gosu 1.19 binary was built with a Go runtime that
# now has fix-available high/critical advisories. Engram only needs the two
# official entrypoint transitions to the existing postgres account, so replace
# the general-purpose binary with a fail-closed setpriv wrapper.
COPY --chmod=0755 gosu-wrapper.sh /usr/local/bin/gosu

# Engram does not need the upstream root-start/chown convenience path in its
# pinned local image. The entrypoint can initialize and run as the account that
# already owns the PostgreSQL directories; callers must not override this back
# to root.
USER postgres

LABEL org.opencontainers.image.title="Engram PostgreSQL runtime" \
      org.opencontainers.image.description="Minimal PostgreSQL 18 runtime with PostGIS and pgvector" \
      org.opencontainers.image.source="https://github.com/generalrobotics/engram" \
      org.opencontainers.image.licenses="NOASSERTION"
