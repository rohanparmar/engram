# Python workspace

Model workers, validator tooling, training, evaluation, and benchmark packages
live here. Generated bindings belong in `gen/python`.

`python/engram/version.py` is the dependency-free source-checkout version
frontend used by `scripts/version.sh`. It mirrors the Rust build contract and
rejects malformed or incompatible EMP major versions.
