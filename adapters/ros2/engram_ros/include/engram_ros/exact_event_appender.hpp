#ifndef ENGRAM_ROS__EXACT_EVENT_APPENDER_HPP_
#define ENGRAM_ROS__EXACT_EVENT_APPENDER_HPP_

#include <array>
#include <chrono>
#include <cstdint>
#include <memory>
#include <string>
#include <variant>

#include "engram_ros/exact_event_relay.hpp"

namespace engram_ros {

// Transport authentication remains owned by local engramd. These values are
// trusted process configuration, not assertions copied from the ROS payload.
struct GrpcLocalEventAppenderConfig {
  std::string endpoint;
  std::array<std::uint8_t, 16> tenant_id{};
  std::array<std::uint8_t, 16> site_id{};
  std::array<std::uint8_t, 16> principal_id{};
  std::array<std::uint8_t, 16> robot_id{};
  std::string purpose;
  std::chrono::milliseconds deadline{0};
  std::array<std::uint8_t, 8> span_id{};
};

enum class GrpcLocalEventAppenderConfigError : std::uint8_t {
  kInvalidEndpoint,
  kInvalidIdentity,
  kInvalidPurpose,
  kInvalidDeadline,
  kInvalidSpanId,
  kAllocationFailure,
  kTransportInitializationFailure,
};

class GrpcLocalEventAppender final : public EventAppendPort {
 public:
  ~GrpcLocalEventAppender() override;

  GrpcLocalEventAppender(const GrpcLocalEventAppender&) = delete;
  GrpcLocalEventAppender& operator=(const GrpcLocalEventAppender&) = delete;
  GrpcLocalEventAppender(GrpcLocalEventAppender&&) = delete;
  GrpcLocalEventAppender& operator=(GrpcLocalEventAppender&&) = delete;

  [[nodiscard]] AppendAttempt append(const PendingEventWire& event) noexcept override;

 private:
  struct Impl;
  explicit GrpcLocalEventAppender(std::unique_ptr<Impl> impl) noexcept;

  std::unique_ptr<Impl> impl_;

  friend std::variant<std::unique_ptr<GrpcLocalEventAppender>, GrpcLocalEventAppenderConfigError>
  make_grpc_local_event_appender(GrpcLocalEventAppenderConfig config) noexcept;
};

using MakeGrpcLocalEventAppenderResult =
    std::variant<std::unique_ptr<GrpcLocalEventAppender>, GrpcLocalEventAppenderConfigError>;

[[nodiscard]] MakeGrpcLocalEventAppenderResult make_grpc_local_event_appender(
    GrpcLocalEventAppenderConfig config) noexcept;

}  // namespace engram_ros

#endif  // ENGRAM_ROS__EXACT_EVENT_APPENDER_HPP_
