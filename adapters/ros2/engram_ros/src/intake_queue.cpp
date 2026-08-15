#include "engram_ros/intake_queue.hpp"

#include <new>
#include <stdexcept>
#include <utility>
#include <variant>

namespace engram_ros {

IntakeResult validate_intake_limits(const IntakeLimits& limits) noexcept {
  if (limits.max_items == 0 || limits.max_bytes == 0 || limits.max_message_bytes == 0 ||
      limits.max_message_bytes > limits.max_bytes) {
    return IntakeResult::kInvalidQueueConfiguration;
  }
  return IntakeResult::kAccepted;
}

const char* intake_result_name(const IntakeResult result) noexcept {
  switch (result) {
    case IntakeResult::kAccepted:
      return "accepted";
    case IntakeResult::kInactive:
      return "inactive";
    case IntakeResult::kQueueFull:
      return "queue_full";
    case IntakeResult::kOversize:
      return "oversize";
    case IntakeResult::kInvalidClockUncertainty:
      return "invalid_clock_uncertainty";
    case IntakeResult::kInvalidQueueConfiguration:
      return "invalid_queue_configuration";
    case IntakeResult::kInvalidSourceConfiguration:
      return "invalid_source_configuration";
  }
  return "invalid_queue_configuration";
}

BoundedIntakeQueue::BoundedIntakeQueue(const IntakeLimits limits) : limits_(limits) {}

IntakeResult BoundedIntakeQueue::activate() noexcept {
  const auto validation = validate_intake_limits(limits_);
  if (validation != IntakeResult::kAccepted) {
    return validation;
  }
  std::lock_guard lock(mutex_);
  active_ = true;
  return IntakeResult::kAccepted;
}

void BoundedIntakeQueue::deactivate() noexcept {
  std::lock_guard lock(mutex_);
  active_ = false;
}

void BoundedIntakeQueue::clear() noexcept {
  std::lock_guard lock(mutex_);
  active_ = false;
  items_.clear();
  byte_count_ = 0;
}

IntakeResult BoundedIntakeQueue::try_push(
    RosBindingHandle binding, LiveDdsProvenance provenance,
    const std::span<const std::uint8_t> serialized_bytes) noexcept {
  const auto validation = validate_intake_limits(limits_);
  if (validation != IntakeResult::kAccepted) {
    return validation;
  }
  if (binding == nullptr) {
    return IntakeResult::kInvalidSourceConfiguration;
  }
  if (serialized_bytes.size() > limits_.max_message_bytes) {
    return IntakeResult::kOversize;
  }

  std::unique_lock lock(mutex_, std::try_to_lock);
  if (!lock.owns_lock()) {
    return IntakeResult::kQueueFull;
  }
  if (!active_) {
    return IntakeResult::kInactive;
  }
  if (items_.size() >= limits_.max_items ||
      serialized_bytes.size() > limits_.max_bytes - byte_count_) {
    return IntakeResult::kQueueFull;
  }

  try {
    auto captured = capture_ros_input(std::move(binding), std::move(provenance), serialized_bytes,
                                      limits_.max_message_bytes);
    if (const auto* error = std::get_if<CaptureError>(&captured); error != nullptr) {
      return *error == CaptureError::kOversize ? IntakeResult::kOversize : IntakeResult::kQueueFull;
    }
    items_.push_back(std::get<CapturedRosInput>(std::move(captured)));
  } catch (const std::bad_alloc&) {
    return IntakeResult::kQueueFull;
  } catch (const std::length_error&) {
    return IntakeResult::kQueueFull;
  }
  byte_count_ += serialized_bytes.size();
  return IntakeResult::kAccepted;
}

std::optional<CapturedRosInput> BoundedIntakeQueue::try_pop() noexcept {
  std::unique_lock lock(mutex_, std::try_to_lock);
  if (!lock.owns_lock() || items_.empty()) {
    return std::nullopt;
  }

  auto item = std::move(items_.front());
  items_.pop_front();
  byte_count_ -= item.byte_size();
  return item;
}

bool BoundedIntakeQueue::active() const noexcept {
  std::lock_guard lock(mutex_);
  return active_;
}

std::size_t BoundedIntakeQueue::item_count() const noexcept {
  std::lock_guard lock(mutex_);
  return items_.size();
}

std::size_t BoundedIntakeQueue::byte_count() const noexcept {
  std::lock_guard lock(mutex_);
  return byte_count_;
}

const IntakeLimits& BoundedIntakeQueue::limits() const noexcept { return limits_; }

}  // namespace engram_ros
