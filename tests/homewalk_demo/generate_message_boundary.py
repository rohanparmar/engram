#!/usr/bin/env python3
"""Build disposable message-count data using the existing synthetic MCAP writer.

No real-world or third-party bytes are introduced. The original fixture and its
generator remain unchanged; only this process's synthetic message input varies.
"""

import importlib.util
from pathlib import Path
import sys


def main() -> None:
    message_count = int(sys.argv[2])
    assert message_count in (11, 1_025)
    generator_path = (
        Path(__file__).resolve().parents[2] / "adapters/mcap/fixtures/generate_synthetic_fixture.py"
    )
    spec = importlib.util.spec_from_file_location("synthetic_mcap", generator_path)
    assert spec is not None and spec.loader is not None
    generator = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(generator)
    generator.MESSAGES = tuple(
        {
            "channel_id": 1,
            "sequence": sequence,
            "log_time_ns": 1_700_000_000_000_000_101,
            "publish_time_ns": 1_700_000_000_000_000_001,
            "data": {"sample": sequence, "source": "camera"},
        }
        for sequence in range(message_count)
    )
    fixture, facts = generator.build_fixture()
    assert len(facts["messages_file_order"]) == message_count
    Path(sys.argv[1]).write_bytes(fixture)


if __name__ == "__main__":
    main()
