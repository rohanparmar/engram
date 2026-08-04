FROM docker.io/library/postgres:18.4-trixie@sha256:3a82e1f56c8f0f5616a11103ac3d47e632c3938698946a7ad26da0df1334744a

RUN set -eux; \
    apt-get update; \
    mkdir -p /usr/share/doc/engram; \
    for package in \
        "postgresql-18-postgis-3=3.6.4+dfsg-2.pgdg13+1" \
        "postgresql-18-postgis-3-scripts=3.6.4+dfsg-2.pgdg13+1" \
        "postgresql-18-pgvector=0.8.6-1.pgdg13+1"; \
    do \
        apt-cache show "$package" \
            | awk '/^(Package|Version|Architecture|Filename|Size|SHA256):/'; \
        printf '\n'; \
    done > /usr/share/doc/engram/database-direct-packages.manifest; \
    DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-install-recommends \
        "postgresql-18-postgis-3=3.6.4+dfsg-2.pgdg13+1" \
        "postgresql-18-postgis-3-scripts=3.6.4+dfsg-2.pgdg13+1" \
        "postgresql-18-pgvector=0.8.6-1.pgdg13+1"; \
    dpkg-query --show --showformat='${binary:Package}\t${Version}\n' \
        | sort > /usr/share/doc/engram/database-installed-packages.manifest; \
    rm -rf /var/lib/apt/lists/*

LABEL org.opencontainers.image.title="Engram PostgreSQL runtime" \
      org.opencontainers.image.description="Minimal PostgreSQL 18 runtime with PostGIS and pgvector" \
      org.opencontainers.image.source="https://github.com/generalrobotics/engram" \
      org.opencontainers.image.licenses="NOASSERTION"
