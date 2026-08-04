cmake_minimum_required(VERSION 3.24)

project(engram LANGUAGES C CXX)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_C_EXTENSIONS OFF)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

enable_testing()

option(ENGRAM_BUILD_GOLDEN_CONFORMANCE "Build the M0-005 C++ conformance runner" OFF)

if(ENGRAM_BUILD_GOLDEN_CONFORMANCE)
  add_subdirectory(tests/conformance/cpp)
endif()

# Product C++ and ROS 2 targets are added as adapter packages in later tasks.
