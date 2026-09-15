# Explicit local Homewalk operator v1

Status: proposed local integration interface, not a production policy or protocol
release. This is the Engram operator boundary. Homewalk consumes its provisioned
configuration and public source/import/read interfaces; it does not write SQL or
choose canonical OBJECT/PLACE identities.

Build from the pinned Engram checkout with
`./scripts/mise.sh exec -- cargo build --locked -p engram-hub --bin engram-homewalk-operator`.
The resulting `target/debug/engram-homewalk-operator` is a one-shot program without
a listener. `--help` lists its operations. The scope/policy/capability commands use:

```sh
engram-homewalk-operator initialize-scope --file /absolute/private/scope-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator install-source-policy --file /absolute/private/policy-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator issue-capability --file /absolute/private/grant-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator revoke-capability --file /absolute/private/revoke-command.json --sha256 EXACT_LOWERCASE_SHA256
```

Each scope/policy/capability mutation future has a fifteen-second deadline. The caller must drain stdout
and stderr; delivery to a blocked output stream is outside this mutation deadline.
The command file is a nonempty private
regular file, at most 1 MiB, pinned by its complete-byte SHA-256. The exact closed
schema is [`homewalk-local-operator-v1.schema.json`](../../../config/schema/homewalk-local-operator-v1.schema.json).
Unknown and duplicate fields fail. All file pins have exactly `path` and `sha256`;
paths are absolute UTF-8, at most 4096 bytes without NUL/CR/LF. Final symlinks and
FIFOs fail. Existing bounded startup readers check the referenced bytes. Unix
private files must have no group/other permission bits; unsupported private-file
platforms fail closed. No DSN, source value, path or bearer appears in errors.

## Runtime credentials

Before scope/policy/consent setup, an explicitly authorized local administrator
can create the two runtime logins without issuing any product trust:

```sh
engram-homewalk-operator provision-runtime-logins --file /absolute/private/runtime-logins.json --sha256 EXACT_LOWERCASE_SHA256
```

The closed [runtime-login schema](../../../config/schema/homewalk-local-runtime-logins-v1.schema.json)
requires `contract_version:engram.local-homewalk-runtime-logins/v1` and three
private file pins: `database` is the existing administrator DSN, `app_database`
and `consent_database` are the exact desired new runtime DSNs. The operator reads
the supplied passwords from these files; it does not generate a different secret
or write credentials to stdout. Use those same runtime files in subsequent
operator and receiver configurations. The wrapper is at most 64 KiB, each DSN at
most 8 KiB. All normal pin privacy/no-symlink/hash rules apply.

Run canonical `just db-up` first with the existing explicit administrator
credential. Schema revision 42 is required. All three DSNs must name the same
explicit database and identical literal loopback IP/nonzero port, with distinct
administrator/app/receiver login names. Names match `[a-z][a-z0-9_]{0,62}` and
exclude the `pg_` prefix and Engram capability names. Passwords are explicit, nonempty,
at most 1024 bytes without NUL; the two runtime passwords must differ after the
locked SCRAM helper's SASLprep normalization (or its original-byte fallback for
invalid UTF-8/prohibited output). Equivalent inputs fail before either login is created. DSN
`options` are forbidden. The administrator must be a direct SUPERUSER session;
CREATEROLE alone is insufficient.

This bounded operation supports one Engram database in a dedicated trusted local
cluster with quiescent administrative role/HBA configuration and no additional
query-audit hooks. It refuses foreign-database or shared-object references of
canonical capabilities, direct runtime object privileges/ownership, role settings,
unsafe attributes and extra memberships. It preserves same-database canonical
ownership, including the consent receiver's existing private consent function.
PUBLIC privileges and network/HBA deployment remain administrator-owned; the
operator does not rewrite or reload HBA. Both actual credentials must reconnect,
and each role must refuse the other role's password through actual authentication. Trust-only HBA
cannot produce a successful provisioning receipt.

One transaction creates two new LOGIN/NOSUPERUSER/NOCREATEDB/NOCREATEROLE/
NOINHERIT/NOREPLICATION/NOBYPASSRLS roles and grants each exactly its existing
`engram_app` or `engram_consent_receiver` capability with ADMIN FALSE, INHERIT
FALSE, SET TRUE. The immutable private audit records cluster/database, exact role
and membership OIDs, actual grantor/provisioner and private input/verifier hashes.
No app/receiver/PUBLIC access to that audit is granted. Unregistered collisions
are conflicts; no existing role or password is adopted, altered or rotated.
Exact retries compare the original command and live catalog identities, including
password verifier and membership identity; they never repair drift. Canonical
`just db-health` accepts only these exact audited service memberships.

