#include <cstdint>
#include <fstream>
#include <iostream>
#include <iterator>
#include <string>

#include "engram/v1/event.pb.h"

#ifndef ENGRAM_GOLDEN_FIXTURE_PATH
#error "ENGRAM_GOLDEN_FIXTURE_PATH must be provided by CMake"
#endif

namespace {

int Fail(const std::string& message) {
  std::cerr << message << '\n';
  return 1;
}

}  // namespace

int main() {
  std::ifstream input(ENGRAM_GOLDEN_FIXTURE_PATH, std::ios::binary);
  const std::string wire((std::istreambuf_iterator<char>(input)), std::istreambuf_iterator<char>());
  if (!input.is_open() || input.bad() || wire.empty()) {
    return Fail("could not read frozen golden event");
  }

  engram::v1::EventEnvelope event;
  if (!event.ParseFromString(wire)) {
    return Fail("generated C++ binding could not decode frozen event");
  }
  if (!event.has_source_sequence() ||
      event.source_sequence() != UINT64_C(9007199254740993)) {
    return Fail("optional uint64 source sequence presence or precision was lost");
  }
  if (event.evidence_refs_size() != 2 || !event.evidence_refs(0).has_frame_start() ||
      event.evidence_refs(0).frame_start() != 0 || event.evidence_refs(1).has_frame_start()) {
    return Fail("optional frame-zero presence was not preserved");
  }
  if (!event.has_signature() || event.signature().algorithm() != "Ed25519") {
    return Fail("signature metadata did not decode");
  }

  engram::v1::EventEnvelope truncated;
  if (truncated.ParseFromArray(wire.data(), static_cast<int>(wire.size() - 1))) {
    return Fail("truncated event unexpectedly decoded");
  }
  std::cout << "Generated C++ golden-event unit tests passed.\n";
  return 0;
}
