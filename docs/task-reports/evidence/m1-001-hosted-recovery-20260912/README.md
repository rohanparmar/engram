# M1-001 hosted failure and source recovery evidence

INDEX.json maps explicit original discovery paths to portable raw `.txt` bodies
with exact lengths and SHA256. Original logs/JSON/Python/Markdown/YAML are not
new executable or authored formatter/link inputs. The earlier 47-member packet
is unchanged. Source and run identities, first failures, local object injection
and later remote publication remain distinct. Tags retain exact historical source
objects, not releases or adoption of historical images/policies. Five workflows
are active; hosted recovery results remain pending. Security admission is not waived.

Three original logs contain trailing whitespace and are stored as `.base64.txt`.
For those entries, `bytes`/`sha256` identify stored text and
`original_bytes`/`original_sha256` identify decoded original bytes. Decode with
Python `base64.decodebytes(path.read_bytes())`; verify the decoded length and
SHA256 against INDEX.json before use. This preserves the exact original logs
without rewriting their whitespace. All other members are byte-for-byte copies.
