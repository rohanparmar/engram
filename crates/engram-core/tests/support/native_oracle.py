"""Run the existing independent oracle with the Rust crate's retained fixture bytes."""
import runpy
import sys
from pathlib import Path

crate = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(crate.parents[1] / "tests/homewalk_demo"))
import generate_native_index_vectors

generate_native_index_vectors.FIXTURES = crate / "fixtures/homewalk/v1/fixtures"
if __name__ == "__main__":
    sys.argv.pop(0)
    runpy.run_module(sys.argv[0], run_name="__main__")
