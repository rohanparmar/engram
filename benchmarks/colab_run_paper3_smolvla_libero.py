"""Build Engram and run the paired Paper 3 simulation on Linux Colab CUDA."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from importlib import metadata

ROOT = Path(__file__).resolve().parents[1]
# Common goal plate region in the ten spatial BDDLs, extended above the tabletop.
GOAL_BOX = (0.02, 0.15, 0.90, 0.10, 0.25, 1.06)
CACHE = Path.home() / ".cache" / "engram-paper3"
VENV = CACHE / "smolvla-py312"
PYTHON = VENV / "bin/python"
HEADLESS_CV = "opencv-python-headless==4.12.0.88"
OTHER_CV = ("opencv-python", "opencv-contrib-python", "opencv-contrib-python-headless")


def run(*args, **kwargs):
    return subprocess.run([str(a) for a in args], cwd=ROOT, check=True, **kwargs)


def install(wheel_dir):
    if not PYTHON.exists():
        if sys.version_info[:2] == (3, 12):
            run(sys.executable, "-m", "venv", VENV)
        else:
            uv = shutil.which("uv")
            if uv is None:
                run(sys.executable, "-m", "pip", "install", "--target", wheel_dir, "uv==0.9.18")
                uv = Path(wheel_dir) / "bin/uv"
            run(uv, "venv", "--seed", "--python", "3.12", VENV)
    os.environ["VIRTUAL_ENV"] = str(VENV)
    cargo_bin = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "bin"
    os.environ["PATH"] = os.pathsep.join((str(VENV / "bin"), str(cargo_bin), os.environ["PATH"]))
    os.environ["PYO3_PYTHON"] = str(PYTHON)
    os.environ.setdefault("CARGO_BUILD_JOBS", "2")
    if not shutil.which("rustup"):
        installer = Path(wheel_dir) / "rustup-init.sh"
        run(
            "curl",
            "--fail",
            "--location",
            "--retry",
            "3",
            "--proto",
            "=https",
            "https://sh.rustup.rs",
            "--output",
            installer,
        )
        run("sh", installer, "-y", "--no-modify-path", "--default-toolchain", "none")
    run("cargo", "--version")  # rustup resolves the checkout's rust-toolchain.toml
    pip = (PYTHON, "-m", "pip", "install", "--disable-pip-version-check")
    run(*pip, "maturin==1.16.0", "cmake==3.31.6")
    native_bin = run(
        PYTHON,
        "-I",
        "-c",
        "import cmake; print(cmake.CMAKE_BIN_DIR)",
        capture_output=True,
        text=True,
    ).stdout.strip()
    os.environ["PATH"] = os.pathsep.join((native_bin, os.environ["PATH"]))
    if shutil.which("cmake") != str(Path(native_bin) / "cmake"):
        raise RuntimeError("pip build isolation requires the native CMake executable")
    run("cmake", "--version")
    run(
        PYTHON,
        "-m",
        "maturin",
        "build",
        "--release",
        "--locked",
        "--compatibility",
        "linux",
        "--manifest-path",
        ROOT / "crates/engram-py/Cargo.toml",
        "--interpreter",
        PYTHON,
        "--out",
        wheel_dir,
    )
    (wheel,) = Path(wheel_dir).glob("engram_py-*.whl")
    run(*pip, "--force-reinstall", "--no-deps", wheel)
    run(
        *pip,
        "--index-url",
        "https://download.pytorch.org/whl/cu126",
        "torch==2.7.1",
        "torchvision==0.22.1",
        "torchcodec==0.4.0",
    )
    run(
        *pip,
        "numpy==2.1.3",
        HEADLESS_CV,
        "mujoco==3.3.2",
        "robosuite==1.4.0",
        "hf-libero==0.1.3",
        "lerobot[libero,smolvla]==0.4.4",
        f"{ROOT / 'sdk/python/engram_ai'}[fast]",
    )
    # hf-libero and robosuite declare the GUI distribution. Check the resolved
    # graph first, then repair their shared cv2 namespace with the headless wheel.
    run(PYTHON, "-m", "pip", "check")
    run(PYTHON, "-m", "pip", "uninstall", "-y", *OTHER_CV, "opencv-python-headless")
    run(*pip, "--no-deps", HEADLESS_CV)


def check_headless_cv():
    import cv2
    import numpy as np

    providers = {dist.metadata["Name"].lower() for dist in metadata.distributions()}
    if (
        providers.intersection(OTHER_CV)
        or metadata.version("opencv-python-headless") != "4.12.0.88"
    ):
        raise RuntimeError("expected a single pinned opencv-python-headless provider")
    if not cv2.version.headless:
        raise RuntimeError("cv2 was imported from a non-headless wheel")
    bgr = np.array([[[0, 0, 255]]], dtype=np.uint8)
    if cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB).tolist() != [[[255, 0, 0]]]:
        raise RuntimeError("headless cv2 color conversion failed")


def preflight():
    """Executed inside the benchmark environment with EGL selected before import."""
    import engram_ai
    import mujoco
    import numpy as np
    import torch
    from benchmarks.paper3_safevla_gpu_runner import load_verified_task, reset_simulator
    from engram_ai._native import load_native_module
    from huggingface_hub import snapshot_download
    import libero.libero as libero
    from libero.libero import benchmark

    check_headless_cv()

    # hf-libero prefers assets beside the installed package. Keep its default,
    # unversioned global cache out of this pinned experiment.
    snapshot_download(
        repo_id="lerobot/libero-assets",
        repo_type="dataset",
        revision=os.environ["ENGRAM_LIBERO_ASSETS_REVISION"],
        local_dir=Path(libero.__file__).parent / "assets",
    )
    from libero.libero.envs import OffScreenRenderEnv

    with engram_ai.EngramClient(backend="rust") as client:
        module = load_native_module()
        binary = Path(getattr(module, "_engram_native", module).__file__).resolve()
        if (
            client.kernel_kind != "rust-pyo3"
            or binary.suffix != ".so"
            or not binary.is_relative_to(Path(sys.prefix).resolve())
        ):
            raise RuntimeError(f"expected installed Linux rust-pyo3 extension, got {binary}")
        print(f"Native kernel {binary}", flush=True)
    if not torch.cuda.is_available() or torch.ones(1, device="cuda").item() != 1:
        raise RuntimeError("CUDA tensor preflight failed")
    if mujoco.GLContext.__module__ != "mujoco.egl":
        raise RuntimeError(f"unexpected MuJoCo renderer {mujoco.GLContext.__module__}")
    suite = benchmark.get_benchmark_dict()["libero_spatial"]()
    if suite.n_tasks != 10:
        raise RuntimeError(f"expected ten LIBERO-Spatial tasks, found {suite.n_tasks}")
    with TemporaryDirectory(prefix="paper3-bddl-") as scratch:
        bddl, states, _ = load_verified_task(suite.get_task(0), scratch)
        env = OffScreenRenderEnv(bddl_file_name=str(bddl), camera_heights=256, camera_widths=256)
        try:
            env.seed(0)
            reset_simulator(env)
            obs = env.set_init_state(states[0])
            for name in ("agentview_image", "robot0_eye_in_hand_image"):
                rgb = obs[name]
                if rgb.shape != (256, 256, 3) or rgb.dtype != np.uint8 or np.ptp(rgb) == 0:
                    raise RuntimeError(f"invalid EGL capture from {name}")
        finally:
            env.close()
    print(
        f"LIBERO rendered both cameras with EGL on CUDA host {torch.cuda.get_device_name()}",
        flush=True,
    )


def print_sealed_report(path):
    raw = path.read_text(encoding="utf-8")
    report = json.loads(raw)
    expected = report.pop("content_sha256")
    canonical = json.dumps(
        report, sort_keys=True, separators=(",", ":"), ensure_ascii=True, allow_nan=False
    )
    if hashlib.sha256(canonical.encode("ascii")).hexdigest() != expected:
        raise ValueError("GPU evidence content digest mismatch")
    print("===ENGRAM_PAPER3_GPU_JSON_START===")
    print(raw.rstrip())
    print("===ENGRAM_PAPER3_GPU_JSON_END===")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--episodes", type=int, default=10, help="number of matched task/state pairs"
    )
    parser.add_argument("--max-steps", type=int, default=220)
    parser.add_argument("--seed", type=int, default=7)
    parser.add_argument("--protected-box", nargs=6, type=float, default=GOAL_BOX, metavar="XYZ")
    parser.add_argument(
        "--clear-box", nargs=6, type=float, metavar="XYZ", help="off-goal control box"
    )
    parser.add_argument("--output", type=Path, default=Path("paper3_smolvla_libero_gpu.json"))
    args = parser.parse_args()
    if min(args.episodes, args.max_steps) < 1:
        parser.error("episodes and max-steps must be positive")
    if (
        platform.system() != "Linux"
        or platform.machine() != "x86_64"
        or not shutil.which("nvidia-smi")
    ):
        parser.error("select a Linux x86_64 Colab GPU runtime with nvidia-smi")
    run("nvidia-smi")
    os.environ.update(
        MUJOCO_GL="egl",
        PYOPENGL_PLATFORM="egl",
        MPLBACKEND="Agg",
        QT_QPA_PLATFORM="offscreen",
        PYTHONNOUSERSITE="1",
        ENGRAM_LIBERO_ASSETS_REVISION="0b3ea86be5fe169d0fd036ae63d1070ec09e90f6",
    )
    os.environ.pop("PYTHONPATH", None)
    os.environ.pop("DISPLAY", None)
    CACHE.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="paper3-wheel-") as wheel_dir:
        install(wheel_dir)
    with TemporaryDirectory(prefix="paper3-libero-config-") as config:
        os.environ["LIBERO_CONFIG_PATH"] = config
        # hf-libero 0.1.3 prompts for its dataset directory during first import.
        run(
            PYTHON,
            "-c",
            "from benchmarks.colab_run_paper3_smolvla_libero import preflight; preflight()",
            text=True,
            input="n\n",
        )
        path = args.output.resolve()
        run(
            PYTHON,
            ROOT / "benchmarks/paper3_safevla_gpu_runner.py",
            "--model",
            "smolvla",
            "--compare-unwrapped",
            "--episodes",
            args.episodes,
            "--seed",
            args.seed,
            "--max-steps",
            args.max_steps,
            "--protected-box",
            *args.protected_box,
            *(["--clear-box", *args.clear_box] if args.clear_box else []),
            "--output",
            path,
        )
    print_sealed_report(path)


if __name__ == "__main__":
    main()
