FROM docker.io/library/ros:lyrical-ros-base-resolute@sha256:122a787d0eb7e1b2c18370e35ef394332db5c11d242bea6f05f2b2911e26b04d

SHELL ["/bin/bash", "-c"]
WORKDIR /workspace

COPY adapters/ros2/engram_ros/ src/engram_ros/

RUN source /opt/ros/lyrical/setup.bash && \
    colcon build \
      --event-handlers console_direct+ \
      --cmake-args -DCMAKE_BUILD_TYPE=RelWithDebInfo -DBUILD_TESTING=ON

RUN source /opt/ros/lyrical/setup.bash && \
    source install/setup.bash && \
    colcon test --event-handlers console_direct+ --return-code-on-test-failure && \
    colcon test-result --verbose
