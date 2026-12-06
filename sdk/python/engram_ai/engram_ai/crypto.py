"""Honest cryptographic hashing (genuine BLAKE3 + explicit SHA-256) & pinned receipt signing.

Security guarantees:
- Genuine RFC/official-spec BLAKE3 (`blake3` C extension fast path with exact pure-Python
  BLAKE3 fallback) so `blake3_hash` is ALWAYS true BLAKE3, bit-identical to Rust `blake3::hash`.
- Explicit `hash_suite` and `signature_suite` fields on every signed artifact — SHA-256 is
  never mislabeled as BLAKE3 and HMAC-SHA512 is never mislabeled as Ed25519.
- Pinned signer key verification: NEVER trusts an unpinned `public_key_hex` from inside
  an untrusted receipt JSON.
- Forward-compatible across optional package upgrades: installing `blake3` or `cryptography`
  later never invalidates previously persisted receipts.
"""

from __future__ import annotations

import hashlib
import hmac
import json
import secrets
import struct
from collections.abc import Collection
from typing import Any

try:
    import blake3 as _blake3_mod  # type: ignore[import-not-found]
except Exception:  # pragma: no cover - optional fast dependency
    _blake3_mod = None

try:
    from cryptography.hazmat.primitives import serialization as _crypto_ser  # type: ignore[import-not-found]
    from cryptography.hazmat.primitives.asymmetric.ed25519 import (  # type: ignore[import-not-found]
        Ed25519PrivateKey as _Ed25519PrivateKey,
        Ed25519PublicKey as _Ed25519PublicKey,
    )

    _HAS_ED25519 = True
except Exception:  # pragma: no cover - optional fast dependency
    _HAS_ED25519 = False
    _Ed25519PrivateKey = None
    _Ed25519PublicKey = None
    _crypto_ser = None


# ---------------------------------------------------------------------------
# Pure-Python Official-Spec BLAKE3 (32-byte digest, matches Rust blake3::hash)
# ---------------------------------------------------------------------------

_B3_IV = (
    0x6A09E667,
    0xBB67AE85,
    0x3C6EF372,
    0xA54FF53A,
    0x510E527F,
    0x9B05688C,
    0x1F83D9AB,
    0x5BE0CD19,
)
_B3_PERM = (2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8)
_B3_CHUNK_START = 1 << 0
_B3_CHUNK_END = 1 << 1
_B3_PARENT = 1 << 2
_B3_ROOT = 1 << 3
_B3_MASK32 = 0xFFFFFFFF


def _rotr32(x: int, n: int) -> int:
    return ((x >> n) | (x << (32 - n))) & _B3_MASK32


def _b3_g(s: list[int], a: int, b: int, c: int, d: int, mx: int, my: int) -> None:
    s[a] = (s[a] + s[b] + mx) & _B3_MASK32
    s[d] = _rotr32(s[d] ^ s[a], 16)
    s[c] = (s[c] + s[d]) & _B3_MASK32
    s[b] = _rotr32(s[b] ^ s[c], 12)
    s[a] = (s[a] + s[b] + my) & _B3_MASK32
    s[d] = _rotr32(s[d] ^ s[a], 8)
    s[c] = (s[c] + s[d]) & _B3_MASK32
    s[b] = _rotr32(s[b] ^ s[c], 7)


def _b3_compress(
    cv: list[int], block_words: list[int], counter: int, block_len: int, flags: int
) -> list[int]:
    s = [
        cv[0], cv[1], cv[2], cv[3], cv[4], cv[5], cv[6], cv[7],
        _B3_IV[0], _B3_IV[1], _B3_IV[2], _B3_IV[3],
        counter & _B3_MASK32, (counter >> 32) & _B3_MASK32, block_len, flags,
    ]
    m = list(block_words)
    for r in range(7):
        _b3_g(s, 0, 4, 8, 12, m[0], m[1])
        _b3_g(s, 1, 5, 9, 13, m[2], m[3])
        _b3_g(s, 2, 6, 10, 14, m[4], m[5])
        _b3_g(s, 3, 7, 11, 15, m[6], m[7])
        _b3_g(s, 0, 5, 10, 15, m[8], m[9])
        _b3_g(s, 1, 6, 11, 12, m[10], m[11])
        _b3_g(s, 2, 7, 8, 13, m[12], m[13])
        _b3_g(s, 3, 4, 9, 14, m[14], m[15])
        if r < 6:
            m = [m[i] for i in _B3_PERM]
    for i in range(8):
        s[i] ^= s[i + 8]
        s[i + 8] ^= cv[i]
    return s


