#ifndef ENGRAM_ROS__LIFECYCLE_NODE_HPP_
#define ENGRAM_ROS__LIFECYCLE_NODE_HPP_

#include <array>
#include <atomic>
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

#include "engram_ros/intake_queue.hpp"

namespace engram_ros {

class EngramRosLifecycleNode final : public rclcpp_lifecycle::LifecycleNode {
 public:
  explicit EngramRosLifecycleNode(const rclcpp::NodeOptions& options = rclcpp::NodeOptions());

  [[nodiscard]] IntakeResult configuration_result() const noexcept;
  [[nodiscard]] std::uint64_t result_count(IntakeResult result) const noexcept;
  [[nodiscard]] std::size_t queued_item_count() const noexcept;
  [[nodiscard]] std::size_t queued_byte_count() const noexcept;
  [[nodiscard]] std::optional<CapturedRosInput> try_take() noexcept;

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

  void record_result(IntakeResult result) noexcept;
  void receive(const std::shared_ptr<BoundedIntakeQueue>& queue,
               const std::shared_ptr<const SourceConfiguration>& configuration,
               const std::shared_ptr<rclcpp::SerializedMessage>& message,
               const rclcpp::MessageInfo& message_info) noexcept;
  void stop_subscription() noexcept;
  void clear_configuration() noexcept;

  mutable std::mutex state_mutex_;
  std::shared_ptr<BoundedIntakeQueue> queue_;
  std::shared_ptr<const SourceConfiguration> configuration_;
  std::shared_ptr<rcpputils::SharedLibrary> type_support_library_;
  std::shared_ptr<rclcpp::GenericSubscription> subscription_;
  std::array<std::atomic<std::uint64_t>, kIntakeResultCount> result_counts_{};
  std::atomic<IntakeResult> configuration_result_{IntakeResult::kInvalidSourceConfiguration};
};

}  // namespace engram_ros

#endif  // ENGRAM_ROS__LIFECYCLE_NODE_HPP_
