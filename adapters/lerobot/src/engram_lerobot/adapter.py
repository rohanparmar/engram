from __future__ import annotations

from dataclasses import dataclass
from enum import Enum
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import tempfile
from types import MappingProxyType
from typing import TYPE_CHECKING, Any, Mapping

import pyarrow as pa
import pyarrow.parquet as pq
from google.protobuf.struct_pb2 import Struct

if TYPE_CHECKING:
    from engram.v1.robot_pb2 import RobotObservation


CONTRACT_VERSION = "v3.0"
# Official LeRobot v0.6.1 tag resolved from its first-party Git ref.
CONTRACT_REVISION = "lerobot-v0.6.1@7e241bd630a3719a56157a497ce5d08f244784f1"
PYARROW_VERSION = "25.0.0"
FRAME_ENCODING = f"application/vnd.apache.arrow.stream;version=1;pyarrow={PYARROW_VERSION}"
OBSERVATION_TYPE = "lerobot.frame.v3"
MAX_OBSERVATION_TEXT_BYTES = 128
MAX_OBSERVATION_VALUE_BYTES = 65_536
MAX_METADATA_ENTRIES = 4_096
DATA_PATH = "data/chunk-{chunk_index:03d}/file-{file_index:03d}.parquet"
VIDEO_PATH = "videos/{video_key}/chunk-{chunk_index:03d}/file-{file_index:03d}.mp4"
EPISODE_FILE = re.compile(r"meta/episodes/chunk-\d{3,}/file-\d{3,}\.parquet\Z")
DATA_FILE = re.compile(r"data/chunk-\d{3,}/file-\d{3,}\.parquet\Z")


class AdapterError(Exception):
    """Base class for caller-visible adapter failures."""


class DatasetFormatError(AdapterError):
    """The source does not satisfy the pinned LeRobotDataset v3 contract."""


class ArtifactIntegrityError(AdapterError):
    """Retained Evidence bytes no longer match their recorded digest."""


class ExportConflictError(AdapterError):
    """Exact export would overwrite an existing target."""


class RuntimeDependencyError(AdapterError):
    """The runtime cannot produce the adapter's pinned representation."""


class CanonicalBridgeError(AdapterError):
    """A Frame fact cannot satisfy the registered RobotObservation schema."""


class LimitKind(Enum):
    FILE_COUNT = "file_count"
    FILE_BYTES = "file_bytes"
    TOTAL_BYTES = "total_bytes"
    FRAME_COUNT = "frame_count"
    ENCODED_FRAME_BYTES = "encoded_frame_bytes"


class LimitExceededError(AdapterError):
    def __init__(self, kind: LimitKind) -> None:
        self.kind = kind
        super().__init__(f"LeRobot import limit exceeded: {kind.value}")


@dataclass(frozen=True)
class ImportLimits:
    # ponytail: exact-source bytes stay in memory for the bounded candidate; move them
    # to an Edge content-addressed store before admitting production-scale video sets.
    max_files: int = 4_096
    max_file_bytes: int = 67_108_864
    max_total_bytes: int = 268_435_456
    max_frames: int = 1_000_000
    max_encoded_frame_bytes: int = MAX_OBSERVATION_VALUE_BYTES

    def __post_init__(self) -> None:
        if any(
            value <= 0
            for value in (
                self.max_files,
                self.max_file_bytes,
                self.max_total_bytes,
                self.max_frames,
                self.max_encoded_frame_bytes,
            )
        ):
            raise ValueError("all LeRobot import limits must be positive")
        if self.max_encoded_frame_bytes > MAX_OBSERVATION_VALUE_BYTES:
            raise ValueError("encoded frame limit cannot exceed the registered schema limit")


@dataclass(frozen=True)
class DatasetArtifact:
    relative_path: str
    sha256: bytes
    content: bytes

    @property
    def byte_length(self) -> int:
        return len(self.content)


@dataclass(frozen=True)
class EvidenceLocator:
    artifact_sha256: bytes
    relative_path: str
    row_ordinal: int


@dataclass(frozen=True)
class ImportedEpisode:
    episode_index: int
    length: int
    dataset_from_index: int
    dataset_to_index: int
    data_file: str
    encoding: str
    value: bytes
    value_sha256: bytes
    evidence: EvidenceLocator


@dataclass(frozen=True)
class FrameFact:
    episode_index: int
    frame_index: int
    global_index: int
    source_sequence: int
    observation_type: str
    encoding: str
    value: bytes
    value_sha256: bytes
    metadata: Mapping[str, str]
    evidence: EvidenceLocator


