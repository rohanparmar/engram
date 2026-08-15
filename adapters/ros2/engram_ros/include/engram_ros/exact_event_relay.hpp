#ifndef ENGRAM_ROS__EXACT_EVENT_RELAY_HPP_
#define ENGRAM_ROS__EXACT_EVENT_RELAY_HPP_

#include <array>
#include <cstdint>
#include <optional>
#include <span>
#include <variant>
#include <vector>

#include "engram_ros/captured_input.hpp"

namespace engram_ros {

inline constexpr std::size_t kMaximumExactEventWireBytes = 1'048'576;
// PLAIN_CDR/XCDRv1 encapsulation plus the bounded uint8 sequence length. The
// Event bound is four-byte aligned, so valid terminal CDR padding cannot make a
// legal carrier larger than this value.
inline constexpr std::size_t kMaximumExactEventCarrierBytes = kMaximumExactEventWireBytes + 8;

enum class PrepareError : std::uint8_t {
  kBindingMismatch,
  kMalformedCarrier,
  kEmptyEvent,
  kOversizeEvent,
  kMalformedEvent,
  kEventResourceLimit,
  kInvalidEventIdentity,
  kHashFailure,
  kAllocationFailure,
};

class PendingEventWire final {
 public:
  PendingEventWire(const PendingEventWire&) = delete;
  PendingEventWire& operator=(const PendingEventWire&) = delete;
  PendingEventWire(PendingEventWire&&) noexcept = default;
  PendingEventWire& operator=(PendingEventWire&&) noexcept = default;

  [[nodiscard]] std::span<const std::uint8_t> exact_wire() const noexcept;
  [[nodiscard]] const std::array<std::uint8_t, 32>& batch_hash() const noexcept;
  [[nodiscard]] const std::array<std::uint8_t, 16>& event_id() const noexcept;
  [[nodiscard]] const std::array<std::uint8_t, 16>& tenant_id() const noexcept;
  [[nodiscard]] const std::array<std::uint8_t, 16>& site_id() const noexcept;
  [[nodiscard]] const std::array<std::uint8_t, 16>& source_actor_id() const noexcept;
  [[nodiscard]] const std::array<std::uint8_t, 16>& robot_id() const noexcept;
  [[nodiscard]] const std::array<std::uint8_t, 16>& robot_boot_id() const noexcept;
  [[nodiscard]] const std::array<std::uint8_t, 16>& trace_id() const noexcept;
  [[nodiscard]] std::uint64_t source_sequence() const noexcept;

 private:
  PendingEventWire(std::vector<std::uint8_t> exact_wire, std::array<std::uint8_t, 32> batch_hash,
                   std::array<std::uint8_t, 16> event_id, std::array<std::uint8_t, 16> tenant_id,
                   std::array<std::uint8_t, 16> site_id,
                   std::array<std::uint8_t, 16> source_actor_id,
                   std::array<std::uint8_t, 16> robot_id,
                   std::array<std::uint8_t, 16> robot_boot_id,
                   std::array<std::uint8_t, 16> trace_id, std::uint64_t source_sequence) noexcept;

  std::vector<std::uint8_t> exact_wire_;
  std::array<std::uint8_t, 32> batch_hash_{};
  std::array<std::uint8_t, 16> event_id_{};
  std::array<std::uint8_t, 16> tenant_id_{};
  std::array<std::uint8_t, 16> site_id_{};
  std::array<std::uint8_t, 16> source_actor_id_{};
  std::array<std::uint8_t, 16> robot_id_{};
  std::array<std::uint8_t, 16> robot_boot_id_{};
  std::array<std::uint8_t, 16> trace_id_{};
  std::uint64_t source_sequence_{0};

  friend std::variant<PendingEventWire, PrepareError> prepare_exact_event(
      const CapturedRosInput& input) noexcept;
};

using PrepareResult = std::variant<PendingEventWire, PrepareError>;

[[nodiscard]] PrepareResult prepare_exact_event(const CapturedRosInput& input) noexcept;

enum class AppendDisposition : std::uint8_t {
  kRetryIdentical,
  kDurableAccepted,
  kDurableDuplicate,
  kRejected,
  kQuarantined,
  kFatal,
};

struct AppendAttempt {
  AppendDisposition disposition{AppendDisposition::kFatal};
  std::int32_t reason{0};
};

class EventAppendPort {
 public:
  virtual ~EventAppendPort() = default;
  [[nodiscard]] virtual AppendAttempt append(const PendingEventWire& event) noexcept = 0;
};

enum class RelayStepCode : std::uint8_t {
  kIdle,
  kInputWhilePending,
  kPrepareRejected,
  kRetryPending,
  kDurableAccepted,
  kDurableDuplicate,
  kRejected,
  kQuarantined,
  kFatal,
};

struct RelayStepResult {
  RelayStepCode code{RelayStepCode::kIdle};
  std::optional<PrepareError> prepare_error;
  std::int32_t reason{0};
  std::optional<CapturedRosInput> unconsumed_input;
};

class ExactEventRelay final {
 public:
  explicit ExactEventRelay(EventAppendPort& appender) noexcept;

  ExactEventRelay(const ExactEventRelay&) = delete;
  ExactEventRelay& operator=(const ExactEventRelay&) = delete;
  ExactEventRelay(ExactEventRelay&&) = delete;
  ExactEventRelay& operator=(ExactEventRelay&&) = delete;

  [[nodiscard]] RelayStepResult step(std::optional<CapturedRosInput> input) noexcept;
  [[nodiscard]] bool has_pending() const noexcept;
  [[nodiscard]] bool fatal() const noexcept;
  [[nodiscard]] const PendingEventWire* pending() const noexcept;

 private:
  EventAppendPort* appender_;
  std::optional<PendingEventWire> pending_;
  bool fatal_{false};
};

}  // namespace engram_ros

#endif  // ENGRAM_ROS__EXACT_EVENT_RELAY_HPP_
