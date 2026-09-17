from pathlib import Path
import hashlib
import json
import os
import subprocess
import time
import sys

root = Path("tests/swarm/assembly/evidence/final-geometry-v2")
root.mkdir(parents=True, exist_ok=True)
files = [
    "python/engram_swarm/controllers/assembly.py",
    "python/engram_swarm/controllers/manipulation.py",
    "python/engram_swarm/sim/construction.py",
    "python/engram_swarm/sim/mechanisms.py",
    "python/engram_swarm/sim/world.py",
    "tests/swarm/mechanisms/test_mechanisms.py",
    "tests/swarm/mechanisms/test_world_mechanisms.py",
    "tests/swarm/mechanisms/test_cooperative.py",
    "tests/swarm/physics/test_construction.py",
    "demo/swarm/robots/mechanisms-v1.json",
] + [str(p) for p in sorted(Path("tests/swarm/assembly").glob("*.py"))]
name, *suites = sys.argv[1:]
cmd = [".venv/bin/python", "-m", "unittest", *suites]
pre = {f: hashlib.sha256(Path(f).read_bytes()).hexdigest() for f in files}
env = {**os.environ, "PYTHONPATH": "python:.", "PYTHONUNBUFFERED": "1"}
if name == "assembly":
    env["ENGRAM_SWARM_ASSEMBLY_TRACE_DIR"] = str((root / "trajectories").resolve())
t = time.monotonic()
result = subprocess.run(cmd, capture_output=True, text=True, env=env)
(root / f"{name}.stdout").write_text(result.stdout)
(root / f"{name}.stderr").write_text(result.stderr)
(root / f"{name}.json").write_text(
    json.dumps(
        {
            "argv": cmd,
            "environment": {
                k: v
                for k, v in env.items()
                if k in ("PYTHONPATH", "ENGRAM_SWARM_ASSEMBLY_TRACE_DIR")
            },
            "exit_code": result.returncode,
            "duration_s": time.monotonic() - t,
            "pre_sha256": pre,
            "post_sha256": {f: hashlib.sha256(Path(f).read_bytes()).hexdigest() for f in files},
        },
        indent=2,
    )
    + "\n"
)
print(result.stderr)
raise SystemExit(result.returncode)
