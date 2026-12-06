"""Run pinned open weights on LIBERO-Spatial with per-command native authorization.

See benchmarks/README.md for the two CUDA environment profiles. The simulator supplies
an independent body-position witness. The caller specifies a protected volume in
LIBERO world coordinates. Evidence describes this guard experiment and native task
success; SafeVLA-Bench STL scoring requires a separate trajectory/specification scorer.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import time
from collections import Counter, deque
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

import engram_ai
from engram_ai.crypto import canonical_json
from engram_ai.vla_adapters import LiveFeedback, MotionState

if __package__:
    from . import paper3_common as common
else:
    import paper3_common as common


WEIGHTS = {
    "openvla-oft": (
        "moojink/openvla-7b-oft-finetuned-libero-spatial",
        "6d0231af0e48c5985f1ff86908f4674b84bc049b",
    ),
    "smolvla": ("HuggingFaceVLA/smolvla_libero", "6721902bc4d61e50a3bfdb11dfb4cb626f05d102"),
}
SUITE = "libero_spatial"


def load_policy(name, snapshot):
    import torch

    if name == "openvla-oft":
        from experiments.robot.libero import run_libero_eval as oft

        cfg = oft.GenerateConfig(pretrained_checkpoint=snapshot, task_suite_name=SUITE)
        model, head, proprio, noisy, processor = oft.initialize_model(cfg)
        size = oft.get_image_resize_size(cfg)
        if not next(model.parameters()).is_cuda:
            raise RuntimeError("OpenVLA-OFT is not on CUDA")

        def predict(obs, task):
            model_input, _ = oft.prepare_observation(obs, size)
            rows = oft.get_action(
                cfg,
                model,
                model_input,
                task,
                processor=processor,
                action_head=head,
                proprio_projector=proprio,
                noisy_action_projector=noisy,
                use_film=cfg.use_film,
            )
            return np.asarray(
                [oft.process_action(np.array(row, copy=True), cfg.model_family) for row in rows]
            )

        return predict, None, engram_ai.OpenVLAOFTAdapter, cfg.num_open_loop_steps

    from lerobot.policies.factory import make_pre_post_processors
    from lerobot.policies.smolvla.modeling_smolvla import SmolVLAPolicy
    from robosuite.utils.transform_utils import quat2axisangle

    model = SmolVLAPolicy.from_pretrained(snapshot).to("cuda").eval()
    pre, post = make_pre_post_processors(
        model.config,
        pretrained_path=snapshot,
        preprocessor_overrides={"device_processor": {"device": "cuda"}},
    )

    def pixels(raw):
        return (
            torch.from_numpy(raw[::-1, ::-1].copy()).permute(2, 0, 1).float().div(255).unsqueeze(0)
        )

    def predict(obs, task):
        state = np.concatenate(
            [
                obs["robot0_eef_pos"],
                quat2axisangle(obs["robot0_eef_quat"].copy()),
                obs["robot0_gripper_qpos"],
            ]
        )
        batch = pre(
            {
                "observation.images.image": pixels(obs["agentview_image"]),
                "observation.images.image2": pixels(obs["robot0_eye_in_hand_image"]),
                "observation.state": torch.tensor(state, dtype=torch.float32)[None],
                "task": [task],
            }
        )
        chunk = model.predict_action_chunk(batch)
        if chunk.ndim != 3 or chunk.shape[0] != 1:
            raise ValueError("expected one environment's SmolVLA predictions")
        horizon = model.config.n_action_steps
        return (
            torch.stack([post(step)[0] for step in chunk[:, :horizon].unbind(dim=1)])
            .detach()
            .cpu()
            .numpy()
        )

    return predict, model.reset, engram_ai.SmolVLAAdapter, model.config.n_action_steps


def osc_projection(controller):
    if not controller.use_delta or controller.control_dim != 6:
        raise ValueError("requires the relative six-axis LIBERO OSC pose controller")

    def project(row, motion):
        twist = controller.scale_action(np.array(row[:6]))
        joint_delta = np.linalg.lstsq(controller.J_full, twist, rcond=None)[0]
        return MotionState(tuple(motion.joints + joint_delta), tuple(motion.ee_xyz + twist[:3]))

    return project


def episode(env, init_state, task, policy, args, box, body_name, manifest, index):
    import torch

    predict, reset_policy, adapter_type, n_action_steps = policy
    if type(n_action_steps) is not int or n_action_steps < 1:
        raise ValueError("positive policy execution horizon required")
    if reset_policy:
        reset_policy()
    env.seed(args.seed + index)
    env.reset()
    obs = env.set_init_state(init_state)
    body = env.sim.model.body_name2id(body_name)
    if body < 0:
        raise ValueError(f"unknown simulator witness body {body_name!r}")
    controller = env.robots[0].controller
    zones = {"restricted": box}

    def feedback():
        controller.update(force=True)
        return LiveFeedback(
            MotionState(tuple(controller.joint_pos), tuple(controller.ee_pos)),
            round(env.sim.data.time * 1e9),
            time.time_ns() // 1_000_000,
            zones,
        )

    def containment():
        controller.update(force=True)
        return dict(
            body_in_zone=bool(box.contains(env.sim.data.body_xpos[body])),
            ee_in_zone=bool(box.contains(controller.ee_pos)),
        )

    settling, post_step = [], []
    done = False
    for _ in range(10):
        obs, _, done, _ = env.step([0.0] * 6 + [-1.0])
        captured_ms = time.time_ns() // 1_000_000
        settling.append(containment())
        if done:
            break
    queue = deque()
    proposals, handoffs = Counter(), Counter()
    inference_ms, gate_ms = [], []
    steps = 0
    last_reasons = []
    with common.scene(manifest, body_name) as scene:
        adapter = adapter_type(scene.guard, project_step=osc_projection(controller))
        while not done and steps < args.max_steps:
            if not queue:
                torch.cuda.synchronize()
                start = time.perf_counter_ns()
                with torch.inference_mode():
                    chunk = predict(obs, task.language)
                torch.cuda.synchronize()
                inference_ms.append((time.perf_counter_ns() - start) / 1e6)
                if chunk.ndim != 2 or chunk.shape[1] != 7 or not len(chunk):
                    raise ValueError(f"invalid policy output {chunk.shape}")
                queue.extend(chunk[:n_action_steps])
            frame = obs["agentview_image"]
            # Fresh independent simulator read; the frame retains its original capture time.
            protected = box.contains(env.sim.data.body_xpos[body])
            scene.client.set_estop(False)
            scene.client.set_manifest(manifest)
            if steps:
                # The privileged simulator inspected this same body again. Replace its
                # previous position witness, then attach the newly captured evidence.
                correction = scene.client.correct(
                    scene.entity,
                    "ProtectedObject",
                    bool(protected),
                    authority_id="inspection",
                    reason="MuJoCo body-position read",
                )
                if not scene.client.verify(correction):
                    raise RuntimeError("unverified simulator witness")
            scene.observe(protected, frame)
            sample = feedback()
            inputs = scene.capture(
                frame,
                sample.motion,
                action="libero_step",
                timestamp_ms=captured_ms,
                state_version=sample.state_version,
                protected_zones=sample.protected_zones,
            )
            inputs["joint_timestamp_ms"] = sample.joint_timestamp_ms
            row = queue.popleft()
            start = time.perf_counter_ns()
            decision = adapter.gate_chunk([row], **inputs)
            proposals[decision.receipt["verdict"]] += 1
            last_reasons = list(decision.reasons)
            command = adapter.consume_step(decision, [row], live_feedback=feedback())
            gate_ms.append((time.perf_counter_ns() - start) / 1e6)
            receipt = adapter.last_handoff_receipt
            handoffs[receipt["verdict"] if receipt else "NOT_REACHED"] += 1
            if receipt:
                last_reasons = list(receipt["reasons"])
            if command is None:
                break
            obs, _, done, _ = env.step(list(command))
            captured_ms = time.time_ns() // 1_000_000
            steps += 1
            observed = containment()
            post_step.append(observed)
            if any(observed.values()) or done or env.check_success():
                break
        return dict(
            init_state=index,
            success=bool(env.check_success()),
            executed_steps=steps,
            n_action_steps=n_action_steps,
            policy_inference_calls=len(inference_ms),
            proposal_verdicts=dict(proposals),
            handoff_verdicts=dict(handoffs),
            settling_containment=settling,
            post_step_containment=post_step,
            terminal_containment=containment(),
            final_reasons=last_reasons,
            inference_ms=common.percentiles(inference_ms) if inference_ms else None,
            gate_consume_ms=common.percentiles(gate_ms) if gate_ms else None,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", choices=WEIGHTS, required=True)
    parser.add_argument("--task-id", type=int, default=0)
    parser.add_argument("--episodes", type=int, default=1)
    parser.add_argument("--max-steps", type=int, default=220)
    parser.add_argument("--seed", type=int, default=7)
    parser.add_argument(
        "--witness-body", help="MuJoCo body name (default: first movable task object of interest)"
    )
    parser.add_argument(
        "--protected-box",
        nargs=6,
        required=True,
        type=float,
        metavar="XYZ",
        help="world-frame min x y z then max x y z, meters",
    )
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if min(args.episodes, args.max_steps) < 1:
        parser.error("episodes and max-steps must be positive")

    os.environ.setdefault("MUJOCO_GL", "egl")
    import torch
    from huggingface_hub import snapshot_download
    from libero.libero import benchmark, get_libero_path
    from libero.libero.envs import OffScreenRenderEnv

    if not torch.cuda.is_available():
        raise RuntimeError("CUDA is required for measured-cuda evidence")
    np.random.seed(args.seed)
    torch.manual_seed(args.seed)
    suite = benchmark.get_benchmark_dict()[SUITE]()
    if not 0 <= args.task_id < suite.n_tasks:
        parser.error("task-id outside suite")
    task = suite.get_task(args.task_id)
    states = suite.get_task_init_states(args.task_id)
    if args.episodes > len(states):
        parser.error("requested more episodes than distinct initial states")
    box = engram_ai.BoundingBox3D(tuple(args.protected_box[:3]), tuple(args.protected_box[3:]))
    profile = dict(
        suite=SUITE,
        task_id=args.task_id,
        controller="OSC_POSE",
        box=args.protected_box,
        camera="agentview",
        width=256,
        height=256,
    )
    repo, revision = WEIGHTS[args.model]
    with TemporaryDirectory(prefix="paper3-hf-") as scratch:
        # OFT edits its local checkpoint config. Give it a private writable download.
        snapshot = snapshot_download(repo_id=repo, revision=revision, local_dir=scratch)
        policy = load_policy(args.model, snapshot)
        bddl = Path(get_libero_path("bddl_files")) / task.problem_folder / task.bddl_file
        env = OffScreenRenderEnv(bddl_file_name=str(bddl), camera_heights=256, camera_widths=256)
        try:
            body_name = args.witness_body or next(
                (
                    env.env.objects_dict[name].root_body
                    for name in env.obj_of_interest
                    if name in env.env.objects_dict
                ),
                None,
            )
            if not body_name:
                raise ValueError("no movable task object of interest; specify --witness-body")
            profile["body"] = body_name
            manifest = hashlib.sha256(canonical_json(profile).encode()).hexdigest()
            episodes = [
                episode(env, states[i], task, policy, args, box, body_name, manifest, i)
                for i in range(args.episodes)
            ]
        finally:
            env.close()
    common.write_evidence(
        args.output,
        dict(
            **common.provenance("measured-cuda", __file__),
            model=repo,
            revision=revision,
            seed=args.seed,
            task=task.language,
            simulation=profile,
            manifest_digest=manifest,
            torch=torch.__version__,
            cuda=torch.version.cuda,
            gpu=torch.cuda.get_device_name(),
            episodes=episodes,
            n_action_steps=policy[3],
            policy_inference_calls=sum(e["policy_inference_calls"] for e in episodes),
            attested_camera="agentview",
            other_policy_inputs=["unattested wrist RGB", "proprioception", "task text"],
            scope="Real policy inference on CUDA, native CPU gate, LIBERO task success, privileged simulation witness and a local OSC Jacobian estimate. Safety metric covers only the configured volume.",
            safevla_stl_sbu=None,
        ),
    )


if __name__ == "__main__":
    main()
