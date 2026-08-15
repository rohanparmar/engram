"""Generic gRPC robot adapter."""

from .server import (
    AdapterConfig,
    AdapterConfigError,
    GenericRobotAdapter,
    GenericRobotAdapterSignals,
)

__all__ = [
    "AdapterConfig",
    "AdapterConfigError",
    "GenericRobotAdapter",
    "GenericRobotAdapterSignals",
]