@dataclass(frozen=True)
class ImportedDataset:
    contract_version: str
    contract_revision: str
    dataset_sha256: bytes
    info: Mapping[str, Any]
    artifacts: tuple[DatasetArtifact, ...]
    episodes: tuple[ImportedEpisode, ...]
    frames: tuple[FrameFact, ...]

    def artifact(self, relative_path: str) -> DatasetArtifact:
        for artifact in self.artifacts:
            if artifact.relative_path == relative_path:
                return artifact
        raise KeyError(relative_path)


@dataclass(frozen=True)
class _LocatedRow:
    artifact: DatasetArtifact
    table: pa.Table
    row_ordinal: int
    episode_index: int
    frame_index: int | None = None
    global_index: int | None = None


def robot_observation(frame: FrameFact) -> RobotObservation:
    """Build the registered canonical payload for one imported Frame fact."""

    from engram.v1 import robot_pb2

    if not _bounded_printable_ascii(frame.observation_type, MAX_OBSERVATION_TEXT_BYTES):
        raise CanonicalBridgeError("invalid RobotObservation observation_type")
    if not _bounded_printable_ascii(frame.encoding, MAX_OBSERVATION_TEXT_BYTES):
        raise CanonicalBridgeError("invalid RobotObservation encoding")
    if not frame.value or len(frame.value) > MAX_OBSERVATION_VALUE_BYTES:
        raise CanonicalBridgeError("invalid RobotObservation value size")
    if len(frame.value_sha256) != 32 or _sha256(frame.value) != frame.value_sha256:
        raise CanonicalBridgeError("RobotObservation value digest mismatch")
    if len(frame.metadata) > MAX_METADATA_ENTRIES or any(
        not isinstance(key, str) or not isinstance(value, str)
        for key, value in frame.metadata.items()
    ):
        raise CanonicalBridgeError("invalid RobotObservation metadata")

    metadata = Struct()
    metadata.update(dict(frame.metadata))
    return robot_pb2.RobotObservation(
        observation_type=frame.observation_type,
        encoding=frame.encoding,
        value=frame.value,
        value_sha256=frame.value_sha256,
        metadata=metadata,
    )


def import_v3_dataset(
    source: str | os.PathLike[str],
    *,
    limits: ImportLimits | None = None,
) -> ImportedDataset:
    """Verify and import one bounded local LeRobotDataset v3 tree."""

    if pa.__version__ != PYARROW_VERSION:
        raise RuntimeDependencyError("LeRobot adapter requires PyArrow 25.0.0")
    effective_limits = limits or ImportLimits()
    source_path = Path(source)
    if source_path.is_symlink() or not source_path.is_dir():
        raise DatasetFormatError("source must be a non-symlink directory")

    artifacts = _read_artifacts(source_path, effective_limits)
    by_path = {artifact.relative_path: artifact for artifact in artifacts}
    info_artifact = _required_artifact(by_path, "meta/info.json")
    tasks_artifact = _required_artifact(by_path, "meta/tasks.parquet")
    info = _load_info(info_artifact)
    _validate_tasks(tasks_artifact, info)

    episode_rows = _load_rows(artifacts, EPISODE_FILE, "episode_index")
    frame_rows = _load_frame_rows(artifacts, effective_limits)
    episodes = _build_episodes(episode_rows)
    frames = _build_frames(frame_rows, effective_limits)
    _validate_relational_metadata(info, episodes, frames)

    return ImportedDataset(
        contract_version=CONTRACT_VERSION,
        contract_revision=CONTRACT_REVISION,
        dataset_sha256=_artifact_manifest_sha256(artifacts),
        info=MappingProxyType(info),
        artifacts=artifacts,
        episodes=episodes,
        frames=frames,
    )


def export_exact_dataset(dataset: ImportedDataset, target: str | os.PathLike[str]) -> None:
    """Reconstruct the retained source files without rewriting their bytes."""

    target_path = Path(target)
    if target_path.exists() or target_path.is_symlink():
        raise ExportConflictError("exact export target already exists")
    if _artifact_manifest_sha256(dataset.artifacts) != dataset.dataset_sha256:
        raise ArtifactIntegrityError("dataset artifact manifest digest mismatch")

    target_path.parent.mkdir(parents=True, exist_ok=True)
    staging = Path(tempfile.mkdtemp(prefix=f".{target_path.name}.engram-", dir=target_path.parent))
    try:
        for artifact in dataset.artifacts:
            _validate_artifact(artifact)
            destination = staging.joinpath(*PurePosixPath(artifact.relative_path).parts)
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(artifact.content)
        staging.replace(target_path)
    except BaseException:
        shutil.rmtree(staging, ignore_errors=True)
        raise


