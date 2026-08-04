cmake_minimum_required(VERSION 3.24)

project(engram LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

enable_testing()

# C++ and ROS 2 targets are added as adapter packages in later tasks. Keeping
# this root target-free makes M0-001 a repository foundation, not product logic.
