"""Run the bounded API-crash fixture against its own database and native host."""

from run_service import main

if __name__ == "__main__":
    main(
        test_module="tests.swarm.full_material.test_service_api_restart",
        command_name="canonical-service-api-restart",
        release=True,
    )
