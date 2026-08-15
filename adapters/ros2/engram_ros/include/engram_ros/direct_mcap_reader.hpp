#ifndef ENGRAM_ROS__DIRECT_MCAP_READER_HPP_
#define ENGRAM_ROS__DIRECT_MCAP_READER_HPP_

#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>

#include "engram_ros/captured_input.hpp"

namespace engram_ros {

enum class DirectMcapStatus : std::uint8_t {
  kReady,
  kInput,
  // The public rosbag2 reader cannot distinguish verified EOF from a logged
  // storage problem. This status is deliberately not a clean-artifact receipt.
  kStorageExhaustedUnverified,
  kNotOpen,
  kInvalidConfiguration,
  kOpenFailed,
  kTopicNotFound,
  kAmbiguousTopic,
  kInterfaceTypeMismatch,
  kSerializationFormatMismatch,
  kTypeDescriptionHashMismatch,
  kOversize,
  kAllocationFailure,
  kReadFailed,
};

[[nodiscard]] const char* direct_mcap_status_name(DirectMcapStatus status) noexcept;

struct DirectMcapReadResult {
  DirectMcapStatus status;
  std::optional<CapturedRosInput> input;
};

// Streaming adapter over rosbag2's direct MCAP storage reader. The upstream
// dependency is hidden behind this interface and never becomes an EMP contract.
class DirectMcapReader final {
 public:
  DirectMcapReader() noexcept;
  ~DirectMcapReader();

  DirectMcapReader(const DirectMcapReader&) = delete;
  DirectMcapReader& operator=(const DirectMcapReader&) = delete;
  DirectMcapReader(DirectMcapReader&&) noexcept;
  DirectMcapReader& operator=(DirectMcapReader&&) noexcept;

  [[nodiscard]] DirectMcapStatus open(const std::string& uri, RosBindingHandle binding,
                                      std::size_t maximum_serialized_bytes) noexcept;
  [[nodiscard]] DirectMcapReadResult read_next() noexcept;

 private:
  class Implementation;
  std::unique_ptr<Implementation> implementation_;
};

}  // namespace engram_ros

#endif  // ENGRAM_ROS__DIRECT_MCAP_READER_HPP_
