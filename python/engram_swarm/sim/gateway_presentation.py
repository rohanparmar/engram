"""Read-only public worker sensors at the native owner's current frame time."""

from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire

from .profiles import PhysicsError


def workers(owner, require):
    world = owner.world
    profiles = {robot.name: robot for robot in world.profile.robots}
    result = []
    for binding in sorted(owner.config.robots, key=lambda robot: robot.robot_name):
        profile = profiles[binding.robot_name]
        worker = wire.PresentationWorkerTelemetry(
            robot_id=binding.robot_id,
            robot_name=binding.robot_name,
            role=profile.role,
            parked_replacement=profile.parked_replacement,
        )
        try:
            sample = world.energy_observation(binding.robot_name)
        except PhysicsError as error:
            if error.reason not in {"ENERGY_DISABLED", "ISOLATED_PACK_TELEMETRY_UNAVAILABLE"}:
                raise
        else:
            require(
                sample.robot_name == binding.robot_name
                and sample.run_id == str(UUID(bytes=owner.config.scope.run_id))
                and sample.epoch == owner.config.run_epoch
                and sample.tick == world.tick
                and sample.dt_numerator == world.profile.dt_numerator
                and sample.dt_denominator == world.profile.dt_denominator,
                "PRESENTATION_ENERGY_TIME",
            )
            worker.energy.CopyFrom(
                wire.PresentationEnergy(
                    pack_name=sample.pack_id,
                    **{
                        name: getattr(sample, name)
                        for name in (
                            "soc_fraction",
                            "soc_error_fraction",
                            "voltage_v",
                            "voltage_error_v",
                            "current_a",
                            "current_error_a",
                        )
                    },
                )
            )
        try:
            sample = world.mechanism_observation(binding.robot_name)
        except PhysicsError as error:
            if error.reason not in {"MECHANISMS_DISABLED", "MECHANISM_MAPPING_REQUIRED"}:
                raise
        else:
            require(
                sample.robot_name == binding.robot_name and sample.tick == world.tick,
                "PRESENTATION_CUSTODY_TIME",
            )
            worker.custody.attached_part_name = sample.attached_part_name or ""
            try:
                support = world.carrier_observation(binding.robot_name)
            except PhysicsError as error:
                if error.reason != "CARRIER_BINDING_REQUIRED":
                    raise
            else:
                require(support["tick"] == world.tick, "PRESENTATION_SUPPORT_TIME")
                if support["supported"]:
                    worker.custody.supported_part_name = support["part_name"]
        result.append(worker)

    # Status is a read-only existing controller projection. Never call submit or
    # the service initializer from a presentation request.
    try:
        service = world.battery_exchange_status()
    except PhysicsError as error:
        if error.reason != "BATTERY_SERVICE_NOT_FOUND":
            raise
    else:
        records = [
            record
            for record in owner.grants.values()
            if record.submitted
            and record.command.request.WhichOneof("operation") == "battery_exchange"
            and str(UUID(bytes=record.command.execution_id)) == service.execution_id
        ]
        require(len(records) == 1, "PRESENTATION_SERVICE_BINDING")
        command = records[0].command
        participants = {command.robot_id, command.request.battery_exchange.recipient_robot_id}
        for worker in result:
            if worker.robot_id in participants:
                worker.service.CopyFrom(
                    wire.PresentationService(
                        execution_id=service.execution_id,
                        phase=service.phase,
                        reason=service.reason or "",
                    )
                )
    return result
