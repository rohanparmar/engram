# Bounded private native-cut storage

Full execution profile v6 stores new effect cuts in the `EGSWGZ02` envelope.
Earlier execution profiles continue writing the original `EGSWCUT1` bytes.
Existing accepted files and report hashes are never rewritten or deleted.
The report's checkpoint digest identifies the **stored** bytes, verified by the
same atomic, private CAS interface before decoding.

The new envelope consists of eight ASCII magic bytes `EGSWGZ02`, an unsigned
big-endian 64-bit decoded length, the 32-byte SHA256 of the complete original
cut, and exactly one gzip stream. Encoding uses gzip level 6 and zero timestamp.
The decoded bytes are the complete legacy `EGSWCUT1` cut, including its original
manifest, compiled native model and integration state. This is a private storage
representation; it adds no restore, control or verification authority.

`gateway_checkpoint.read_cut` is the shared integrity interface. It checks the
stored address, private file permissions and size, then bounds decompression by
the declared length plus one byte before allocating more output. It requires an
actual end of stream, exact declared length, original SHA256, legacy framing,
and no unconsumed or trailing bytes. Multiple members, truncation, corruption,
unknown formats and oversized declarations refuse. Legacy cuts remain readable
through the same interface. The decoded limit remains 64 MiB; stored objects
also remain bounded by 64 MiB and the cumulative stored limit remains 512 MiB.

Native reconciliation uses that interface. A missing or invalid cut retains
UNKNOWN and blocks fresh grants/execute through the existing dispatch fault.
Storage capacity exhaustion has the same behavior. Implementation identity
continues hashing the codec and gateway source. Private native arrays and
configuration are not included in public qualification packets.

The [qualification report](../../task-reports/SW-30-bounded-cut-storage-20260918.md)
separates observed compression and native tests from estimated full-run capacity
and pending post-change canonical qualification.
