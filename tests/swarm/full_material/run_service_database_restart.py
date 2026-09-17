"""Run the API/database restart fixture against its own database and native host."""

from run_service import main

if __name__ == "__main__":
    main(
        test_module="tests.swarm.full_material.test_service_database_restart",
        command_name="canonical-service-database-restart",
        release=True,
    )
