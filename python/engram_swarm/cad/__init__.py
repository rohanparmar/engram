"""Bounded original CAD catalogue; no authorization or physical-effect authority."""

from .design import Design
from .types import CadError, PlacedPart, PlanProposal, PlanTask, Pose, WorkerCapability

__all__ = [
    "CadError",
    "Design",
    "PlacedPart",
    "PlanProposal",
    "PlanTask",
    "Pose",
    "WorkerCapability",
]
