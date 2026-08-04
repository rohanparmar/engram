set shell := ["bash", "-euo", "pipefail", "-c"]

default: doctor

# Validate the local toolchain and prepare the workspace.
bootstrap:
    ./scripts/bootstrap.sh

# Format all source currently present in the workspace.
fmt:
    ./scripts/format.sh

# Run static and repository-contract checks.
lint:
    ./scripts/lint.sh

# Run the current repository quality gate.
test:
    ./scripts/test.sh

# Report tool availability without mutating the workstation.
doctor:
    ./scripts/doctor.sh
