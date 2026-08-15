FROM docker.io/library/ros:lyrical-ros-base-resolute@sha256:122a787d0eb7e1b2c18370e35ef394332db5c11d242bea6f05f2b2911e26b04d

SHELL ["/bin/bash", "-c"]
WORKDIR /workspace

RUN apt-get update && \
    DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-install-recommends \
      libc-ares-dev=1.34.6-1 \
      libre2-dev=20250805-1build3

ADD --checksum=sha256:9b7a064305e9fd94d124ffa6cc358592eb42b5da588fb4e07d09254aa40086db \
  https://github.com/abseil/abseil-cpp/releases/download/20250512.1/abseil-cpp-20250512.1.tar.gz \
  /tmp/abseil-cpp-20250512.1.tar.gz
ADD --checksum=sha256:f0b6838e7522a8da96126d487068c959bc624926368f3024ac8fd03abd0a1ac4 \
  https://github.com/protocolbuffers/protobuf/releases/download/v35.1/protobuf-35.1.tar.gz \
  /tmp/protobuf-35.1.tar.gz
ADD --checksum=sha256:90d453393a9d41215df546103b10b33b9566df79cdf6f49dc67f6c4d044d090d \
  https://github.com/grpc/grpc/archive/refs/tags/v1.83.0.tar.gz \
  /tmp/grpc-v1.83.0.tar.gz

RUN mkdir -p /tmp/engram-cpp-sources /tmp/engram-cpp-build /opt/engram-cpp && \
    tar -xzf /tmp/abseil-cpp-20250512.1.tar.gz -C /tmp/engram-cpp-sources && \
    tar -xzf /tmp/protobuf-35.1.tar.gz -C /tmp/engram-cpp-sources && \
    tar -xzf /tmp/grpc-v1.83.0.tar.gz -C /tmp/engram-cpp-sources && \
    cmake \
      -S /tmp/engram-cpp-sources/abseil-cpp-20250512.1 \
      -B /tmp/engram-cpp-build/abseil \
      -DCMAKE_BUILD_TYPE=Release \
      -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
      -DCMAKE_CXX_STANDARD=20 \
      -DCMAKE_INSTALL_PREFIX=/opt/engram-cpp \
      -DABSL_BUILD_TESTING=OFF \
      -DABSL_ENABLE_INSTALL=ON \
      -DABSL_PROPAGATE_CXX_STD=ON && \
    cmake --build /tmp/engram-cpp-build/abseil --parallel 4 --target install && \
    cmake \
      -S /tmp/engram-cpp-sources/protobuf-35.1 \
      -B /tmp/engram-cpp-build/protobuf \
      -DCMAKE_BUILD_TYPE=Release \
      -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
      -DCMAKE_CXX_STANDARD=20 \
      -DCMAKE_INSTALL_PREFIX=/opt/engram-cpp \
      -DCMAKE_PREFIX_PATH=/opt/engram-cpp \
      -Dprotobuf_BUILD_CONFORMANCE=OFF \
      -Dprotobuf_BUILD_EXAMPLES=OFF \
      -Dprotobuf_BUILD_LIBPROTOC=OFF \
      -Dprotobuf_BUILD_LIBUPB=OFF \
      -Dprotobuf_BUILD_PROTOC_BINARIES=OFF \
      -Dprotobuf_BUILD_SHARED_LIBS=OFF \
      -Dprotobuf_BUILD_TESTS=OFF \
      -Dprotobuf_LOCAL_DEPENDENCIES_ONLY=ON \
      -Dprotobuf_WITH_ZLIB=ON && \
    cmake --build /tmp/engram-cpp-build/protobuf --parallel 4 --target install && \
    cmake \
      -S /tmp/engram-cpp-sources/grpc-1.83.0 \
      -B /tmp/engram-cpp-build/grpc \
      -DCMAKE_BUILD_TYPE=Release \
      -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
      -DCMAKE_CXX_STANDARD=20 \
      -DCMAKE_INSTALL_PREFIX=/opt/engram-cpp \
      -DCMAKE_PREFIX_PATH=/opt/engram-cpp \
      -DgRPC_ABSL_PROVIDER=package \
      -DgRPC_BUILD_CODEGEN=OFF \
      -DgRPC_BUILD_GRPC_CPP_PLUGIN=OFF \
      -DgRPC_BUILD_GRPC_CSHARP_PLUGIN=OFF \
      -DgRPC_BUILD_GRPC_NODE_PLUGIN=OFF \
      -DgRPC_BUILD_GRPC_OBJECTIVE_C_PLUGIN=OFF \
      -DgRPC_BUILD_GRPC_PHP_PLUGIN=OFF \
      -DgRPC_BUILD_GRPC_PYTHON_PLUGIN=OFF \
      -DgRPC_BUILD_GRPC_RUBY_PLUGIN=OFF \
      -DgRPC_BUILD_TESTS=OFF \
      -DgRPC_CARES_PROVIDER=package \
      -DgRPC_INSTALL=ON \
      -DgRPC_PROTOBUF_PROVIDER=package \
      -DgRPC_RE2_PROVIDER=package \
      -DgRPC_SSL_PROVIDER=package \
      -DgRPC_ZLIB_PROVIDER=package && \
    cmake --build /tmp/engram-cpp-build/grpc --parallel 4 --target install

ENV CMAKE_BUILD_PARALLEL_LEVEL=2

COPY gen/cpp/ gen/cpp/
COPY tests/fixtures/golden_event.pb tests/fixtures/golden_event.pb
COPY adapters/ros2/engram_ros/ src/engram_ros/

RUN source /opt/ros/lyrical/setup.bash && \
    colcon build \
      --event-handlers console_direct+ \
      --cmake-args \
        -DCMAKE_BUILD_TYPE=RelWithDebInfo \
        -DCMAKE_PREFIX_PATH=/opt/engram-cpp \
        -DBUILD_TESTING=ON \
        -DENGRAM_GENERATED_CPP_ROOT=/workspace/gen/cpp

RUN source /opt/ros/lyrical/setup.bash && \
    source install/setup.bash && \
    colcon test --event-handlers console_direct+ --return-code-on-test-failure && \
    colcon test-result --verbose
