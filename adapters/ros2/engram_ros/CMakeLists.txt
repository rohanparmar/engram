cmake_minimum_required(VERSION 3.24)

project(engram_ros VERSION 0.1.0 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(ament_cmake REQUIRED)
find_package(OpenSSL REQUIRED)
find_package(PkgConfig REQUIRED)
find_package(Protobuf 35.1.0 CONFIG EXACT REQUIRED)
find_package(rclcpp REQUIRED)
find_package(rclcpp_lifecycle REQUIRED)
find_package(rcpputils REQUIRED)
find_package(rmw REQUIRED)
find_package(rosbag2_cpp REQUIRED)
find_package(rosbag2_storage REQUIRED)
find_package(rosidl_default_generators REQUIRED)
pkg_check_modules(GRPCPP REQUIRED IMPORTED_TARGET grpc++=1.83.0)

# gRPC is intentionally built as static libraries while OpenSSL is supplied by
# the pinned ROS base image as shared libraries.  Ubuntu's openssl.pc advertises
# libjitterentropy.a only for a fully static OpenSSL link; remove that private
# edge and bind the shared OpenSSL targets explicitly.
set(ENGRAM_GRPCPP_STATIC_LIBRARIES ${GRPCPP_STATIC_LIBRARIES})
list(REMOVE_ITEM ENGRAM_GRPCPP_STATIC_LIBRARIES ssl crypto ":libjitterentropy.a")
list(JOIN ENGRAM_GRPCPP_STATIC_LIBRARIES "," ENGRAM_GRPCPP_STATIC_LIBRARY_GROUP)
set(ENGRAM_GRPCPP_LINK_GROUP
  "$<LINK_GROUP:RESCAN,${ENGRAM_GRPCPP_STATIC_LIBRARY_GROUP},protobuf::libprotobuf>")

rosidl_generate_interfaces(${PROJECT_NAME}
  "msg/ExactEventWire.msg"
)

set(ENGRAM_GENERATED_CPP_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../../../gen/cpp" CACHE PATH
  "Directory containing the reviewed generated EMP C++ bindings")
get_filename_component(ENGRAM_GENERATED_CPP_ROOT "${ENGRAM_GENERATED_CPP_ROOT}" REALPATH)
set(ENGRAM_EMP_PROTO_NAMES
  authorization
  claim
  common
  entity
  event
  memory
  robot_manifest
  services
  skill_ir
  sync
  validation
)
set(ENGRAM_EMP_PROTO_OUTPUTS)
foreach(proto_name IN LISTS ENGRAM_EMP_PROTO_NAMES)
  list(APPEND ENGRAM_EMP_PROTO_OUTPUTS
    "${ENGRAM_GENERATED_CPP_ROOT}/engram/v1/${proto_name}.pb.cc")
endforeach()

add_library(engram_ros_intake SHARED
  ${ENGRAM_EMP_PROTO_OUTPUTS}
  "${ENGRAM_GENERATED_CPP_ROOT}/engram/v1/services.grpc.pb.cc"
  src/captured_input.cpp
  src/direct_mcap_reader.cpp
  src/exact_event_appender.cpp
  src/exact_event_relay.cpp
  src/intake_queue.cpp
  src/lifecycle_node.cpp
)
rosidl_get_typesupport_target(engram_ros_typesupport ${PROJECT_NAME} "rosidl_typesupport_cpp")
target_include_directories(engram_ros_intake
  PUBLIC
    $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
    $<INSTALL_INTERFACE:include>
  PRIVATE
    "${ENGRAM_GENERATED_CPP_ROOT}"
    ${GRPCPP_STATIC_INCLUDE_DIRS}
)
target_link_directories(engram_ros_intake PRIVATE ${GRPCPP_STATIC_LIBRARY_DIRS})
target_compile_options(engram_ros_intake PRIVATE ${GRPCPP_STATIC_CFLAGS_OTHER})
target_link_options(engram_ros_intake PRIVATE ${GRPCPP_STATIC_LDFLAGS_OTHER})
target_link_libraries(engram_ros_intake
  PUBLIC
    ${engram_ros_typesupport}
    rclcpp::rclcpp
    rclcpp_lifecycle::rclcpp_lifecycle
    rcpputils::rcpputils
    rmw::rmw
  PRIVATE
    ${ENGRAM_GRPCPP_LINK_GROUP}
    OpenSSL::SSL
    OpenSSL::Crypto
    rosbag2_cpp::rosbag2_cpp
    rosbag2_storage::rosbag2_storage
)

add_executable(engram_ros_adapter src/main.cpp)
target_link_libraries(engram_ros_adapter PRIVATE engram_ros_intake)

install(
  DIRECTORY include/
  DESTINATION include
)
install(
  TARGETS engram_ros_adapter engram_ros_intake
  EXPORT export_engram_ros_intake
  ARCHIVE DESTINATION lib
  LIBRARY DESTINATION lib
  RUNTIME DESTINATION bin
)

if(BUILD_TESTING)
  find_package(ament_cmake_gtest REQUIRED)
  find_package(lifecycle_msgs REQUIRED)
  find_package(std_msgs REQUIRED)

  ament_add_gtest(test_intake_queue test/test_intake_queue.cpp)
  target_link_libraries(test_intake_queue engram_ros_intake)

  ament_add_gtest(test_captured_input test/test_captured_input.cpp)
  target_link_libraries(test_captured_input engram_ros_intake)

  ament_add_gtest(test_direct_mcap_reader test/test_direct_mcap_reader.cpp)
  target_link_libraries(
    test_direct_mcap_reader
    engram_ros_intake
    rosbag2_cpp::rosbag2_cpp
    rosbag2_storage::rosbag2_storage
    std_msgs::std_msgs__rosidl_typesupport_cpp
  )

  ament_add_gtest(test_lifecycle_node test/test_lifecycle_node.cpp)
  target_compile_definitions(test_lifecycle_node PRIVATE
    ENGRAM_GOLDEN_EVENT_PATH="${ENGRAM_GENERATED_CPP_ROOT}/../../tests/fixtures/golden_event.pb")
  target_include_directories(test_lifecycle_node PRIVATE
    "${ENGRAM_GENERATED_CPP_ROOT}"
    ${GRPCPP_STATIC_INCLUDE_DIRS}
  )
  target_link_directories(test_lifecycle_node PRIVATE ${GRPCPP_STATIC_LIBRARY_DIRS})
  target_compile_options(test_lifecycle_node PRIVATE ${GRPCPP_STATIC_CFLAGS_OTHER})
  target_link_options(test_lifecycle_node PRIVATE ${GRPCPP_STATIC_LDFLAGS_OTHER})
  target_link_libraries(
    test_lifecycle_node
    engram_ros_intake
    lifecycle_msgs::lifecycle_msgs__rosidl_typesupport_cpp
    std_msgs::std_msgs__rosidl_typesupport_cpp
    ${ENGRAM_GRPCPP_LINK_GROUP}
    OpenSSL::SSL
    OpenSSL::Crypto
  )

  ament_add_gtest(test_exact_event_relay test/test_exact_event_relay.cpp)
  target_compile_definitions(test_exact_event_relay PRIVATE
    ENGRAM_GOLDEN_EVENT_PATH="${ENGRAM_GENERATED_CPP_ROOT}/../../tests/fixtures/golden_event.pb")
  target_include_directories(test_exact_event_relay PRIVATE "${ENGRAM_GENERATED_CPP_ROOT}")
  target_link_libraries(
    test_exact_event_relay
    engram_ros_intake
    OpenSSL::Crypto
    protobuf::libprotobuf
  )

  ament_add_gtest(test_exact_event_appender test/test_exact_event_appender.cpp)
  target_compile_definitions(test_exact_event_appender PRIVATE
    ENGRAM_GOLDEN_EVENT_PATH="${ENGRAM_GENERATED_CPP_ROOT}/../../tests/fixtures/golden_event.pb")
  target_include_directories(test_exact_event_appender PRIVATE
    "${ENGRAM_GENERATED_CPP_ROOT}"
    ${GRPCPP_STATIC_INCLUDE_DIRS}
  )
  target_link_directories(test_exact_event_appender PRIVATE ${GRPCPP_STATIC_LIBRARY_DIRS})
  target_compile_options(test_exact_event_appender PRIVATE ${GRPCPP_STATIC_CFLAGS_OTHER})
  target_link_options(test_exact_event_appender PRIVATE ${GRPCPP_STATIC_LDFLAGS_OTHER})
  target_link_libraries(
    test_exact_event_appender
    engram_ros_intake
    # This test directly hosts a gRPC server, so it needs the transport group
    # in addition to the client's private intake linkage.
    ${ENGRAM_GRPCPP_LINK_GROUP}
    OpenSSL::SSL
    OpenSSL::Crypto
  )
endif()

ament_export_targets(export_engram_ros_intake HAS_LIBRARY_TARGET)
ament_export_dependencies(rclcpp rclcpp_lifecycle rcpputils rmw)
ament_export_dependencies(rosbag2_cpp rosbag2_storage)
ament_export_dependencies(rosidl_default_runtime)
ament_package()
