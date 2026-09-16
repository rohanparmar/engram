if(NOT DEFINED ENGRAM_CPP_DEPENDENCY_ROOT)
  message(FATAL_ERROR "ENGRAM_CPP_DEPENDENCY_ROOT must name the verified source cache")
endif()

option(ENGRAM_ENABLE_UNIT_COVERAGE "Instrument the C++ golden-event unit target" OFF)

get_filename_component(ENGRAM_CPP_DEPENDENCY_ROOT
  "${ENGRAM_CPP_DEPENDENCY_ROOT}" REALPATH BASE_DIR "${CMAKE_SOURCE_DIR}")

foreach(dependency IN ITEMS abseil-cpp blake3 monocypher protobuf)
  if(NOT IS_DIRECTORY "${ENGRAM_CPP_DEPENDENCY_ROOT}/${dependency}")
    message(FATAL_ERROR "Missing verified C++ dependency source: ${dependency}")
  endif()
endforeach()

set(ABSL_ENABLE_INSTALL OFF CACHE BOOL "" FORCE)
set(ABSL_PROPAGATE_CXX_STD ON CACHE BOOL "" FORCE)
add_subdirectory(
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/abseil-cpp"
  "${CMAKE_CURRENT_BINARY_DIR}/abseil-cpp"
  EXCLUDE_FROM_ALL)

set(protobuf_BUILD_CONFORMANCE OFF CACHE BOOL "" FORCE)
set(protobuf_BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
set(protobuf_BUILD_LIBPROTOC OFF CACHE BOOL "" FORCE)
set(protobuf_BUILD_LIBUPB OFF CACHE BOOL "" FORCE)
set(protobuf_BUILD_PROTOBUF_BINARIES ON CACHE BOOL "" FORCE)
set(protobuf_BUILD_PROTOC_BINARIES OFF CACHE BOOL "" FORCE)
set(protobuf_BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
set(protobuf_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(protobuf_INSTALL OFF CACHE BOOL "" FORCE)
set(protobuf_LOCAL_DEPENDENCIES_ONLY ON CACHE BOOL "" FORCE)
set(protobuf_WITH_ZLIB OFF CACHE BOOL "" FORCE)
add_subdirectory(
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/protobuf"
  "${CMAKE_CURRENT_BINARY_DIR}/protobuf"
  EXCLUDE_FROM_ALL)

add_library(engram_conformance_blake3 STATIC
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/blake3/c/blake3.c"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/blake3/c/blake3_dispatch.c"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/blake3/c/blake3_portable.c")
target_compile_definitions(engram_conformance_blake3 PRIVATE
  BLAKE3_NO_AVX2
  BLAKE3_NO_AVX512
  BLAKE3_NO_SSE2
  BLAKE3_NO_SSE41
  BLAKE3_USE_NEON=0)
target_include_directories(engram_conformance_blake3 PUBLIC
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/blake3/c")

add_library(engram_conformance_monocypher STATIC
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/monocypher/src/monocypher.c"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/monocypher/src/optional/monocypher-ed25519.c")
target_include_directories(engram_conformance_monocypher PUBLIC
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/monocypher/src"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/monocypher/src/optional")

add_library(engram_conformance_proto STATIC
  "${CMAKE_SOURCE_DIR}/gen/cpp/engram/v1/common.pb.cc"
  "${CMAKE_SOURCE_DIR}/gen/cpp/engram/v1/event.pb.cc")
target_include_directories(engram_conformance_proto PUBLIC "${CMAKE_SOURCE_DIR}/gen/cpp")
target_link_libraries(engram_conformance_proto PUBLIC protobuf::libprotobuf)

add_executable(engram_golden_conformance runner.cpp)
target_include_directories(engram_golden_conformance SYSTEM PRIVATE
  "${CMAKE_SOURCE_DIR}/gen/cpp"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/abseil-cpp"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/blake3/c"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/monocypher/src"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/monocypher/src/optional"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/protobuf/src"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/protobuf/third_party/utf8_range")
target_link_libraries(engram_golden_conformance PRIVATE
  engram_conformance_blake3
  engram_conformance_monocypher
  engram_conformance_proto)
if(MSVC)
  target_compile_options(engram_golden_conformance PRIVATE /W4 /WX)
else()
  target_compile_options(engram_golden_conformance PRIVATE
    -Wall -Wextra -Wpedantic -Werror
    $<$<CXX_COMPILER_ID:AppleClang,Clang>:-Wno-nullability-extension>)
endif()

add_test(NAME engram_golden_conformance
  COMMAND engram_golden_conformance
    --fixture-dir "${CMAKE_SOURCE_DIR}/tests/fixtures"
    --output-dir "${CMAKE_CURRENT_BINARY_DIR}/ctest-output")

add_executable(engram_golden_event_unit golden_event_unit.cpp)
target_include_directories(engram_golden_event_unit SYSTEM PRIVATE
  "${CMAKE_SOURCE_DIR}/gen/cpp"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/abseil-cpp"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/protobuf/src"
  "${ENGRAM_CPP_DEPENDENCY_ROOT}/protobuf/third_party/utf8_range")
target_link_libraries(engram_golden_event_unit PRIVATE engram_conformance_proto)
target_compile_definitions(engram_golden_event_unit PRIVATE
  ENGRAM_GOLDEN_FIXTURE_PATH="${CMAKE_SOURCE_DIR}/tests/fixtures/golden_event.pb")
if(MSVC)
  target_compile_options(engram_golden_event_unit PRIVATE /W4 /WX)
else()
  target_compile_options(engram_golden_event_unit PRIVATE
    -Wall -Wextra -Wpedantic -Werror
    $<$<CXX_COMPILER_ID:AppleClang,Clang>:-Wno-nullability-extension>)
endif()
if(ENGRAM_ENABLE_UNIT_COVERAGE)
  if(CMAKE_CXX_COMPILER_ID MATCHES "AppleClang|Clang")
    target_compile_options(engram_golden_event_unit PRIVATE
      -O0 -g -fprofile-instr-generate -fcoverage-mapping)
    target_link_options(engram_golden_event_unit PRIVATE -fprofile-instr-generate)
  elseif(CMAKE_CXX_COMPILER_ID STREQUAL "GNU")
    target_compile_options(engram_golden_event_unit PRIVATE -O0 -g --coverage)
    target_link_options(engram_golden_event_unit PRIVATE --coverage)
  else()
    message(FATAL_ERROR
      "ENGRAM_ENABLE_UNIT_COVERAGE requires Clang, AppleClang, or GNU C++")
  endif()
endif()

add_test(NAME engram_golden_event_unit COMMAND engram_golden_event_unit)

add_executable(engram_swarm_wire
  swarm_wire.cpp
  "${CMAKE_SOURCE_DIR}/gen/cpp/engram/v1/common.pb.cc"
  "${CMAKE_SOURCE_DIR}/gen/cpp/engram/v1/skill_ir.pb.cc"
  "${CMAKE_SOURCE_DIR}/gen/cpp/engram/v1/authorization.pb.cc"
  "${CMAKE_SOURCE_DIR}/gen/cpp/engram/demo/v1/swarm.pb.cc")
target_include_directories(engram_swarm_wire SYSTEM PRIVATE "${CMAKE_SOURCE_DIR}/gen/cpp")
target_link_libraries(engram_swarm_wire PRIVATE protobuf::libprotobuf)
