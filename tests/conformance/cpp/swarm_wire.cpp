#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>

#include "engram/demo/v1/swarm.pb.h"

template <typename Message>
std::string roundtrip(const std::string& input) {
  Message message;
  if (!message.ParseFromString(input)) {
    throw std::runtime_error("invalid wire");
  }
  return message.SerializeAsString();
}

int main(int argc, char** argv) {
  if (argc != 2) {
    return 2;
  }
  const std::string input(std::istreambuf_iterator<char>(std::cin), {});
  if (input.size() > 1048576) {
    return 2;
  }
  const std::string kind(argv[1]);
  using namespace engram::demo::v1;
  try {
    std::string output;
    if (kind == "intent") {
      output = roundtrip<WorkerIntent>(input);
    } else if (kind == "receipt") {
      output = roundtrip<IntentReceipt>(input);
    } else if (kind == "command") {
      output = roundtrip<SkillCommand>(input);
    } else if (kind == "observation") {
      output = roundtrip<RobotObservation>(input);
    } else if (kind == "history") {
      output = roundtrip<MissionHistoryEvent>(input);
    } else if (kind == "presentation") {
      output = roundtrip<PresentationSnapshot>(input);
    } else if (kind == "execution") {
      output = roundtrip<MissionExecutionEvent>(input);
    } else if (kind == "gateway") {
      output = roundtrip<GatewayFrame>(input);
    } else if (kind == "context-query") {
      output = roundtrip<MissionContextRequest>(input);
    } else if (kind == "context") {
      output = roundtrip<MissionContext>(input);
    } else if (kind == "result-query") {
      output = roundtrip<MissionResultRequest>(input);
    } else if (kind == "result") {
      output = roundtrip<MissionResult>(input);
    } else {
      return 2;
    }
    std::cout.write(output.data(), static_cast<std::streamsize>(output.size()));
  } catch (const std::exception&) {
    return 1;
  }
  return 0;
}
