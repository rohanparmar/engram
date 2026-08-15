cmake_minimum_required(VERSION 3.24)

project(engram_ros VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(ament_cmake REQUIRED)
find_package(rclcpp REQUIRED)
find_package(rclcpp_lifecycle REQUIRED)
find_package(rcpputils REQUIRED)
find_package(rmw REQUIRED)
find_package(rosbag2_cpp REQUIRED)
find_package(rosbag2_storage REQUIRED)

add_library(engram_ros_intake
  src/captured_input.cpp
  src/direct_mcap_reader.cpp
  src/intake_queue.cpp
  src/lifecycle_node.cpp
)
target_include_directories(engram_ros_intake
  PUBLIC
    $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
    $<INSTALL_INTERFACE:include>
)
target_link_libraries(engram_ros_intake
  PUBLIC
    rclcpp::rclcpp
    rclcpp_lifecycle::rclcpp_lifecycle
    rcpputils::rcpputils
    rmw::rmw
  PRIVATE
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
  target_link_libraries(
    test_lifecycle_node
    engram_ros_intake
    lifecycle_msgs::lifecycle_msgs__rosidl_typesupport_cpp
    std_msgs::std_msgs__rosidl_typesupport_cpp
  )
endif()

ament_export_targets(export_engram_ros_intake HAS_LIBRARY_TARGET)
ament_export_dependencies(rclcpp rclcpp_lifecycle rcpputils rmw)
ament_export_dependencies(rosbag2_cpp rosbag2_storage)
ament_package()
