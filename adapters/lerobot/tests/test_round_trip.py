from __future__ import annotations

from dataclasses import replace
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import pyarrow as pa
import pyarrow.parquet as pq

from engram_lerobot import (
    ArtifactIntegrityError,
    DatasetFormatError,
    ImportLimits,
    LimitExceededError,
    LimitKind,
    export_exact_dataset,
    import_v3_dataset,
    robot_observation,
)


UNKNOWN_METADATA = b'{"vendor":"engram-test","future":{"enabled":true}}\n'


class LeRobotV3RoundTripTest(unittest.TestCase):
    def test_frame_fact_builds_a_registered_robot_observation(self) -> None:
        from engram.crypto import admit_event_wire
        from engram.v1 import event_pb2, robot_pb2

        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "source"
            _write_fixture(source)
            frame = import_v3_dataset(source).frames[0]

            observation = robot_observation(frame)
            payload_wire = observation.SerializeToString(deterministic=True)
            decoded = robot_pb2.RobotObservation.FromString(payload_wire)

            self.assertEqual(decoded.value, frame.value)
            self.assertEqual(decoded.value_sha256, frame.value_sha256)
            self.assertEqual(
                decoded.metadata.fields["lerobot.v3.frame_index"].string_value,
                "0",
            )

            repository = Path(__file__).resolve().parents[3]
            event = event_pb2.EventEnvelope.FromString(
                (repository / "tests/fixtures/golden_event.pb").read_bytes()
            )
            event.ClearField("content_hash")
            event.ClearField("signature")
            event.event_type = "engram.robot.observation.recorded"
            event.schema_version = "draft-0001"
            event.payload.type_url = "type.googleapis.com/engram.v1.RobotObservation"
            event.payload.value = payload_wire

            admitted = admit_event_wire(event.SerializeToString(deterministic=True))

            self.assertEqual(admitted.event.payload.value, payload_wire)

    def test_import_orders_frames_and_exact_export_retains_unknown_metadata(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            source = root / "source"
            output = root / "output"
            _write_fixture(source)
            expected_files = _file_snapshot(source)

            imported = import_v3_dataset(source)

            self.assertEqual([episode.episode_index for episode in imported.episodes], [0, 1])
            self.assertEqual(
                pa.ipc.open_stream(imported.episodes[0].value)
                .read_all()
                .to_pylist()[0]["vendor/episode_note"],
                "first",
            )
            self.assertEqual(
                [
                    (frame.episode_index, frame.frame_index, frame.source_sequence)
                    for frame in imported.frames
                ],
                [(0, 0, 0), (0, 1, 1), (1, 0, 2)],
            )
            self.assertEqual(
                [frame.evidence.row_ordinal for frame in imported.frames],
                [2, 1, 0],
            )
            first_frame = imported.frames[0]
            self.assertEqual(first_frame.observation_type, "lerobot.frame.v3")
            self.assertEqual(
                first_frame.encoding,
                "application/vnd.apache.arrow.stream;version=1;pyarrow=25.0.0",
            )
            self.assertEqual(
                first_frame.value_sha256,
                hashlib.sha256(first_frame.value).digest(),
            )
            self.assertEqual(
                pa.ipc.open_stream(first_frame.value).read_all().to_pylist(),
                [
                    {
                        "observation.state": [0.0, 0.5],
                        "action": [0.25],
                        "timestamp": 0.0,
                        "frame_index": 0,
                        "episode_index": 0,
                        "index": 0,
                        "task_index": 0,
                        "vendor.signal": "alpha",
                    }
                ],
            )
            self.assertEqual(
                first_frame.metadata,
                {
                    "lerobot.v3.data_file": "data/chunk-000/file-000.parquet",
                    "lerobot.v3.episode_index": "0",
                    "lerobot.v3.frame_index": "0",
                    "lerobot.v3.global_index": "0",
                    "lerobot.v3.row_ordinal": "2",
                },
            )

            unknown = imported.artifact("meta/vendor-extension.json")
            self.assertEqual(unknown.content, UNKNOWN_METADATA)
            self.assertEqual(
                unknown.sha256,
                bytes.fromhex("b740e13272d7fec08ee354ef898de46b496b6dca826eade46be4bb4622ecb832"),
            )

            export_exact_dataset(imported, output)

            self.assertEqual(_file_snapshot(output), expected_files)

    def test_import_rejects_an_encoded_frame_over_the_canonical_payload_budget(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "source"
            _write_fixture(source)

            with self.assertRaises(LimitExceededError) as raised:
                import_v3_dataset(source, limits=ImportLimits(max_encoded_frame_bytes=1))

            self.assertEqual(raised.exception.kind, LimitKind.ENCODED_FRAME_BYTES)

    def test_exact_export_rejects_mutated_retained_evidence(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            source = root / "source"
            _write_fixture(source)
            imported = import_v3_dataset(source)
            artifacts = (
                replace(imported.artifacts[0], content=b"mutated"),
                *imported.artifacts[1:],
            )

            with self.assertRaises(ArtifactIntegrityError):
                export_exact_dataset(replace(imported, artifacts=artifacts), root / "output")

    def test_import_rejects_episode_length_that_conflicts_with_frames(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "source"
            _write_fixture(source)
            episode_path = source / "meta/episodes/chunk-000/file-000.parquet"
            episodes = pq.read_table(episode_path)
            episodes = episodes.set_column(
                episodes.schema.get_field_index("length"),
                "length",
                pa.array([1, 3], type=pa.int64()),
            )
            pq.write_table(episodes, episode_path)

            with self.assertRaises(DatasetFormatError):
                import_v3_dataset(source)

    def test_import_rejects_an_invalid_tasks_parquet(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "source"
            _write_fixture(source)
            (source / "meta/tasks.parquet").write_bytes(b"not parquet")

            with self.assertRaises(DatasetFormatError):
                import_v3_dataset(source)


def _write_fixture(root: Path) -> None:
    (root / "meta/episodes/chunk-000").mkdir(parents=True)
    (root / "data/chunk-000").mkdir(parents=True)

    info = {
        "codebase_version": "v3.0",
        "robot_type": "mock-arm",
        "total_episodes": 2,
        "total_frames": 3,
        "total_tasks": 1,
        "chunks_size": 1000,
        "data_files_size_in_mb": 100,
        "video_files_size_in_mb": 200,
        "fps": 10,
        "splits": {"train": "0:2"},
        "data_path": "data/chunk-{chunk_index:03d}/file-{file_index:03d}.parquet",
        "video_path": None,
        "features": {
            "observation.state": {
                "dtype": "float32",
                "shape": [2],
                "names": ["joint_0", "joint_1"],
            },
            "action": {"dtype": "float32", "shape": [1], "names": ["joint_0"]},
            "vendor.signal": {"dtype": "string", "shape": [1], "names": None},
            "timestamp": {"dtype": "float32", "shape": [1], "names": None},
            "frame_index": {"dtype": "int64", "shape": [1], "names": None},
            "episode_index": {"dtype": "int64", "shape": [1], "names": None},
            "index": {"dtype": "int64", "shape": [1], "names": None},
            "task_index": {"dtype": "int64", "shape": [1], "names": None},
        },
        "vendor_extension": {"retained": True, "revision": 7},
    }
    (root / "meta/info.json").write_text(
        json.dumps(info, ensure_ascii=False, indent=4) + "\n",
        encoding="utf-8",
    )
    (root / "meta/stats.json").write_bytes(b'{"observation.state":{"mean":[0.5,1.0]}}\n')
    (root / "meta/vendor-extension.json").write_bytes(UNKNOWN_METADATA)

    tasks = pa.table({"task_index": pa.array([0], type=pa.int64()), "task": ["pick"]})
    tasks = tasks.replace_schema_metadata(
        {
            b"pandas": json.dumps(
                {
                    "index_columns": ["task"],
                    "column_indexes": [],
                    "columns": [
                        {
                            "name": "task_index",
                            "field_name": "task_index",
                            "pandas_type": "int64",
                            "numpy_type": "int64",
                            "metadata": None,
                        },
                        {
                            "name": "task",
                            "field_name": "task",
                            "pandas_type": "unicode",
                            "numpy_type": "object",
                            "metadata": None,
                        },
                    ],
                    "creator": {"library": "pyarrow", "version": "25.0.0"},
                    "pandas_version": "2.3.3",
                },
                separators=(",", ":"),
            ).encode("utf-8")
        }
    )
    pq.write_table(tasks, root / "meta/tasks.parquet")
    pq.write_table(
        pa.table(
            {
                "episode_index": pa.array([1, 0], type=pa.int64()),
                "tasks": pa.array([["pick"], ["pick"]], type=pa.list_(pa.string())),
                "length": pa.array([1, 2], type=pa.int64()),
                "data/chunk_index": pa.array([0, 0], type=pa.int64()),
                "data/file_index": pa.array([0, 0], type=pa.int64()),
                "dataset_from_index": pa.array([2, 0], type=pa.int64()),
                "dataset_to_index": pa.array([3, 2], type=pa.int64()),
                "vendor/episode_note": ["second", "first"],
            }
        ),
        root / "meta/episodes/chunk-000/file-000.parquet",
    )
    pq.write_table(
        pa.table(
            {
                "observation.state": pa.array(
                    [[2.0, 2.5], [1.0, 1.5], [0.0, 0.5]],
                    type=pa.list_(pa.float32(), 2),
                ),
                "action": pa.array([[2.25], [1.25], [0.25]], type=pa.list_(pa.float32(), 1)),
                "timestamp": pa.array([0.0, 0.1, 0.0], type=pa.float32()),
                "frame_index": pa.array([0, 1, 0], type=pa.int64()),
                "episode_index": pa.array([1, 0, 0], type=pa.int64()),
                "index": pa.array([2, 1, 0], type=pa.int64()),
                "task_index": pa.array([0, 0, 0], type=pa.int64()),
                "vendor.signal": ["omega", "beta", "alpha"],
            }
        ),
        root / "data/chunk-000/file-000.parquet",
    )


def _file_snapshot(root: Path) -> dict[str, bytes]:
    return {
        path.relative_to(root).as_posix(): path.read_bytes()
        for path in sorted(root.rglob("*"))
        if path.is_file()
    }


if __name__ == "__main__":
    unittest.main()
