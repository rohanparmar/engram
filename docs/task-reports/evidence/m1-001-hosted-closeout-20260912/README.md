# M1-001 operational enablement evidence

INDEX.json maps each portable stored path to its exact original discovery path,
size and SHA256. Operation receipts retain separate stdout/stderr, including
empty successful mutation responses. Original Markdown and Python are rawtext
`.md.txt`/`.py.txt`/`.json.txt`/`.yml.txt` evidence; they are not new linked documents or executable code.
Repository/workflow enablement is not a hosted test result. Only enabled=true
was sent at repository scope; the disabled-before response omitted allowed_actions,
while the enabled-after response reports all. No prior allowed_actions value is
inferred. Default read token and other workflow states are unchanged as observed.

All retained JSON/YAML API bodies, action metadata, receipts, requests and
verification records are rawtext snapshots, outside the formatter source corpus.
The authored INDEX.json is formatted canonically. Its original_path fields and
source discovery paths preserve the original names; nested references inside
immutable bodies retain their original meaning and can be resolved by this index.
One upstream action metadata body uses lossless `.base64.txt` storage because
its original 118 CRLF lines fail contribution whitespace checks. For that entry,
`bytes`/`sha256` describe stored text; `original_bytes`/`original_sha256` describe
the exact decoded bytes. Decode with Python `base64.decodebytes(path.read_bytes())`
and verify the decoded length and SHA256. No upstream content was normalized.
