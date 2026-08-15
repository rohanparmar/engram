#include "engram_ros/lifecycle_node.hpp"

#include <rmw/rmw.h>

#include <algorithm>
#include <array>
#include <chrono>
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
#include <string_view>
#include <thread>
#include <utility>
#include <variant>

namespace engram_ros {
namespace {

constexpr char kTypeSupportIdentifier[] = "rosidl_typesupport_cpp";
constexpr char kExactEventWireType[] = "engram_ros/msg/ExactEventWire";
constexpr auto kMaximumRelayDeadline = std::chrono::seconds(5);
constexpr auto kRelayDrainTimeout = std::chrono::seconds(5);
constexpr auto kInitialRetryDelay = std::chrono::milliseconds(25);
constexpr auto kMaximumRetryDelay = std::chrono::milliseconds(500);

std::optional<std::uint8_t> hex_nibble(const char value) noexcept {
  if (value >= '0' && value <= '9') {
    return static_cast<std::uint8_t>(value - '0');
  }
  if (value >= 'a' && value <= 'f') {
    return static_cast<std::uint8_t>(value - 'a' + 10);
  }
  if (value >= 'A' && value <= 'F') {
    return static_cast<std::uint8_t>(value - 'A' + 10);
  }
  return std::nullopt;
}

template <std::size_t Size>
bool parse_hex_bytes(const std::string_view text, std::array<std::uint8_t, Size>& output) noexcept {
  if (text.size() != Size * 2) {
    return false;
  }
  for (std::size_t index = 0; index < Size; ++index) {
    const auto high = hex_nibble(text[index * 2]);
    const auto low = hex_nibble(text[index * 2 + 1]);
    if (!high.has_value() || !low.has_value()) {
      return false;
    }
    output[index] = static_cast<std::uint8_t>((*high << 4U) | *low);
  }
  return true;
}

bool parse_uuid(const std::string_view text, std::array<std::uint8_t, 16>& output) noexcept {
  if (text.size() != 36 || text[8] != '-' || text[13] != '-' || text[18] != '-' ||
      text[23] != '-') {
    return false;
  }
  std::array<char, 32> compact{};
  std::size_t compact_index = 0;
  for (const auto character : text) {
    if (character != '-') {
      if (compact_index >= compact.size()) {
        return false;
      }
      compact[compact_index++] = character;
    }
  }
  return compact_index == compact.size() &&
         parse_hex_bytes(std::string_view(compact.data(), compact.size()), output);
}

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
  declare_parameter<std::int64_t>("queue.max_message_bytes", kMaximumExactEventCarrierBytes);
  declare_parameter<std::string>("relay.endpoint", "");
  declare_parameter<std::string>("relay.tenant_id", "");
  declare_parameter<std::string>("relay.site_id", "");
  declare_parameter<std::string>("relay.principal_id", "");
  declare_parameter<std::string>("relay.robot_id", "");
  declare_parameter<std::string>("relay.purpose", "");
  declare_parameter<std::int64_t>("relay.deadline_ms", 1'000);
  declare_parameter<std::string>("relay.span_id", "");
}

EngramRosLifecycleNode::~EngramRosLifecycleNode() {
  stop_subscription();
  if (!drain_relay_worker()) {
    RCLCPP_ERROR(get_logger(),
                 "node destruction left unresolved exact-event candidate input after bounded "
                 "drain");
  }
  clear_configuration();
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
  if (relay_enabled()) {
    return std::nullopt;
  }
  std::shared_ptr<BoundedIntakeQueue> queue;
  {
    std::lock_guard lock(state_mutex_);
    queue = queue_;
  }
  return queue == nullptr ? std::nullopt : queue->try_pop();
}

bool EngramRosLifecycleNode::relay_enabled() const noexcept {
  return relay_enabled_.load(std::memory_order_acquire);
}

bool EngramRosLifecycleNode::relay_has_pending() const noexcept {
  return relay_pending_.load(std::memory_order_acquire);
}

std::uint64_t EngramRosLifecycleNode::relay_result_count(
    const RelayStepCode result) const noexcept {
  const auto index = static_cast<std::size_t>(result);
  if (index >= relay_result_counts_.size()) {
    return 0;
  }
  return relay_result_counts_[index].load(std::memory_order_relaxed);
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

  const auto relay_endpoint = get_parameter("relay.endpoint").as_string();
  const auto relay_tenant_id = get_parameter("relay.tenant_id").as_string();
  const auto relay_site_id = get_parameter("relay.site_id").as_string();
  const auto relay_principal_id = get_parameter("relay.principal_id").as_string();
  const auto relay_robot_id = get_parameter("relay.robot_id").as_string();
  const auto relay_purpose = get_parameter("relay.purpose").as_string();
  const auto relay_span_id = get_parameter("relay.span_id").as_string();
  const std::array<std::string_view, 7> relay_required_strings{
      relay_endpoint, relay_tenant_id, relay_site_id, relay_principal_id,
      relay_robot_id, relay_purpose,   relay_span_id};
  const auto configured_relay_fields = std::ranges::count_if(
      relay_required_strings, [](const std::string_view value) { return !value.empty(); });
  const bool relay_requested = configured_relay_fields != 0;
  if (relay_requested && configured_relay_fields != relay_required_strings.size()) {
    configuration_result_.store(IntakeResult::kInvalidSourceConfiguration,
                                std::memory_order_relaxed);
    return CallbackReturn::FAILURE;
  }

  std::unique_ptr<GrpcLocalEventAppender> relay_appender;
  std::unique_ptr<ExactEventRelay> relay;
  if (relay_requested) {
    const auto relay_deadline_ms = get_parameter("relay.deadline_ms").as_int();
    GrpcLocalEventAppenderConfig relay_config{.endpoint = relay_endpoint, .purpose = relay_purpose};
    if (source_binding.interface_type != kExactEventWireType ||
        configuration->limits.max_message_bytes < kMaximumExactEventCarrierBytes ||
        relay_deadline_ms <= 0 ||
        relay_deadline_ms >
            std::chrono::duration_cast<std::chrono::milliseconds>(kMaximumRelayDeadline).count() ||
        !parse_uuid(relay_tenant_id, relay_config.tenant_id) ||
        !parse_uuid(relay_site_id, relay_config.site_id) ||
        !parse_uuid(relay_principal_id, relay_config.principal_id) ||
        !parse_uuid(relay_robot_id, relay_config.robot_id) ||
        !parse_hex_bytes(relay_span_id, relay_config.span_id)) {
      configuration_result_.store(IntakeResult::kInvalidSourceConfiguration,
                                  std::memory_order_relaxed);
      return CallbackReturn::FAILURE;
    }
    relay_config.deadline = std::chrono::milliseconds(relay_deadline_ms);
    auto created_appender = make_grpc_local_event_appender(std::move(relay_config));
    if (!std::holds_alternative<std::unique_ptr<GrpcLocalEventAppender>>(created_appender)) {
      configuration_result_.store(IntakeResult::kInvalidSourceConfiguration,
                                  std::memory_order_relaxed);
      return CallbackReturn::FAILURE;
    }
    relay_appender = std::get<std::unique_ptr<GrpcLocalEventAppender>>(std::move(created_appender));
    try {
      relay = std::make_unique<ExactEventRelay>(*relay_appender);
    } catch (const std::bad_alloc&) {
      configuration_result_.store(IntakeResult::kInvalidSourceConfiguration,
                                  std::memory_order_relaxed);
      return CallbackReturn::FAILURE;
    }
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
    relay_appender_ = std::move(relay_appender);
    relay_ = std::move(relay);
  }
  relay_enabled_.store(relay_requested, std::memory_order_release);
  relay_pending_.store(false, std::memory_order_release);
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
  if (!start_relay_worker(queue)) {
    stop_subscription();
    RCLCPP_ERROR(get_logger(), "failed to start exact-event relay worker");
    return CallbackReturn::FAILURE;
  }
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_deactivate(
    const rclcpp_lifecycle::State&) {
  stop_subscription();
  if (!drain_relay_worker()) {
    RCLCPP_ERROR(get_logger(), "exact-event relay deactivation left unresolved candidate input");
    return CallbackReturn::FAILURE;
  }
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_cleanup(
    const rclcpp_lifecycle::State&) {
  if (relay_has_pending()) {
    RCLCPP_ERROR(get_logger(), "refusing cleanup while exact-event input is unresolved");
    return CallbackReturn::FAILURE;
  }
  clear_configuration();
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_shutdown(
    const rclcpp_lifecycle::State&) {
  stop_subscription();
  if (!drain_relay_worker()) {
    RCLCPP_ERROR(get_logger(), "shutdown left unresolved exact-event candidate input");
    return CallbackReturn::FAILURE;
  }
  clear_configuration();
  return CallbackReturn::SUCCESS;
}

EngramRosLifecycleNode::CallbackReturn EngramRosLifecycleNode::on_error(
    const rclcpp_lifecycle::State&) {
  stop_subscription();
  stop_relay_worker();
  if (relay_has_pending()) {
    RCLCPP_ERROR(get_logger(), "preserving unresolved exact-event candidate after lifecycle error");
    return CallbackReturn::FAILURE;
  }
  clear_configuration();
  return CallbackReturn::SUCCESS;
}

void EngramRosLifecycleNode::record_result(const IntakeResult result) noexcept {
  const auto index = static_cast<std::size_t>(result);
  if (index < result_counts_.size()) {
    result_counts_[index].fetch_add(1, std::memory_order_relaxed);
  }
}

void EngramRosLifecycleNode::record_relay_result(const RelayStepCode result) noexcept {
  const auto index = static_cast<std::size_t>(result);
  if (index < relay_result_counts_.size()) {
    relay_result_counts_[index].fetch_add(1, std::memory_order_relaxed);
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
    const auto result =
        queue->try_push(configuration->binding, std::move(provenance),
                        std::span<const std::uint8_t>(serialized.buffer, serialized.buffer_length));
    record_result(result);
    if (result == IntakeResult::kAccepted && relay_enabled()) {
      relay_cv_.notify_one();
    }
  } catch (const std::bad_alloc&) {
    record_result(IntakeResult::kQueueFull);
  }
}

bool EngramRosLifecycleNode::start_relay_worker(
    const std::shared_ptr<BoundedIntakeQueue>& queue) noexcept {
  if (!relay_enabled()) {
    return true;
  }
  stop_relay_worker();
  {
    std::lock_guard lock(relay_mutex_);
    relay_drain_requested_ = false;
    relay_worker_done_ = false;
    relay_drain_deadline_ = {};
    relay_unresolved_input_.reset();
  }
  try {
    relay_worker_ = std::jthread(
        [this, queue](const std::stop_token stop_token) { run_relay_worker(stop_token, queue); });
  } catch (...) {
    std::lock_guard lock(relay_mutex_);
    relay_worker_done_ = true;
    relay_cv_.notify_all();
    return false;
  }
  return true;
}

void EngramRosLifecycleNode::run_relay_worker(const std::stop_token stop_token,
                                              std::shared_ptr<BoundedIntakeQueue> queue) noexcept {
  auto retry_delay = kInitialRetryDelay;
  while (!stop_token.stop_requested()) {
    bool draining = false;
    std::chrono::steady_clock::time_point drain_deadline;
    {
      std::lock_guard lock(relay_mutex_);
      draining = relay_drain_requested_;
      drain_deadline = relay_drain_deadline_;
    }
    if (draining && std::chrono::steady_clock::now() >= drain_deadline) {
      break;
    }

    std::optional<CapturedRosInput> input;
    if (relay_ != nullptr && !relay_->has_pending()) {
      input = queue->try_pop();
    }
    if ((relay_ == nullptr || !relay_->has_pending()) && !input.has_value()) {
      if (draining) {
        break;
      }
      std::unique_lock lock(relay_mutex_);
      relay_cv_.wait_for(lock, std::chrono::milliseconds(100), [&] {
        return stop_token.stop_requested() || relay_drain_requested_ || queue->item_count() != 0;
      });
      continue;
    }

    auto result = relay_->step(std::move(input));
    record_relay_result(result.code);
    if (result.unconsumed_input.has_value()) {
      std::lock_guard lock(relay_mutex_);
      relay_unresolved_input_ = std::move(result.unconsumed_input);
    }
    relay_pending_.store(relay_->has_pending() || relay_unresolved_input_.has_value(),
                         std::memory_order_release);
    if (result.code == RelayStepCode::kFatal) {
      break;
    }
    if (result.code == RelayStepCode::kRetryPending) {
      const auto wake_at =
          std::min(std::chrono::steady_clock::now() + retry_delay,
                   draining ? drain_deadline : std::chrono::steady_clock::time_point::max());
      std::unique_lock lock(relay_mutex_);
      relay_cv_.wait_until(lock, wake_at, [&] { return stop_token.stop_requested(); });
      retry_delay = std::min(retry_delay * 2, kMaximumRetryDelay);
    } else {
      retry_delay = kInitialRetryDelay;
    }
  }

  relay_pending_.store(
      (relay_ != nullptr && relay_->has_pending()) || relay_unresolved_input_.has_value(),
      std::memory_order_release);
  {
    std::lock_guard lock(relay_mutex_);
    relay_worker_done_ = true;
  }
  relay_cv_.notify_all();
}

bool EngramRosLifecycleNode::drain_relay_worker() noexcept {
  if (!relay_enabled()) {
    return true;
  }
  bool completed = false;
  {
    std::unique_lock lock(relay_mutex_);
    relay_drain_requested_ = true;
    relay_drain_deadline_ = std::chrono::steady_clock::now() + kRelayDrainTimeout;
    relay_cv_.notify_all();
    completed =
        relay_cv_.wait_until(lock, relay_drain_deadline_, [this] { return relay_worker_done_; });
  }
  if (!completed && relay_worker_.joinable()) {
    relay_worker_.request_stop();
    relay_cv_.notify_all();
  }
  if (relay_worker_.joinable()) {
    relay_worker_.join();
  }
  relay_pending_.store(
      (relay_ != nullptr && relay_->has_pending()) || relay_unresolved_input_.has_value(),
      std::memory_order_release);
  return completed && !relay_has_pending() && queue_ != nullptr && queue_->item_count() == 0 &&
         relay_ != nullptr && !relay_->fatal();
}

void EngramRosLifecycleNode::stop_relay_worker() noexcept {
  if (relay_worker_.joinable()) {
    relay_worker_.request_stop();
    relay_cv_.notify_all();
    relay_worker_.join();
  }
  std::lock_guard lock(relay_mutex_);
  relay_worker_done_ = true;
}

void EngramRosLifecycleNode::stop_subscription() noexcept {
  std::shared_ptr<BoundedIntakeQueue> queue;
  std::shared_ptr<rclcpp::GenericSubscription> subscription;
  {
    std::lock_guard lock(state_mutex_);
    queue = queue_;
    subscription = std::move(subscription_);
  }
  if (subscription != nullptr) {
    subscription->disable_callbacks();
    subscription.reset();
  }
  if (queue != nullptr) {
    queue->deactivate();
  }
}

void EngramRosLifecycleNode::clear_configuration() noexcept {
  stop_subscription();
  stop_relay_worker();

  std::shared_ptr<BoundedIntakeQueue> queue;
  {
    std::lock_guard lock(state_mutex_);
    queue = std::move(queue_);
    configuration_.reset();
    type_support_library_.reset();
    relay_.reset();
    relay_appender_.reset();
    relay_unresolved_input_.reset();
  }
  if (queue != nullptr) {
    queue->clear();
  }
  relay_enabled_.store(false, std::memory_order_release);
  relay_pending_.store(false, std::memory_order_release);
}

}  // namespace engram_ros
