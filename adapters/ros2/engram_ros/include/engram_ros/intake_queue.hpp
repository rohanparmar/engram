#ifndef ENGRAM_ROS__INTAKE_QUEUE_HPP_
#define ENGRAM_ROS__INTAKE_QUEUE_HPP_

#include <cstddef>
#include <cstdint>
#include <deque>
#include <mutex>
#include <optional>
#include <span>

#include "engram_ros/captured_input.hpp"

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

[[nodiscard]] IntakeResult validate_intake_limits(const IntakeLimits& limits) noexcept;
[[nodiscard]] const char* intake_result_name(IntakeResult result) noexcept;

class BoundedIntakeQueue final {
 public:
  explicit BoundedIntakeQueue(IntakeLimits limits);

  [[nodiscard]] IntakeResult activate() noexcept;
  void deactivate() noexcept;
  void clear() noexcept;

  [[nodiscard]] IntakeResult try_push(RosBindingHandle binding, LiveDdsProvenance provenance,
                                      std::span<const std::uint8_t> serialized_bytes) noexcept;
  [[nodiscard]] std::optional<CapturedRosInput> try_pop() noexcept;

  [[nodiscard]] bool active() const noexcept;
  [[nodiscard]] std::size_t item_count() const noexcept;
  [[nodiscard]] std::size_t byte_count() const noexcept;
  [[nodiscard]] const IntakeLimits& limits() const noexcept;

 private:
  IntakeLimits limits_;
  mutable std::mutex mutex_;
  std::deque<CapturedRosInput> items_;
  std::size_t byte_count_{0};
  bool active_{false};
};

}  // namespace engram_ros

#endif  // ENGRAM_ROS__INTAKE_QUEUE_HPP_
