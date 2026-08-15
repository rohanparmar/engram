#ifndef ENGRAM_ROS__LIFECYCLE_NODE_HPP_
#define ENGRAM_ROS__LIFECYCLE_NODE_HPP_

#include <array>
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <mutex>
#include <optional>
#include <rclcpp/generic_subscription.hpp>
#include <rclcpp/message_info.hpp>
#include <rclcpp/node_options.hpp>
#include <rclcpp/serialized_message.hpp>
#include <rclcpp_lifecycle/lifecycle_node.hpp>
#include <rcpputils/shared_library.hpp>
#include <string>
#include <thread>

#include "engram_ros/exact_event_appender.hpp"
#include "engram_ros/exact_event_relay.hpp"
#include "engram_ros/intake_queue.hpp"

namespace engram_ros {

class EngramRosLifecycleNode final : public rclcpp_lifecycle::LifecycleNode {
 public:
  explicit EngramRosLifecycleNode(const rclcpp::NodeOptions& options = rclcpp::NodeOptions());
  ~EngramRosLifecycleNode() override;

  [[nodiscard]] IntakeResult configuration_result() const noexcept;
  [[nodiscard]] std::uint64_t result_count(IntakeResult result) const noexcept;
  [[nodiscard]] std::size_t queued_item_count() const noexcept;
  [[nodiscard]] std::size_t queued_byte_count() const noexcept;
  [[nodiscard]] std::optional<CapturedRosInput> try_take() noexcept;
  [[nodiscard]] bool relay_enabled() const noexcept;
  [[nodiscard]] bool relay_has_pending() const noexcept;
  [[nodiscard]] std::uint64_t relay_result_count(RelayStepCode result) const noexcept;

 protected:
  CallbackReturn on_configure(const rclcpp_lifecycle::State& previous_state) override;
  CallbackReturn on_activate(const rclcpp_lifecycle::State& previous_state) override;
  CallbackReturn on_deactivate(const rclcpp_lifecycle::State& previous_state) override;
  CallbackReturn on_cleanup(const rclcpp_lifecycle::State& previous_state) override;
  CallbackReturn on_shutdown(const rclcpp_lifecycle::State& previous_state) override;
  CallbackReturn on_error(const rclcpp_lifecycle::State& previous_state) override;

 private:
  struct SourceConfiguration {
    std::string subscription_topic;
    RosBindingHandle binding;
    IntakeLimits limits;
    std::uint32_t configured_clock_uncertainty_ms;
  };

  static constexpr std::size_t kIntakeResultCount =
      static_cast<std::size_t>(IntakeResult::kInvalidSourceConfiguration) + 1;
  static constexpr std::size_t kRelayStepResultCount =
      static_cast<std::size_t>(RelayStepCode::kFatal) + 1;

  void record_result(IntakeResult result) noexcept;
  void record_relay_result(RelayStepCode result) noexcept;
  void receive(const std::shared_ptr<BoundedIntakeQueue>& queue,
               const std::shared_ptr<const SourceConfiguration>& configuration,
               const std::shared_ptr<rclcpp::SerializedMessage>& message,
               const rclcpp::MessageInfo& message_info) noexcept;
  void stop_subscription() noexcept;
  bool start_relay_worker(const std::shared_ptr<BoundedIntakeQueue>& queue) noexcept;
  void run_relay_worker(std::stop_token stop_token,
                        std::shared_ptr<BoundedIntakeQueue> queue) noexcept;
  [[nodiscard]] bool drain_relay_worker() noexcept;
  void stop_relay_worker() noexcept;
  void clear_configuration() noexcept;

  mutable std::mutex state_mutex_;
  std::shared_ptr<BoundedIntakeQueue> queue_;
  std::shared_ptr<const SourceConfiguration> configuration_;
  std::shared_ptr<rcpputils::SharedLibrary> type_support_library_;
  std::shared_ptr<rclcpp::GenericSubscription> subscription_;
  std::unique_ptr<GrpcLocalEventAppender> relay_appender_;
  std::unique_ptr<ExactEventRelay> relay_;
  mutable std::mutex relay_mutex_;
  std::condition_variable relay_cv_;
  std::jthread relay_worker_;
  bool relay_drain_requested_{false};
  bool relay_worker_done_{true};
  std::chrono::steady_clock::time_point relay_drain_deadline_{};
  std::optional<CapturedRosInput> relay_unresolved_input_;
  std::array<std::atomic<std::uint64_t>, kIntakeResultCount> result_counts_{};
  std::array<std::atomic<std::uint64_t>, kRelayStepResultCount> relay_result_counts_{};
  std::atomic<IntakeResult> configuration_result_{IntakeResult::kInvalidSourceConfiguration};
  std::atomic<bool> relay_enabled_{false};
  std::atomic<bool> relay_pending_{false};
};

}  // namespace engram_ros

#endif  // ENGRAM_ROS__LIFECYCLE_NODE_HPP_