def _read_artifacts(root: Path, limits: ImportLimits) -> tuple[DatasetArtifact, ...]:
    artifacts: list[DatasetArtifact] = []
    total_bytes = 0
    for current, directory_names, file_names in os.walk(root, followlinks=False):
        current_path = Path(current)
        directory_names.sort()
        file_names.sort()
        for name in tuple(directory_names):
            if (current_path / name).is_symlink():
                raise DatasetFormatError("source contains a symlink")
        for name in file_names:
            path = current_path / name
            if path.is_symlink() or not path.is_file():
                raise DatasetFormatError("source contains a non-regular file")
            if len(artifacts) >= limits.max_files:
                raise LimitExceededError(LimitKind.FILE_COUNT)
            declared_size = path.stat().st_size
            if declared_size > limits.max_file_bytes:
                raise LimitExceededError(LimitKind.FILE_BYTES)
            content = path.read_bytes()
            if len(content) != declared_size:
                raise ArtifactIntegrityError("source artifact changed while being read")
            total_bytes += len(content)
            if total_bytes > limits.max_total_bytes:
                raise LimitExceededError(LimitKind.TOTAL_BYTES)
            relative_path = path.relative_to(root).as_posix()
            _validated_relative_path(relative_path)
            artifacts.append(
                DatasetArtifact(
                    relative_path=relative_path,
                    sha256=_sha256(content),
                    content=content,
                )
            )
    artifacts.sort(key=lambda artifact: artifact.relative_path.encode("utf-8"))
    return tuple(artifacts)


def _required_artifact(
    artifacts: Mapping[str, DatasetArtifact], relative_path: str
) -> DatasetArtifact:
    try:
        return artifacts[relative_path]
    except KeyError as error:
        raise DatasetFormatError(
            f"required LeRobot v3 artifact is missing: {relative_path}"
        ) from error


def _load_info(artifact: DatasetArtifact) -> dict[str, Any]:
    try:
        info = json.loads(artifact.content)
    except (UnicodeDecodeError, json.JSONDecodeError) as error:
        raise DatasetFormatError("meta/info.json is not valid UTF-8 JSON") from error
    if not isinstance(info, dict):
        raise DatasetFormatError("meta/info.json must contain an object")
    if info.get("codebase_version") != CONTRACT_VERSION:
        raise DatasetFormatError("unsupported LeRobot codebase_version")
    if info.get("data_path") != DATA_PATH:
        raise DatasetFormatError("unsupported LeRobot data_path template")
    if info.get("video_path") not in (None, VIDEO_PATH):
        raise DatasetFormatError("unsupported LeRobot video_path template")
    if not isinstance(info.get("features"), dict):
        raise DatasetFormatError("LeRobot features must be an object")
    for field in ("total_episodes", "total_frames", "total_tasks"):
        _nonnegative_int(info.get(field), f"info.{field}")
    return info


def _validate_tasks(artifact: DatasetArtifact, info: Mapping[str, Any]) -> None:
    table = _read_parquet(artifact)
    _require_columns(table, ("task_index",))
    task_indices = [_table_int(table, "task_index", row) for row in range(table.num_rows)]
    if sorted(task_indices) != list(range(len(task_indices))):
        raise DatasetFormatError("LeRobot task_index values must be contiguous from zero")
    if info["total_tasks"] != len(task_indices):
        raise DatasetFormatError("info.total_tasks does not match tasks metadata")


def _load_rows(
    artifacts: tuple[DatasetArtifact, ...], pattern: re.Pattern[str], index_column: str
) -> list[_LocatedRow]:
    rows: list[_LocatedRow] = []
    for artifact in artifacts:
        if pattern.fullmatch(artifact.relative_path) is None:
            continue
        table = _read_parquet(artifact)
        _require_columns(table, (index_column,))
        for row_ordinal in range(table.num_rows):
            rows.append(
                _LocatedRow(
                    artifact=artifact,
                    table=table,
                    row_ordinal=row_ordinal,
                    episode_index=_table_int(table, index_column, row_ordinal),
                )
            )
    if not rows:
        raise DatasetFormatError("LeRobot dataset has no episode metadata rows")
    return rows


