#ifndef ENGRAM_ROS__INTAKE_QUEUE_HPP_
#define ENGRAM_ROS__INTAKE_QUEUE_HPP_

#include <rmw/types.h>

#include <array>
#include <cstddef>
#include <cstdint>
#include <deque>
#include <memory>
#include <mutex>
#include <optional>
#include <span>
#include <string>
#include <vector>

namespace engram_ros {

enum class IntakeResult : std::uint8_t {
  kAccepted,
  kInactive,
  kQueueFull,
  kOversize,
  kInvalidClockUncertainty,
  kInvalidQueueConfiguration,
  kInvalidSourceConfiguration,
};

struct IntakeLimits {
  std::size_t max_items;
  std::size_t max_bytes;
  std::size_t max_message_bytes;
};

struct IntakeSourceBindingMetadata {
  std::string topic_name;
  std::string topic_type;
  std::string source_binding_id;
};

struct IntakeMetadata {
  std::shared_ptr<const IntakeSourceBindingMetadata> source_binding;
  std::int64_t source_timestamp_ns{0};
  std::int64_t received_timestamp_ns{0};
  std::uint32_t configured_clock_uncertainty_ms{0};
  std::uint64_t publication_sequence_number{RMW_MESSAGE_INFO_SEQUENCE_NUMBER_UNSUPPORTED};
  bool publication_sequence_number_supported{false};
  std::uint64_t reception_sequence_number{RMW_MESSAGE_INFO_SEQUENCE_NUMBER_UNSUPPORTED};
  bool reception_sequence_number_supported{false};
  std::array<std::uint8_t, RMW_GID_STORAGE_SIZE> publisher_gid{};
};

struct IntakeItem {
  IntakeMetadata metadata;
  std::vector<std::uint8_t> serialized_bytes;
};

[[nodiscard]] IntakeResult validate_intake_limits(const IntakeLimits& limits) noexcept;
[[nodiscard]] const char* intake_result_name(IntakeResult result) noexcept;

class BoundedIntakeQueue final {
 public:
  explicit BoundedIntakeQueue(IntakeLimits limits);

  [[nodiscard]] IntakeResult activate() noexcept;
  void deactivate() noexcept;
  void clear() noexcept;

  [[nodiscard]] IntakeResult try_push(IntakeMetadata metadata,
                                      std::span<const std::uint8_t> serialized_bytes) noexcept;
  [[nodiscard]] std::optional<IntakeItem> try_pop() noexcept;

  [[nodiscard]] bool active() const noexcept;
  [[nodiscard]] std::size_t item_count() const noexcept;
  [[nodiscard]] std::size_t byte_count() const noexcept;
  [[nodiscard]] const IntakeLimits& limits() const noexcept;

 private:
  IntakeLimits limits_;
  mutable std::mutex mutex_;
  std::deque<IntakeItem> items_;
  std::size_t byte_count_{0};
  bool active_{false};
};

}  // namespace engram_ros

#endif  // ENGRAM_ROS__INTAKE_QUEUE_HPP_
