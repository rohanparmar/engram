# SW-35 draft47 shared provenance

The private swarm freeze contract regenerates the shared Engram binding manifest
and appends draft47 to the unreleased descriptor index. The aggregate provenance
consumer correctly fails until its two recorded hashes are refreshed. The actual
failing consumer is retained, then passes after running the existing canonical
`tests/homewalk_demo/generate_manifest.py --write` generator. All740 paths and
every non-file metadata value remain identical. No Homewalk implementation,
source corpus, contract version or release state changes. No assertion is weakened.

The four raw/stored log and receipt pairs are in
`tests/swarm/full_material/evidence/freeze-shared-pins/receipt.json`. The RED
wrapper took0.081 seconds and GREEN0.086 seconds. Combined root qualification
remains pending; no LIVE or full-demo acceptance is claimed.
