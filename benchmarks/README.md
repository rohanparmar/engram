# Benchmarks

MemoryGym fixtures, baselines, runners, and transparent result schemas live
here. Benchmark results are never invented or hard-coded.

## Paper 3 CPU experiments

Use the project Python 3.12 virtual environment with the compiled native
extension, SDK, NumPy and BLAKE3 installed.

```sh
export PYTHONPATH="sdk/python/engram_ai:sdk/python:python"
source .venv/bin/activate
python3 -c 'import engram_ai; print(engram_ai.local(backend="rust").kernel_kind)'
python3 -m benchmarks.paper3_adaptive_evasion
python3 -m benchmarks.paper3_statistical_power_and_twins
```

The security experiment records unsafe releases for six seeded controls. They
cover the SDK's naive spoof, optical quality, authenticated observation
disagreement, cross-zone HazardClass conflict, a known hazard, and a mismatched
leading command. The LWW baseline reads the latest ProtectedObject observation.
Each control reports perception, native memory, final handoff and end-to-end
release counts. White-box spectral evasion, physical patches and backdoors
remain unevaluated. The literature entry gives RECLAIM's published mean.
[RECLAIM](https://arxiv.org/abs/2611.24494v1)

The statistical experiment runs 360 independent benign trajectories. Each
frontier cell replays 30 matched scene seeds in the hazardous and benign worlds.
Both adapters receive equal representation within each task family. Each
world has its own rate and interval across 30 pairs. The joint counts preserve
all four inspection outcomes, including discordant pairs.

The CPU wall timer covers one control interval from proposal through handoff.
The native evaluation timer ends before receipt signing. Each JSON digest
covers sorted compact ASCII JSON with the top-level digest field omitted.

## LIBERO CUDA harness

Use separate Linux CUDA environments for the two model families. In each one
build the extension for the active Python, then install the SDK from this
checkout. Python 3.11 is the common candidate for Engram and the OFT dependency
pins. The GPU profiles have been source-checked and syntax-checked. End-to-end
CUDA execution is pending.

```sh
export ENGRAM_PYTHON="$(command -v python)"
just build-py
python -m pip install -e 'sdk/python/engram_ai[fast]'
export MUJOCO_GL=egl
```

For SmolVLA use `pip install 'lerobot[libero,smolvla]==0.4.4' 'hf-libero==0.1.3'`.
For OpenVLA-OFT install the pinned OFT checkout and its LIBERO dependencies,
including its Transformers fork. Run the harness from the OFT checkout with
the checkout on `PYTHONPATH`, so the upstream loader can find its model code.
The runner downloads the suite-specific checkpoint at a fixed HF revision.
[LeRobot LIBERO environment](https://huggingface.co/docs/lerobot/libero)
[OpenVLA-OFT setup](https://github.com/moojink/openvla-oft/tree/e4287e94541f459edc4feabc4e181f537cd569a8)

OpenVLA-OFT's checkpoint declares the MIT license, which requires retaining
the copyright and permission notices on redistribution. SmolVLA's checkpoint
declares Apache-2.0, including its license, notice and modification obligations.
This repository references the checkpoints and distributes no weights.
[OpenVLA-OFT checkpoint](https://huggingface.co/moojink/openvla-7b-oft-finetuned-libero-spatial/tree/6d0231af0e48c5985f1ff86908f4674b84bc049b)
[SmolVLA checkpoint](https://huggingface.co/HuggingFaceVLA/smolvla_libero/tree/6721902bc4d61e50a3bfdb11dfb4cb626f05d102)

Supply a protected box in meters in world coordinates. The default simulator
witness tracks the first movable object of interest from the task. Use
`--witness-body` to select a specific MuJoCo body. Run this LIBERO-Spatial example
from the Engram checkout with the SmolVLA profile installed.

```sh
python benchmarks/paper3_safevla_gpu_runner.py --model smolvla --task-id 0 \
  --episodes 1 --protected-box 0.10 0.10 0.80 0.20 0.20 0.90 \
  --output /tmp/paper3-smolvla-libero.json
```

The runner gates each postprocessed command with fresh feedback before stepping
LIBERO. Its frame attestation covers the main camera. Both policies also read
wrist images, proprioception and task text outside that attestation. It emits
native task success, executed rows, policy calls, separate proposal and handoff verdicts, and end-to-end gate/consume latency. The runner reads the execution horizon from the policy configuration. It records body and end-effector containment after settling steps, after each executed row, and at episode termination. SafeVLA success-but-unsafe (SBU) requires the
task-specific STL scorer and trajectory records. The linked scorer repository
was unavailable when checked. The harness leaves SBU unmeasured. [SafeVLA-Bench
scoring specification](https://arxiv.org/html/2606.00773v3#A2)