def _load_frame_rows(
    artifacts: tuple[DatasetArtifact, ...], limits: ImportLimits
) -> list[_LocatedRow]:
    rows: list[_LocatedRow] = []
    for artifact in artifacts:
        if DATA_FILE.fullmatch(artifact.relative_path) is None:
            continue
        table = _read_parquet(artifact)
        _require_columns(table, ("episode_index", "frame_index", "index"))
        for row_ordinal in range(table.num_rows):
            if len(rows) >= limits.max_frames:
                raise LimitExceededError(LimitKind.FRAME_COUNT)
            rows.append(
                _LocatedRow(
                    artifact=artifact,
                    table=table,
                    row_ordinal=row_ordinal,
                    episode_index=_table_int(table, "episode_index", row_ordinal),
                    frame_index=_table_int(table, "frame_index", row_ordinal),
                    global_index=_table_int(table, "index", row_ordinal),
                )
            )
    if not rows:
        raise DatasetFormatError("LeRobot dataset has no frame rows")
    return rows


def _build_episodes(rows: list[_LocatedRow]) -> tuple[ImportedEpisode, ...]:
    rows.sort(key=lambda row: row.episode_index)
    if len({row.episode_index for row in rows}) != len(rows):
        raise DatasetFormatError("LeRobot episode_index values must be unique")
    episodes: list[ImportedEpisode] = []
    for row in rows:
        _require_columns(
            row.table,
            (
                "length",
                "dataset_from_index",
                "dataset_to_index",
                "data/chunk_index",
                "data/file_index",
            ),
        )
        length = _table_int(row.table, "length", row.row_ordinal)
        dataset_from_index = _table_int(row.table, "dataset_from_index", row.row_ordinal)
        dataset_to_index = _table_int(row.table, "dataset_to_index", row.row_ordinal)
        if dataset_to_index - dataset_from_index != length:
            raise DatasetFormatError("episode dataset range does not match its length")
        chunk_index = _table_int(row.table, "data/chunk_index", row.row_ordinal)
        file_index = _table_int(row.table, "data/file_index", row.row_ordinal)
        value = _encode_row(row.table, row.row_ordinal)
        episodes.append(
            ImportedEpisode(
                episode_index=row.episode_index,
                length=length,
                dataset_from_index=dataset_from_index,
                dataset_to_index=dataset_to_index,
                data_file=DATA_PATH.format(chunk_index=chunk_index, file_index=file_index),
                encoding=FRAME_ENCODING,
                value=value,
                value_sha256=_sha256(value),
                evidence=_evidence_locator(row),
            )
        )
    return tuple(episodes)


def _build_frames(rows: list[_LocatedRow], limits: ImportLimits) -> tuple[FrameFact, ...]:
    rows.sort(
        key=lambda row: (
            row.episode_index,
            _present_int(row.frame_index),
            _present_int(row.global_index),
            row.artifact.relative_path.encode("utf-8"),
            row.row_ordinal,
        )
    )
    identities = [(row.episode_index, row.frame_index) for row in rows]
    if len(set(identities)) != len(identities):
        raise DatasetFormatError("LeRobot episode/frame identities must be unique")
    global_indices = [row.global_index for row in rows]
    if len(set(global_indices)) != len(global_indices):
        raise DatasetFormatError("LeRobot global frame indices must be unique")

    frames: list[FrameFact] = []
    for source_sequence, row in enumerate(rows):
        frame_index = _present_int(row.frame_index)
        global_index = _present_int(row.global_index)
        value = _encode_row(row.table, row.row_ordinal)
        if len(value) > limits.max_encoded_frame_bytes:
            raise LimitExceededError(LimitKind.ENCODED_FRAME_BYTES)
        metadata = MappingProxyType(
            {
                "lerobot.v3.data_file": row.artifact.relative_path,
                "lerobot.v3.episode_index": str(row.episode_index),
                "lerobot.v3.frame_index": str(frame_index),
                "lerobot.v3.global_index": str(global_index),
                "lerobot.v3.row_ordinal": str(row.row_ordinal),
            }
        )
        frames.append(
            FrameFact(
                episode_index=row.episode_index,
                frame_index=frame_index,
                global_index=global_index,
                source_sequence=source_sequence,
                observation_type=OBSERVATION_TYPE,
                encoding=FRAME_ENCODING,
                value=value,
                value_sha256=_sha256(value),
                metadata=metadata,
                evidence=_evidence_locator(row),
            )
        )
    return tuple(frames)


