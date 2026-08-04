FROM docker.io/jdxcode/mise:2026.8.1@sha256:b2297770273f71e685b8056e3b07bfda4ffc35f0fb62e0339b3cdc1e5766e2fe

SHELL ["/bin/bash", "-o", "pipefail", "-c"]
ARG USERNAME=engram
ARG USER_UID=1000
ARG USER_GID=1000
RUN groupadd --gid "$USER_GID" "$USERNAME" \
    && useradd --uid "$USER_UID" --gid "$USER_GID" --create-home "$USERNAME" \
    && mkdir -p /workspaces/engram \
    && chown -R "$USER_UID:$USER_GID" /workspaces
USER engram
WORKDIR /workspaces/engram
CMD ["/bin/bash"]
