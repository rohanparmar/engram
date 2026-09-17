"""Reuse the owned database and public Event export for first-parent acceptance."""

from tests.swarm.full_material.run_service import main

if __name__ == "__main__":
    main(
        "tests.swarm.full_material.test_canonical_first_parent",
        "canonical-first-parent",
        cargo_config='profile.dev.package."sha2@0.10.9".opt-level=3',
    )