The existing locked PostgreSQL SCRAM helper supplies the salted verifier. Plain
passwords never enter SQL. The operator suppresses ordinary statement, duration,
error/parameter logging and activity text on its dedicated administrator session
before BEGIN; the binary installs no driver logger. This is not protection from
the trusted superuser, extra audit extensions or crash dumps.

The whole operation has a thirty-second deadline. Success is the closed receipt
`engram.local-homewalk-runtime-logins-receipt/v1`, `status:PROVISIONED`, and an
opaque UUIDv7 `provisioning_id`. It means credential provisioning and checks
completed at that operation, not current consent, receiver readiness or memory
authorization. Commit/reconnect/output ambiguity returns `OUTCOME_UNKNOWN`;
retry the same exact private wrapper and credential bytes. Invalid input,
unprivileged administration and live collision/drift return INVALID_CONFIGURATION,
ACCESS_DENIED and CONFLICT respectively; unavailable storage returns
STORAGE_UNAVAILABLE. The caller must drain output; output backpressure is outside
the mutation deadline. No scope, actor, Event, consent, grant, Entity, Claim or
Belief is created by this command.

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

## Original consent sources and signed journal commands

The five consent operations compose the existing
[current-consent owner](current-consent-owner.md), preserving its exact original
commands, signatures, source checks, append history and withdrawal ordering.
They consume the new closed
[`homewalk-local-consent-operator-v1.schema.json`](../../../config/schema/homewalk-local-consent-operator-v1.schema.json).
They do not collect consent, sign for participants or enroll authority at startup.

```sh
engram-homewalk-operator consent-admit-source --file /absolute/private/source-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator consent-enroll --file /absolute/private/enroll-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator consent-bind-manifest --file /absolute/private/binding-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator consent-append --file /absolute/private/append-command.json --sha256 EXACT_LOWERCASE_SHA256
engram-homewalk-operator consent-suspend --file /absolute/private/suspend-command.json --sha256 EXACT_LOWERCASE_SHA256
```

Every wrapper is a private, exact-hash file at most 1 MiB. `authority_contract`
explicitly selects `engram.current-consent-authority/v1` (fceb) or
`engram.current-consent-authority/v2` (aa9); `authority_profile` pins its exact
profile bytes, at most 64 KiB. Mixed pairs fail. The aa9 pair uses native revision
`aa9aad6a476f25ed869e459bd1fc2b495bc46d0f`; it retains the original v1 journal
command shapes. The profile hash changes the signed command domain and journal
identity, so a signature or enrollment from another profile cannot be reused.

For the unsigned app profile, explicitly use
`engram.local-homewalk-consent-source/v2` or
`engram.local-homewalk-consent-command/v2` with
`authority_contract:engram.current-consent-authority/v3` and original native
revision `8f16d1ba6fe126491ec7607e3101cafb6a4f423d`.
The [v2 wrapper schema](../../../config/schema/homewalk-local-consent-operator-v2.schema.json)
retains the same fields, private-file pins, signed command bytes and operations.
The existing v1 wrappers refuse this authority. Original journal/receipt domains
remain v1; no signature, historical record or enrollment is migrated implicitly.

For source `2271d4846bd3dd2ddcad544d68ef7118fefadfe2`, use the separate
[v3 wrapper schema](../../../config/schema/homewalk-local-consent-operator-v3.schema.json):
`engram.local-homewalk-consent-source/v3` or
`engram.local-homewalk-consent-command/v3`, with
`authority_contract:engram.current-consent-authority/v4`. All exact private pins,
operations and signed journal commands retain their existing requirements.
Earlier wrappers refuse this authority. To retain original Homewalk history with
a separate current grant, supply the closed enrollment/v2 payload defined by the
[current-consent owner](current-consent-owner.md). The original historical source
is an additional required enrollment-key source, separate from the cumulative
current corpus. Participant attestation/v2 and verifier coverage/v2 bind the
unchanged history and full current-grant intent. Wrapper selection alone does not
supply permission; all exact sources, signatures and current checks still apply.

`consent-admit-source` uses `engram.local-homewalk-consent-source/v1` with
`source_configuration`, `authority_contract`, `authority_profile` and `event`.
The first pin is the existing source-policy command with the **app-only** DSN.
Its already-installed policy, tenant/site, operator actor and source purpose must
match the authority exactly before the Event is read. The final pin is a complete
original signed canonical EvidenceObject Event, at most 1 MiB and private. Its
source actor must be HUMAN or SERVICE; robot metadata is refused. Admission uses
the canonical schema, actor key and current policy, preserving exact wire bytes.

