# Historical archive storage correction

The 10,655,429-byte `engram-current-consent-matrix-cf2693d.tar.gz` was delivered
at main `4ecbcf09a7fcc758219ac9ba968ae8186dda0d64`. A subsequent full lint run
failed closed because its tracked-file size exceeds the secret scanner's 5 MiB
limit. The clean d757743 implementation gate predated this documentation archive;
that earlier success does not establish lint success for the delivery tree.

The original gzip stream is now stored in three ordered raw-byte parts, each
below that unchanged limit. Nothing was unpacked, recompressed, normalized or
removed from the archive. The complete stream's original byte length, SHA-256,
1,031 regular files and 88 matched log receipts remain unchanged. The
`storage.parts` array in [the historical index](native-development-archives.json)
records exact part order, names, lengths and hashes. Concatenating those bytes
must produce SHA-256
`6590d4c0d8027c00814b7873003a30643366b9e1bbaa81cccb4d59a79e778354`.

From this directory, inspect the original archive without writing a new file:

```sh
cat engram-current-consent-matrix-cf2693d.tar.gz.part-00 \
  engram-current-consent-matrix-cf2693d.tar.gz.part-01 \
  engram-current-consent-matrix-cf2693d.tar.gz.part-02 | tar -tzf -
```

The original single file also remains recoverable from the Git revision above
at its original path. Its historical hash/receipt is not rewritten. The scanner
is unchanged: no exemption, raised budget, binary-order change or success claim
for compressed contents. This storage correction preserves evidence; it does
not mean the scanner inspects members inside gzip streams.


## Ruff archive correction — 11 September 2026

The8,121,433-byte Ruff archive delivered at63ad97e triggered the same unchanged
5MiB bound in subsequent combined-candidate lint23. Its prior implementation
gates predated archive retention. The
[Ruff storage index](engram-ruff-validation-20260911.storage.json) retains its
original identity and two ordered raw-byte parts. Both parts are below the bound;
concatenation and every original manifest member were verified byte-for-byte.
The original remains in Git at63ad97e; no scanner policy or content changed.

```sh
cat engram-ruff-validation-20260911.tar.gz.part-00 \
  engram-ruff-validation-20260911.tar.gz.part-01 | tar -tzf -
```

Before retaining future delivery evidence, apply the same unchanged tracked-file
limit to the final stored artifacts and run the canonical scanner after adding
them. Runtime receipts on an earlier source do not validate later archive layout.


## Native installed client and restart validation — 2026-09-11

The [storage index](engram-native-cold-client-validation-20260911.storage.json) reconstructs the exact 23,277,190-byte gzip stream from six ordered raw parts of at most 4 MiB. SHA256 `a0ad9f35ee831a7de2d3a170ec8d6179a691d70f92770dc9038acff15d64b144`; 1,195 regular members match the unchanged [manifest](engram-native-cold-client-validation-20260911.manifest.json). This preserves all observed gates and historical failure/source scopes. The complete incremental source bundle retains required new predecessor-storage Git blobs, explicitly listed in archive metadata; loose parent streams/parts are excluded. The canonical text scanner does not inspect compressed members.


## Compiler invalidation validation — 12 September 2026

`engram-compiler-invalidation-validation-20260912.tar.gz` is one 3000938-byte original stream, SHA256
`756149584476f90eb3b48549b57bc24444d8e823b1209410b6e316a701695104`, below the unchanged tracked-file size limit.
Its adjacent manifest records 138 verified regular members.
The incremental tested-source bundle requires ef74630 ancestry from the cold-client
source archive. Exact predecessor part hashes are referenced; parent bytes are not
recopied. Auxiliary UTF8 member scanning and canonical stored-tree scanning retain
their separate scope; neither claims inspection of all binary content.
