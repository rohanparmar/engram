# Explicit local Homewalk operator v1

Status: proposed local integration interface, not a production policy or protocol
release. This is the Engram operator boundary. Homewalk consumes its provisioned
configuration and public source/import/read interfaces; it does not write SQL or
choose canonical OBJECT/PLACE identities.

Build from the pinned Engram checkout with
`./scripts/mise.sh exec -- cargo build --locked -p engram-hub --bin engram-homewalk-operator`.
The resulting `target/debug/engram-homewalk-operator` is a one-shot program without
a listener. `--help` lists its four operations. Every mutation uses exactly:

```sh
engram-homewalk-operator initialize-scope --file /absolute/private/scope-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator install-source-policy --file /absolute/private/policy-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator issue-capability --file /absolute/private/grant-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator revoke-capability --file /absolute/private/revoke-command.json --sha256 EXACT_LOWERCASE_SHA256
```

Each mutation future has a fifteen-second deadline. The caller must drain stdout
and stderr; delivery to a blocked output stream is outside this mutation deadline.
The command file is a nonempty private
regular file, at most 1 MiB, pinned by its complete-byte SHA-256. The exact closed
schema is [`homewalk-local-operator-v1.schema.json`](../../../config/schema/homewalk-local-operator-v1.schema.json).
Unknown and duplicate fields fail. All file pins have exactly `path` and `sha256`;
paths are absolute UTF-8, at most 4096 bytes without NUL/CR/LF. Final symlinks and
FIFOs fail. Existing bounded startup readers check the referenced bytes. Unix
private files must have no group/other permission bits; unsupported private-file
platforms fail closed. No DSN, source value, path or bearer appears in errors.

## Explicit scope and policy

`initialize-scope` consumes contract `engram.local-homewalk-scope/v1` with:

- `database`: private pin of an administrative DSN, at most 8 KiB. The database
  must already be migrated. The literal loopback IP, nonzero port and database
  name are explicit. The direct login must have SUPERUSER or BYPASSRLS and INSERT
  privileges on canonical tenant/site/actor tables; runtime app/receiver logins
  cannot bootstrap scope. No PostgreSQL role or login is created.
- `source_profile`: pin of the existing canonical
  `engram.homewalk-source-profile/v1` descriptor, at most 64 KiB. Its tenant, site
  and operator are the requested administrative identities. Its local-only
  `SIMULATION_ONLY` execution mode does not label source capture as synthetic.
- `tenant_display_name`, `site_display_name`: explicit nonempty trimmed names,
  at most 256 UTF-8 bytes without NUL/CR/LF.
- `site_purposes`: 1–64 distinct, non-wildcard canonical ScopeValues, including
  the profile purpose. Values are sorted before canonical persistence.
- `actors`: 1–64 distinct UUIDv7 identities, each with explicit `actor_type`,
  `display_name` and `purposes` drawn from the site scope. Types are HUMAN,
  SERVICE, MODEL, ADAPTER or EXTERNAL_SYSTEM. CAPTURE uses ADAPTER; BRIDGE uses
  SERVICE. The profile operator must be a HUMAN or SERVICE with the profile
  purpose. These are source/operator identities, not object/place entities.

One transaction creates exact requested rows or compares existing immutable
content. A late conflict rolls back every earlier insert. It never resets a
tenant/site/actor, silently expands existing purpose scope or grants consent.
Success is `engram.local-homewalk-scope-receipt/v1`, `status:SCOPE_REGISTERED`,
with `tenant_id`, `site_id`, `operator_actor_id` and `actor_count`.