def _validate_relational_metadata(
    info: Mapping[str, Any],
    episodes: tuple[ImportedEpisode, ...],
    frames: tuple[FrameFact, ...],
) -> None:
    if info["total_episodes"] != len(episodes):
        raise DatasetFormatError("info.total_episodes does not match episode metadata")
    if info["total_frames"] != len(frames):
        raise DatasetFormatError("info.total_frames does not match frame data")
    episode_indices = {episode.episode_index for episode in episodes}
    if any(frame.episode_index not in episode_indices for frame in frames):
        raise DatasetFormatError("frame references an unknown episode_index")
    for episode in episodes:
        episode_frames = [frame for frame in frames if frame.episode_index == episode.episode_index]
        if len(episode_frames) != episode.length:
            raise DatasetFormatError("episode length does not match its frame rows")
        if [frame.frame_index for frame in episode_frames] != list(range(episode.length)):
            raise DatasetFormatError("episode frame_index values are not contiguous from zero")
        if [frame.global_index for frame in episode_frames] != list(
            range(episode.dataset_from_index, episode.dataset_to_index)
        ):
            raise DatasetFormatError("episode global frame range does not match its frame rows")
        if any(frame.evidence.relative_path != episode.data_file for frame in episode_frames):
            raise DatasetFormatError("episode metadata points to a different data file")


def _read_parquet(artifact: DatasetArtifact) -> pa.Table:
    try:
        return pq.read_table(pa.BufferReader(artifact.content))
    except (pa.ArrowException, OSError) as error:
        raise DatasetFormatError("LeRobot Parquet artifact could not be decoded") from error


def _require_columns(table: pa.Table, names: tuple[str, ...]) -> None:
    missing = set(names) - set(table.column_names)
    if missing:
        raise DatasetFormatError("LeRobot Parquet artifact is missing required columns")


def _table_int(table: pa.Table, column: str, row_ordinal: int) -> int:
    return _nonnegative_int(table[column][row_ordinal].as_py(), f"Parquet {column}")


def _nonnegative_int(value: object, field: str) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise DatasetFormatError(f"{field} must be a non-negative integer")
    return value


def _present_int(value: int | None) -> int:
    if value is None:
        raise AssertionError("validated frame integer is absent")
    return value


def _encode_row(table: pa.Table, row_ordinal: int) -> bytes:
    row = table.slice(row_ordinal, 1).combine_chunks()
    sink = pa.BufferOutputStream()
    with pa.ipc.new_stream(sink, row.schema) as writer:
        writer.write_table(row)
    return sink.getvalue().to_pybytes()


def _evidence_locator(row: _LocatedRow) -> EvidenceLocator:
    return EvidenceLocator(
        artifact_sha256=row.artifact.sha256,
        relative_path=row.artifact.relative_path,
        row_ordinal=row.row_ordinal,
    )


def _artifact_manifest_sha256(artifacts: tuple[DatasetArtifact, ...]) -> bytes:
    manifest = [
        {
            "byte_length": artifact.byte_length,
            "relative_path": artifact.relative_path,
            "sha256": artifact.sha256.hex(),
        }
        for artifact in artifacts
    ]
    encoded = json.dumps(manifest, ensure_ascii=True, separators=(",", ":")).encode("ascii")
    return _sha256(b"engram.lerobot.v3.artifact-manifest\x00" + encoded)


def _validate_artifact(artifact: DatasetArtifact) -> None:
    _validated_relative_path(artifact.relative_path)
    if _sha256(artifact.content) != artifact.sha256:
        raise ArtifactIntegrityError("retained Evidence artifact digest mismatch")


def _validated_relative_path(relative_path: str) -> PurePosixPath:
    path = PurePosixPath(relative_path)
    if (
        not relative_path
        or path.is_absolute()
        or any(part in ("", ".", "..") for part in path.parts)
    ):
        raise DatasetFormatError("artifact path is not a safe relative path")
    return path


def _bounded_printable_ascii(value: str, maximum: int) -> bool:
    try:
        encoded = value.encode("ascii")
    except UnicodeEncodeError:
        return False
    return (
        0 < len(encoded) <= maximum
        and all(0x20 <= byte <= 0x7E for byte in encoded)
        and not value.startswith(" ")
        and not value.endswith(" ")
    )


def _sha256(content: bytes) -> bytes:
    return hashlib.sha256(content).digest()