def _b3_chunk_output(
    chunk: bytes, chunk_counter: int, key_words: list[int], flags: int
) -> tuple[list[int], list[int], int, int, int]:
    cv = list(key_words)
    if not chunk:
        return cv, [0] * 16, chunk_counter, 0, flags | _B3_CHUNK_START | _B3_CHUNK_END
    n_blocks = (len(chunk) + 63) // 64
    for idx in range(n_blocks):
        block = chunk[idx * 64 : (idx + 1) * 64]
        blen = len(block)
        padded = block + b"\x00" * (64 - blen)
        words = list(struct.unpack("<16I", padded))
        bflags = flags
        if idx == 0:
            bflags |= _B3_CHUNK_START
        if idx == n_blocks - 1:
            bflags |= _B3_CHUNK_END
            return cv, words, chunk_counter, blen, bflags
        cv = _b3_compress(cv, words, chunk_counter, blen, bflags)[:8]
    raise AssertionError("unreachable")  # pragma: no cover


def pure_blake3_digest(data: bytes) -> bytes:
    """Official-spec pure-Python BLAKE3 32-byte digest (exact match to Rust `blake3::hash`)."""
    key_words = list(_B3_IV)
    if len(data) <= 1024:
        cv, words, ctr, blen, fl = _b3_chunk_output(data, 0, key_words, 0)
        out = _b3_compress(cv, words, ctr, blen, fl | _B3_ROOT)[:8]
        return struct.pack("<8I", *out)

    cv_stack: list[list[int]] = []
    chunk_counter = 0
    pos = 0
    total = len(data)
    while total - pos > 1024:
        chunk = data[pos : pos + 1024]
        pos += 1024
        cv, words, ctr, blen, fl = _b3_chunk_output(chunk, chunk_counter, key_words, 0)
        new_cv = _b3_compress(cv, words, ctr, blen, fl)[:8]
        chunk_counter += 1
        t = chunk_counter
        while (t & 1) == 0:
            left = cv_stack.pop()
            new_cv = _b3_compress(key_words, left + new_cv, 0, 64, _B3_PARENT)[:8]
            t >>= 1
        cv_stack.append(new_cv)

    last_chunk = data[pos:]
    cv, words, ctr, blen, fl = _b3_chunk_output(last_chunk, chunk_counter, key_words, 0)
    if not cv_stack:
        out = _b3_compress(cv, words, ctr, blen, fl | _B3_ROOT)[:8]
        return struct.pack("<8I", *out)

    right_cv = _b3_compress(cv, words, ctr, blen, fl)[:8]
    while len(cv_stack) > 1:
        left = cv_stack.pop()
        right_cv = _b3_compress(key_words, left + right_cv, 0, 64, _B3_PARENT)[:8]
    left = cv_stack.pop()
    out = _b3_compress(key_words, left + right_cv, 0, 64, _B3_PARENT | _B3_ROOT)[:8]
    return struct.pack("<8I", *out)


# ---------------------------------------------------------------------------
# Public hashing & canonical serialization helpers
# ---------------------------------------------------------------------------


def canonical_json(obj: Any) -> str:
    """Deterministic compact JSON encoding for hashing and signing."""
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def blake3_hex(data: bytes) -> str:
    """Return genuine 64-character lowercase BLAKE3 hex digest (C ext if installed, else exact pure-Python)."""
    if _blake3_mod is not None:
        return str(_blake3_mod.blake3(data).hexdigest())
    return pure_blake3_digest(data).hex()


def sha256_hex(data: bytes) -> str:
    """Return 64-character lowercase SHA-256 hex digest."""
    return hashlib.sha256(data).hexdigest()


def digest_bytes(data: bytes, suite: str = "blake3") -> str:
    """Compute digest strictly under an explicit, named hash suite."""
    if suite == "blake3":
        return blake3_hex(data)
    if suite == "sha256":
        return sha256_hex(data)
    raise ValueError(f"Unsupported hash_suite: {suite!r}")


def hash_canonical(obj: Any, *, suite: str = "blake3") -> str:
    """Compute canonical digest of a JSON-serializable object under `suite`."""
    return digest_bytes(canonical_json(obj).encode("utf-8"), suite=suite)


def valid_hex_digest(raw: str | None) -> bool:
    """Validate 64-hex digest (optional `blake3:` or `sha256:` prefix)."""
    if not isinstance(raw, str):
        return False
    h = raw.removeprefix("sha256:").removeprefix("blake3:")
    if len(h) != 64:
        return False
    try:
        bytes.fromhex(h)
        return True
    except ValueError:
        return False


