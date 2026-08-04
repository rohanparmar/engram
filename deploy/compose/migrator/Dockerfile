FROM docker.io/library/postgres:18.4-trixie@sha256:3a82e1f56c8f0f5616a11103ac3d47e632c3938698946a7ad26da0df1334744a AS database-client

FROM docker.io/jdxcode/mise:2026.8.1@sha256:b2297770273f71e685b8056e3b07bfda4ffc35f0fb62e0339b3cdc1e5766e2fe

USER 0:0
COPY --from=database-client /usr/lib/postgresql/18/bin/psql /engram/bin/psql
COPY --from=database-client /usr/lib/postgresql/18/bin/pg_dump /engram/bin/pg_dump
COPY --from=database-client /usr/lib/*/libpq.so.5 /engram/lib/libpq.so.5
COPY --chmod=0555 run.sh /engram/bin/run-migration

ENV ENGRAM_PSQL_BIN=/engram/bin/psql \
    ENGRAM_PG_DUMP_BIN=/engram/bin/pg_dump \
    LD_LIBRARY_PATH=/engram/lib

LABEL org.opencontainers.image.title="Engram local migration runner" \
      org.opencontainers.image.description="Pinned Git, Python, and PostgreSQL client for canonical migrations" \
      org.opencontainers.image.source="https://github.com/generalrobotics/engram" \
      org.opencontainers.image.licenses="NOASSERTION"
