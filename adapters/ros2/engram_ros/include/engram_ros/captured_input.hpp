#ifndef ENGRAM_ROS__CAPTURED_INPUT_HPP_
#define ENGRAM_ROS__CAPTURED_INPUT_HPP_

#include <rmw/types.h>

#include <array>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <span>
#include <string>
#include <variant>
#include <vector>

namespace engram_ros {

// This is an adapter-internal capture contract, not an accepted EMP or ROS
// semantic profile. It deliberately stops before Event identity, time, mapping,
// transform, clock-authority, and durable-append decisions.
struct ConfiguredRosBinding {
  std::string resolved_topic;
  std::string interface_type;
  std::string serialization_format;
  std::string type_description_hash;
  std::string source_binding_id;
};

struct LiveDdsProvenance {
  std::int64_t source_timestamp_ns{0};
  std::int64_t received_timestamp_ns{0};
  std::optional<std::uint32_t> configured_clock_uncertainty_ms;
  std::optional<std::uint64_t> publication_sequence;
  std::optional<std::uint64_t> reception_sequence;
  std::array<std::uint8_t, RMW_GID_STORAGE_SIZE> publisher_gid{};
};

struct DirectMcapProvenance {
  std::uint16_t storage_topic_id{0};
  std::uint64_t reader_record_index{0};
  std::int64_t publish_timestamp_ns{0};
  std::int64_t log_timestamp_ns{0};
  std::optional<std::uint32_t> message_sequence;
};

using RosTransportProvenance = std::variant<LiveDdsProvenance, DirectMcapProvenance>;

enum class CaptureError : std::uint8_t {
  kInvalidBinding,
  kInvalidCaptureLimit,
  kOversize,
  kAllocationFailure,
};

[[nodiscard]] const char* capture_error_name(CaptureError error) noexcept;

class FrozenRosBinding final {
 public:
  [[nodiscard]] const std::string& resolved_topic() const noexcept;
  [[nodiscard]] const std::string& interface_type() const noexcept;
  [[nodiscard]] const std::string& serialization_format() const noexcept;
  [[nodiscard]] const std::string& type_description_hash() const noexcept;
  [[nodiscard]] const std::string& source_binding_id() const noexcept;

 private:
  explicit FrozenRosBinding(ConfiguredRosBinding configuration) noexcept;

  ConfiguredRosBinding configuration_;

  friend std::variant<std::shared_ptr<const FrozenRosBinding>, CaptureError> freeze_ros_binding(
      ConfiguredRosBinding configuration) noexcept;
};

using RosBindingHandle = std::shared_ptr<const FrozenRosBinding>;
using FreezeBindingResult = std::variant<RosBindingHandle, CaptureError>;

[[nodiscard]] FreezeBindingResult freeze_ros_binding(ConfiguredRosBinding configuration) noexcept;

class CapturedRosInput final {
 public:
  CapturedRosInput(const CapturedRosInput&) = delete;
  CapturedRosInput& operator=(const CapturedRosInput&) = delete;
  CapturedRosInput(CapturedRosInput&&) noexcept = default;
  CapturedRosInput& operator=(CapturedRosInput&&) noexcept = default;

  [[nodiscard]] const FrozenRosBinding& binding() const noexcept;
  [[nodiscard]] std::span<const std::uint8_t> exact_bytes() const noexcept;
  [[nodiscard]] std::size_t byte_size() const noexcept;
  [[nodiscard]] const RosTransportProvenance& provenance() const noexcept;

 private:
  CapturedRosInput(RosBindingHandle binding, std::vector<std::uint8_t> exact_bytes,
                   RosTransportProvenance provenance) noexcept;

  RosBindingHandle binding_;
  std::vector<std::uint8_t> exact_bytes_;
  RosTransportProvenance provenance_;

  friend std::variant<CapturedRosInput, CaptureError> capture_ros_input(
      RosBindingHandle binding, RosTransportProvenance provenance,
      std::span<const std::uint8_t> exact_bytes, std::size_t maximum_serialized_bytes) noexcept;
};

using CaptureResult = std::variant<CapturedRosInput, CaptureError>;

[[nodiscard]] CaptureResult capture_ros_input(RosBindingHandle binding,
                                              RosTransportProvenance provenance,
                                              std::span<const std::uint8_t> exact_bytes,
                                              std::size_t maximum_serialized_bytes) noexcept;

// Compares only the transport-neutral captured facts. This is not
// ros-semantic-v1 or EventEnvelope equality.
[[nodiscard]] bool same_captured_content(const CapturedRosInput& left,
                                         const CapturedRosInput& right) noexcept;

}  // namespace engram_ros

#endif  // ENGRAM_ROS__CAPTURED_INPUT_HPP_
