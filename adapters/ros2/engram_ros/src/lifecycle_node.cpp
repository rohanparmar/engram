#include "engram_ros/lifecycle_node.hpp"

#include <rmw/rmw.h>

#include <algorithm>
#include <exception>
#include <limits>
#include <memory>
#include <new>
#include <rclcpp/create_generic_subscription.hpp>
#include <rclcpp/qos.hpp>
#include <rclcpp/subscription_options.hpp>
#include <rclcpp/typesupport_helpers.hpp>
#include <span>
#include <string>
#include <utility>
#include <variant>

namespace engram_ros {
namespace {

constexpr char kTypeSupportIdentifier[] = "rosidl_typesupport_cpp";

bool positive_size(const std::int64_t value, std::size_t& output) noexcept {
  if (value <= 0) {
    return false;
  }
  const auto unsigned_value = static_cast<std::uint64_t>(value);
  if (unsigned_value > std::numeric_limits<std::size_t>::max()) {
    return false;
  }
  output = static_cast<std::size_t>(unsigned_value);
  return true;
}

}  // namespace

EngramRosLifecycleNode::EngramRosLifecycleNode(const rclcpp::NodeOptions& options)
    : rclcpp_lifecycle::LifecycleNode("engram_ros_adapter", options) {
  declare_parameter<std::string>("input.topic", "");
  declare_parameter<std::string>("input.type", "");
  declare_parameter<std::string>("input.source_binding_id", "");
  declare_parameter<std::int64_t>("clock.uncertainty_ms", -1);
  declare_parameter<std::int64_t>("queue.max_items", 256);
  declare_parameter<std::int64_t>("queue.max_bytes", 16 * 1024 * 1024);
  declare_parameter<std::int64_t>("queue.max_message_bytes", 1024 * 1024);
}

IntakeResult EngramRosLifecycleNode::configuration_result() const noexcept {
  return configuration_result_.load(std::memory_order_relaxed);
}

std::uint64_t EngramRosLifecycleNode::result_count(const IntakeResult result) const noexcept {
  const auto index = static_cast<std::size_t>(result);
  if (index >= result_counts_.size()) {
    return 0;
  }
  return result_counts_[index].load(std::memory_order_relaxed);
}

std::size_t EngramRosLifecycleNode::queued_item_count() const noexcept {
  std::shared_ptr<BoundedIntakeQueue> queue;
  {
    std::lock_guard lock(state_mutex_);
    queue = queue_;
  }
  return queue == nullptr ? 0 : queue->item_count();
}

std::size_t EngramRosLifecycleNode::queued_byte_count() const noexcept {
  std::shared_ptr<BoundedIntakeQueue> queue;
  {
    std::lock_guard lock(state_mutex_);
    queue = queue_;
  }
  return queue == nullptr ? 0 : queue->byte_count();
}

std::optional<CapturedRosInput> EngramRosLifecycleNode::try_take() noexcept {
  std::shared_ptr<BoundedIntakeQueue> queue;
  {
    std::lock_guard lock(state_mutex_);
    queue = queue_;
  }
  return queue == nullptr ? std::nullopt : queue->try_pop();
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_configure(
    const rclcpp_lifecycle::State&) {
  clear_configuration();

  auto configuration = std::make_shared<SourceConfiguration>();
  const auto configured_topic = get_parameter("input.topic").as_string();
  std::string resolved_topic;
  try {
    resolved_topic =
        get_node_base_interface()->resolve_topic_or_service_name(configured_topic, false);
  } catch (const std::exception& error) {
    RCLCPP_ERROR(get_logger(), "configured ROS topic cannot be resolved: %s", error.what());
    configuration_result_.store(IntakeResult::kInvalidSourceConfiguration,
                                std::memory_order_relaxed);
    return CallbackReturn::FAILURE;
  }
  const auto* serialization_format = rmw_get_serialization_format();
  ConfiguredRosBinding source_binding{
      .resolved_topic = std::move(resolved_topic),
      .interface_type = get_parameter("input.type").as_string(),
      .serialization_format = serialization_format == nullptr ? "" : serialization_format,
      .type_description_hash = "",
      .source_binding_id = get_parameter("input.source_binding_id").as_string(),
  };
  if (source_binding.resolved_topic.empty() || source_binding.interface_type.empty() ||
      source_binding.serialization_format.empty() || source_binding.source_binding_id.empty()) {
    configuration_result_.store(IntakeResult::kInvalidSourceConfiguration,
                                std::memory_order_relaxed);
    return CallbackReturn::FAILURE;
  }

  const auto clock_uncertainty_ms = get_parameter("clock.uncertainty_ms").as_int();
  if (clock_uncertainty_ms < 0 || static_cast<std::uint64_t>(clock_uncertainty_ms) >
                                      std::numeric_limits<std::uint32_t>::max()) {
    configuration_result_.store(IntakeResult::kInvalidClockUncertainty, std::memory_order_relaxed);
    return CallbackReturn::FAILURE;
  }

  std::size_t max_items = 0;
  std::size_t max_bytes = 0;
  std::size_t max_message_bytes = 0;
  if (!positive_size(get_parameter("queue.max_items").as_int(), max_items) ||
      !positive_size(get_parameter("queue.max_bytes").as_int(), max_bytes) ||
      !positive_size(get_parameter("queue.max_message_bytes").as_int(), max_message_bytes)) {
    configuration_result_.store(IntakeResult::kInvalidQueueConfiguration,
                                std::memory_order_relaxed);
    return CallbackReturn::FAILURE;
  }

  configuration->limits = {
      .max_items = max_items,
      .max_bytes = max_bytes,
      .max_message_bytes = max_message_bytes,
  };
  configuration->subscription_topic = configured_topic;
  configuration->configured_clock_uncertainty_ms = static_cast<std::uint32_t>(clock_uncertainty_ms);
  const auto validation = validate_intake_limits(configuration->limits);
  if (validation != IntakeResult::kAccepted) {
    configuration_result_.store(validation, std::memory_order_relaxed);
    return CallbackReturn::FAILURE;
  }

  std::shared_ptr<rcpputils::SharedLibrary> type_support_library;
  try {
    type_support_library =
        rclcpp::get_typesupport_library(source_binding.interface_type, kTypeSupportIdentifier);
    static_cast<void>(rclcpp::get_message_typesupport_handle(
        source_binding.interface_type, kTypeSupportIdentifier, *type_support_library));
  } catch (const std::exception& error) {
    RCLCPP_ERROR(get_logger(), "configured ROS message type is unavailable: %s", error.what());
    configuration_result_.store(IntakeResult::kInvalidSourceConfiguration,
                                std::memory_order_relaxed);
    return CallbackReturn::FAILURE;
  }

  auto frozen_binding = freeze_ros_binding(std::move(source_binding));
  if (!std::holds_alternative<RosBindingHandle>(frozen_binding)) {
    configuration_result_.store(IntakeResult::kInvalidSourceConfiguration,
                                std::memory_order_relaxed);
    return CallbackReturn::FAILURE;
  }
  configuration->binding = std::get<RosBindingHandle>(std::move(frozen_binding));

  auto queue = std::make_shared<BoundedIntakeQueue>(configuration->limits);
  {
    std::lock_guard lock(state_mutex_);
    configuration_ = std::move(configuration);
    queue_ = std::move(queue);
    type_support_library_ = std::move(type_support_library);
  }
  configuration_result_.store(IntakeResult::kAccepted, std::memory_order_relaxed);
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_activate(
    const rclcpp_lifecycle::State&) {
  std::shared_ptr<BoundedIntakeQueue> queue;
  std::shared_ptr<const SourceConfiguration> configuration;
  std::shared_ptr<rcpputils::SharedLibrary> type_support_library;
  {
    std::lock_guard lock(state_mutex_);
    queue = queue_;
    configuration = configuration_;
    type_support_library = type_support_library_;
  }
  if (queue == nullptr || configuration == nullptr || type_support_library == nullptr) {
    return CallbackReturn::FAILURE;
  }

  const auto activation = queue->activate();
  if (activation != IntakeResult::kAccepted) {
    record_result(activation);
    return CallbackReturn::FAILURE;
  }

  try {
    auto subscription = rclcpp::create_generic_subscription(
        get_node_topics_interface(), configuration->subscription_topic,
        configuration->binding->interface_type(), rclcpp::SystemDefaultsQoS(),
        [this, queue, configuration](std::shared_ptr<rclcpp::SerializedMessage> message,
                                     const rclcpp::MessageInfo& message_info) {
          receive(queue, configuration, message, message_info);
        },
        rclcpp::SubscriptionOptions());
    std::lock_guard lock(state_mutex_);
    subscription_ = std::move(subscription);
  } catch (const std::exception& error) {
    queue->deactivate();
    RCLCPP_ERROR(get_logger(), "failed to activate ROS subscription: %s", error.what());
    return CallbackReturn::FAILURE;
  }
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_deactivate(
    const rclcpp_lifecycle::State&) {
  stop_subscription();
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_cleanup(
    const rclcpp_lifecycle::State&) {
  clear_configuration();
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_shutdown(
    const rclcpp_lifecycle::State&) {
  clear_configuration();
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_error(
    const rclcpp_lifecycle::State&) {
  clear_configuration();
  return CallbackReturn::SUCCESS;
}

void EngramRosLifecycleNode::record_result(const IntakeResult result) noexcept {
  const auto index = static_cast<std::size_t>(result);
  if (index < result_counts_.size()) {
    result_counts_[index].fetch_add(1, std::memory_order_relaxed);
  }
}

void EngramRosLifecycleNode::receive(
    const std::shared_ptr<BoundedIntakeQueue>& queue,
    const std::shared_ptr<const SourceConfiguration>& configuration,
    const std::shared_ptr<rclcpp::SerializedMessage>& message,
    const rclcpp::MessageInfo& message_info) noexcept {
  try {
    const auto& rmw_info = message_info.get_rmw_message_info();
    LiveDdsProvenance provenance;
    provenance.source_timestamp_ns = rmw_info.source_timestamp;
    provenance.received_timestamp_ns = rmw_info.received_timestamp;
    provenance.configured_clock_uncertainty_ms = configuration->configured_clock_uncertainty_ms;
    if (rmw_info.publication_sequence_number != RMW_MESSAGE_INFO_SEQUENCE_NUMBER_UNSUPPORTED) {
      provenance.publication_sequence = rmw_info.publication_sequence_number;
    }
    if (rmw_info.reception_sequence_number != RMW_MESSAGE_INFO_SEQUENCE_NUMBER_UNSUPPORTED) {
      provenance.reception_sequence = rmw_info.reception_sequence_number;
    }
    std::copy(std::begin(rmw_info.publisher_gid.data), std::end(rmw_info.publisher_gid.data),
              provenance.publisher_gid.begin());

    const auto& serialized = message->get_rcl_serialized_message();
    record_result(queue->try_push(
        configuration->binding, std::move(provenance),
        std::span<const std::uint8_t>(serialized.buffer, serialized.buffer_length)));
  } catch (const std::bad_alloc&) {
    record_result(IntakeResult::kQueueFull);
  }
}

void EngramRosLifecycleNode::stop_subscription() noexcept {
  std::shared_ptr<BoundedIntakeQueue> queue;
  std::shared_ptr<rclcpp::GenericSubscription> subscription;
  {
    std::lock_guard lock(state_mutex_);
    queue = queue_;
    subscription = std::move(subscription_);
  }
  if (queue != nullptr) {
    queue->deactivate();
  }
  if (subscription != nullptr) {
    subscription->disable_callbacks();
  }
}

void EngramRosLifecycleNode::clear_configuration() noexcept {
  stop_subscription();

  std::shared_ptr<BoundedIntakeQueue> queue;
  {
    std::lock_guard lock(state_mutex_);
    queue = std::move(queue_);
    configuration_.reset();
    type_support_library_.reset();
  }
  if (queue != nullptr) {
    queue->clear();
  }
}

}  // namespace engram_ros
