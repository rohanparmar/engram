# Hub prototype commands

The Hub currently exposes a trusted, localhost-oriented PostgreSQL command for
the entity and ownership slice. It requires `psql` plus a database connection
allowed to `SET ROLE engram_app`; production authentication and role
provisioning are not implemented here.

Create the initial immutable ownership Claim with `ownership-append`, then
record a transfer with:

```text
entity-claims DATABASE_URL TENANT_ID SITE_ID ACTOR_ID PURPOSE \
  ownership-transfer \
  CLAIM_ID SUBJECT_ID NEW_OWNER_ID VALID_FROM VALID_TO SOURCE_EVENT_ID \
  SUPERSEDED_CLAIM_ID PROPOSER_TYPE PROPOSER_VERSION CONFIDENCE PRIVACY_CLASS
```

`VALID_TO` may be `-` for an open `[VALID_FROM,)` world-valid interval. The
command validates the old Claim before writing and atomically appends:

```text
new owned_by Claim
new Claim --SUPERSEDES--> old Claim
```

The old Claim is never updated or deleted. The new Claim ID, subject, owner,
source Event, proposer, confidence, scope, privacy, and fixed edge direction
are returned in one `OWNERSHIP_TRANSFER|...` receipt. Reusing the same new
Claim ID is a rejected replay and does not add another row.

Read the projector-ready world lineage for one subject with:

```text
entity-claims DATABASE_URL TENANT_ID SITE_ID ACTOR_ID PURPOSE \
  ownership-lineage SUBJECT_ID
```

Output is deterministic by world-valid start and Claim ID:

```text
OWNERSHIP_LINEAGE_CLAIM|CLAIM_ID|SUBJECT_ID|OWNER_ID|VALID_FROM|VALID_TO|SOURCE_EVENT_ID
OWNERSHIP_LINEAGE_EDGE|NEW_CLAIM_ID|SUPERSEDES|OLD_CLAIM_ID|SOURCE_EVENT_ID|PURPOSE
```

This pipe format is a prototype interface. It does not escape arbitrary
delimiters, materialize a Belief, or authorize an action.