`install-source-policy` consumes `engram.local-homewalk-source-policy/v1` with
`database`, `source_profile` and `source_policy` pins. Its DSN must be the separate
least-privilege **app-only** credential defined by [receiving startup](local-receiving.md#credential-and-file-boundary).
The supplied policy (at most 1 MiB) must pass the existing
`SourceAdmissionPolicySnapshot` compiler. The existing `SiteEventLedger` owner
stores those exact local candidate bytes append-once. Repeating exact bytes
succeeds; replacing existing policy fails. It neither synthesizes source keys
nor approves production policy. Success is
`engram.local-homewalk-source-policy-receipt/v1`, `status:SOURCE_POLICY_REGISTERED`,
`tenant_id`, `site_id`, `policy_sha256` and decimal-string `policy_epoch`.

## Capabilities and current revocation

Both capability operations contain `source_configuration`, a pin of the exact
source-policy command above. Its runtime DSN, source profile and policy must
still pass read-only current-policy/credential checks before constructing the
existing capability owner. Issuance and revocation never install missing policy.

`issue-capability` uses `engram.local-homewalk-capability-issue/v1`, an existing
`actor_id`, explicit `source_role` (CAPTURE/HUMAN/MODEL/BRIDGE), `capability_kind`
(IMPORT/REVIEW/EVIDENCE_READ/MEMORY_READ), integer `ttl_ms` in 1–86,400,000 and
`capability_file`. The existing owner verifies actor type, scope and allowed
role/kind combinations. REVIEW requires HUMAN; read capabilities permit HUMAN,
MODEL or BRIDGE; IMPORT permits these four source roles. No robot execution or
simulator-control capability is exposed.

The output path must be new. It is created exclusively with Unix mode 0600;
existing files, including symlinks, are refused without replacement. Only this
file receives the exact 64 lowercase hexadecimal bearer bytes, without a newline.
Stdout contains `engram.local-homewalk-capability-receipt/v1`,
`status:CAPABILITY_ISSUED`, canonical `grant_id`, `actor_id`, `source_role`,
`capability_kind` and the database-stamped UTC `expires_at` with nanoseconds.
The database stores the existing domain-separated token digest, never the bearer.
Use the private file as stdin to the public import/read clients.

Issuance is a one-time operation, not an idempotent POST. Reusing the path returns
CONFLICT and creates no new grant. A rejected or interrupted attempt can leave an
empty file. A token-file write failure attempts canonical revocation; process
termination or storage failure can prevent that attempt, so the explicit TTL
still bounds any unrecovered grant. No crash-atomic file/database guarantee is
claimed. Preserve a successful nonsecret receipt for revocation.

`revoke-capability` uses `engram.local-homewalk-capability-revoke/v1` and the
canonical `grant_id`. It invokes the existing revocation owner, including its
transaction lock against in-flight use. Exact retries succeed; wrong-scope or
unknown grants fail. The receipt is
`engram.local-homewalk-capability-revocation-receipt/v1`,
`status:CAPABILITY_REVOKED`, `grant_id`. History is retained. Subsequent public
reads must recheck current authorization; cached answers are not a bypass.

## Failures and remaining prerequisites

Successful invocations exit zero with one JSON receipt on stdout and empty
stderr. An operation failure exits nonzero with empty stdout and one stderr object
when the diagnostic stream is writable:
`{"error":{"code":"CODE","retryable":false}}`. Codes are
INVALID_CONFIGURATION, ACCESS_DENIED and CONFLICT. STORAGE_UNAVAILABLE instead
has `retryable:true`; this describes storage availability, not permission to mint
a duplicate grant or change an immutable identity.

Receipt-output failure instead reports OUTPUT_UNAVAILABLE with `retryable:false`
and a nonzero exit, without a panic or receipt contents in stderr. A partial
receipt may already have reached stdout, and the operation may have committed.
Do not blindly reissue a capability: inspect its private file and retained scope,
policy or grant receipt as applicable. Unwritable stderr may prevent diagnostic
delivery; no command can guarantee a receipt through an unavailable output stream.

The operator must still supply migrated persistent storage, separate database
logins, actual source signing keys/policy, current participant-consent enrollment
and history, and native installation/evidence artifacts. Those independent trust
owners remain mandatory. These commands do not create canonical Entities, Claims,
observations or Beliefs. The HUMAN image-selection OBJECT/PLACE path and the real
Homewalk LOOP-A/LOOP-B journey remain separate work tracked in the shared
[integration and acceptance contract](native-import-client.md#homewalk-memory-loop).