Admit every enrollment corpus, verifier coverage, participant attestation
and delegation source, plus the historical corpus for enrollment/v2, before
`consent-enroll`; admit a new cumulative corpus
before its append or later manifest binding. Each source uses its actual owner's
key as specified by the canonical [source/signature contract](current-consent-owner.md#wire-and-retained-source-identities).
The admission receipt is `engram.local-homewalk-consent-source-receipt/v1`, with
`status` ACCEPTED/DUPLICATE/REJECTED/QUARANTINED, nullable canonical `reason` and
`event_id`, whole `event_sha256` and `authority_sha256`. Exit zero means the
disposition was delivered; callers must inspect `status`. It is not enrollment
or a consent decision. Accepted/duplicate receipts have an Event ID and no reason.

Journal wrappers use `engram.local-homewalk-consent-command/v1` with `operation`
ENROLL/APPEND/BIND_MANIFEST/SUSPEND matching the CLI verb, a private `database`
pin for the **receiver-only** DSN (at most 8 KiB), `authority_contract`,
`authority_profile`, `command` and `signature`. The original signed JSON command
is a private file at most 128 MiB; the detached signature is a private file of
exactly 64 bytes. Do not parse and reserialize the signed input. The existing
[command schema](../../../config/schema/homewalk-current-consent-v1.schema.json)
and authority validators retain every required field and bound. Ed25519 signs:

```text
ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0 || SHA256(authority_bytes) || u64be(command_length) || original_command_bytes
```

Enrollment, binding and suspension require the enrollment key; cumulative append
requires the enrolled participant's key. Actual participant relationship,
attestation, verifier findings, synchronization commitment, retention, validity
and key ownership come from their legitimate owners. Fixture seeds and invented
consent or timestamps are not provisioning inputs. A valid empty enrollment
grants no protected use. Withdrawal must commit before upstream acknowledgment;
terminal suspension creates neither native revocation nor completed erasure.

Migration 0041 is required in addition to the existing journal migrations. It
allows only scoped SELECT of canonical sources from the receiver role; it grants
no app membership or source mutation. The configured native receiver still
requires app/receiver logins on the same explicit loopback endpoint/database.
Source-policy installation is append-once: supply all actual source keys and the
legitimate shared source purpose initially. The operator cannot rewrite a policy
or silently change a purpose to make consent sources visible.

A journal success is `engram.local-homewalk-consent-receipt/v1`, `status:COMMITTED`,
`operation`, `authority_sha256`, `command_sha256`, positive decimal-string
`journal_revision` and `journal_head_sha256`. This is an immutable journal identity,
not present-use permission. Each invocation opens a fresh connection. Exact
retries return the original head; changed command/signature/request bytes fail.
Preserve the wrapper, original command, signature and receipt for reconciliation.
Current-key checks precede replay, so a later expired-key refusal cannot establish
that an earlier attempt was uncommitted. There is no public journal-history query.

Consent operations have a 30-second mutation deadline; drain both output streams
and use a caller timeout longer than this (35 seconds in the process tests).
Dispatch timeout, a post-dispatch storage failure or unavailable receipt output
can leave the outcome unknown. The error is OUTCOME_UNKNOWN, `retryable:true`;
reconcile using the **same exact** original input, never a replacement identity.
A partial stdout receipt is not success without zero exit and complete valid JSON.
The stderr error contains no command, receipt, path or credential.

## Failures and remaining prerequisites

Successful invocations exit zero with one JSON receipt on stdout and empty
stderr. An operation failure exits nonzero with empty stdout and one stderr object
when the diagnostic stream is writable:
`{"error":{"code":"CODE","retryable":false}}`. Codes are
INVALID_CONFIGURATION, ACCESS_DENIED and CONFLICT; consent additionally returns
INVALID_COMMAND for refused signed command/source input. STORAGE_UNAVAILABLE instead
has `retryable:true`; this describes storage availability, not permission to mint
a duplicate grant or change an immutable identity.

Scope/policy/capability receipt-output failure reports OUTPUT_UNAVAILABLE with `retryable:false`
and a nonzero exit, without a panic or receipt contents in stderr. A partial
receipt may already have reached stdout, and the operation may have committed.
Do not blindly reissue a capability: inspect its private file and retained scope,
policy or grant receipt as applicable. Unwritable stderr may prevent diagnostic
delivery; no command can guarantee a receipt through an unavailable output stream.

The operator must still supply migrated persistent storage, separate database
logins, actual source signing keys/policy, legitimately signed participant-consent
inputs, and native installation/evidence artifacts. Those independent trust
owners remain mandatory. These commands do not create canonical Entities, Claims,
observations or Beliefs. The HUMAN image-selection OBJECT/PLACE path and the real
Homewalk LOOP-A/LOOP-B journey remain separate work tracked in the shared
[integration and acceptance contract](native-import-client.md#homewalk-memory-loop).
