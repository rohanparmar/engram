"""Bounded original CAD catalogue; no authorization or physical-effect authority."""

from typing import TYPE_CHECKING

from .types import CadError, PlacedPart, PlanProposal, PlanTask, Pose, WorkerCapability

if TYPE_CHECKING:
    from .design import Design


def __getattr__(name):
    if name == "Design":
        from .design import Design

        return Design
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


__all__ = [
    "CadError",
    "Design",
    "PlacedPart",
    "PlanProposal",
    "PlanTask",
    "Pose",
    "WorkerCapability",
]