# ---------------------------------------------------------------------------
# Pinned Suite-Aware Kernel Signer
# ---------------------------------------------------------------------------


class KernelSigner:
    """Signs and verifies Engram events and decision receipts with pinned keys.

    - Uses real `ed25519` (`signature_suite="ed25519"`) when `cryptography` is installed.
    - Uses explicit `hmac-sha512-dev-fallback` when `cryptography` is unavailable, NEVER
      mislabeled as Ed25519.
    - Verification ALWAYS checks against pinned trusted keys (never blindly trusting an
      unverified `public_key_hex` supplied inside an untrusted receipt).
    """

    def __init__(self, secret_seed: bytes | None = None) -> None:
        if secret_seed is None:
            secret_seed = secrets.token_bytes(32)
        if len(secret_seed) != 32:
            raise ValueError("secret_seed must be exactly 32 bytes")
        self._seed = secret_seed
        self.hash_suite = "blake3"
        self._hmac_key_id = hashlib.sha256(b"engram-hmac-keyid-v2|" + secret_seed).hexdigest()
        if _HAS_ED25519 and _Ed25519PrivateKey is not None and _crypto_ser is not None:
            self._priv = _Ed25519PrivateKey.from_private_bytes(secret_seed)
            self._ed25519_pub_bytes: bytes | None = self._priv.public_key().public_bytes(
                encoding=_crypto_ser.Encoding.Raw,
                format=_crypto_ser.PublicFormat.Raw,
            )
            self.signature_suite = "ed25519"
        else:
            self._priv = None
            self._ed25519_pub_bytes = None
            self.signature_suite = "hmac-sha512-dev-fallback"

    @property
    def seed_hex(self) -> str:
        return self._seed.hex()

    @property
    def public_key_hex(self) -> str:
        if self._ed25519_pub_bytes is not None:
            return self._ed25519_pub_bytes.hex()
        return self._hmac_key_id

    @property
    def ed25519_public_key_hex(self) -> str | None:
        return self._ed25519_pub_bytes.hex() if self._ed25519_pub_bytes is not None else None

    @property
    def hmac_key_id_hex(self) -> str:
        return self._hmac_key_id

    @staticmethod
    def _signing_input(domain: str, hash_suite: str, digest_hex: str) -> bytes:
        return f"engram-sig-v2|{domain}|{hash_suite}|{digest_hex}".encode("ascii")

    def sign_digest(self, digest_hex: str, *, domain: str, hash_suite: str = "blake3") -> str:
        """Sign canonical digest with domain separation; returns 128-char lowercase hex."""
        msg = self._signing_input(domain, hash_suite, digest_hex)
        if self._priv is not None and self.signature_suite == "ed25519":
            return self._priv.sign(msg).hex()
        return hmac.digest(self._seed, msg, "sha512").hex()

    def verify_digest(
        self,
        digest_hex: str,
        signature_hex: str,
        *,
        domain: str,
        hash_suite: str,
        signature_suite: str,
        claimed_public_key_hex: str | None = None,
        trusted_ed25519_keys: Collection[str] | None = None,
    ) -> bool:
        """Verify signature strictly against pinned trusted keys for the declared suite."""
        if not isinstance(signature_hex, str) or len(signature_hex) != 128:
            return False
        if not valid_hex_digest(digest_hex):
            return False
        try:
            sig_bytes = bytes.fromhex(signature_hex)
        except ValueError:
            return False

        msg = self._signing_input(domain, hash_suite, digest_hex)

        if signature_suite == "ed25519":
            if not _HAS_ED25519 or _Ed25519PublicKey is None:
                return False
            pinned: set[str] = set()
            if self.ed25519_public_key_hex is not None:
                pinned.add(self.ed25519_public_key_hex)
            if trusted_ed25519_keys:
                pinned.update(trusted_ed25519_keys)
            if not pinned:
                return False
            if claimed_public_key_hex is None or claimed_public_key_hex not in pinned:
                return False
            try:
                pub = _Ed25519PublicKey.from_public_bytes(bytes.fromhex(claimed_public_key_hex))
                pub.verify(sig_bytes, msg)
                return True
            except Exception:
                return False

        if signature_suite == "hmac-sha512-dev-fallback":
            if claimed_public_key_hex is not None and not hmac.compare_digest(
                claimed_public_key_hex, self._hmac_key_id
            ):
                return False
            expected = hmac.digest(self._seed, msg, "sha512").hex()
            return hmac.compare_digest(expected, signature_hex)

        # Unknown signature suite -> fail closed
        return False
