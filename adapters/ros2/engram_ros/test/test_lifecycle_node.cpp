#include <grpcpp/grpcpp.h>
#include <gtest/gtest.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <fstream>
#include <functional>
#include <iterator>
#include <lifecycle_msgs/msg/state.hpp>
#include <memory>
#include <rclcpp/rclcpp.hpp>
#include <rclcpp/serialization.hpp>
#include <rclcpp/serialized_message.hpp>
#include <rclcpp_lifecycle/node_interfaces/lifecycle_node_interface.hpp>
#include <std_msgs/msg/string.hpp>
#include <string>
#include <thread>
#include <utility>
#include <variant>
#include <vector>

#include "engram/v1/services.grpc.pb.h"
#include "engram_ros/exact_event_relay.hpp"
#include "engram_ros/lifecycle_node.hpp"
#include "engram_ros/msg/exact_event_wire.hpp"

#ifndef ENGRAM_GOLDEN_EVENT_PATH
#error "ENGRAM_GOLDEN_EVENT_PATH must be provided by CMake"
#endif

namespace engram_ros {
namespace {

using namespace std::chrono_literals;
using CallbackReturn = rclcpp_lifecycle::node_interfaces::LifecycleNodeInterface::CallbackReturn;

rclcpp::NodeOptions options_for(const std::string& topic,
                                const std::int64_t clock_uncertainty_ms = 7,
                                const std::int64_t max_items = 2,
                                const std::int64_t max_bytes = 4096,
                                const std::int64_t max_message_bytes = 2048,
                                const std::string& topic_type = "std_msgs/msg/String") {
  return rclcpp::NodeOptions().parameter_overrides(
      {rclcpp::Parameter("input.topic", topic), rclcpp::Parameter("input.type", topic_type),
       rclcpp::Parameter("input.source_binding_id", "front-camera-binding"),
       rclcpp::Parameter("clock.uncertainty_ms", clock_uncertainty_ms),
       rclcpp::Parameter("queue.max_items", max_items),
       rclcpp::Parameter("queue.max_bytes", max_bytes),
       rclcpp::Parameter("queue.max_message_bytes", max_message_bytes)});
}

bool spin_until(rclcpp::executors::SingleThreadedExecutor& executor,
                const std::function<bool()>& predicate,
                const std::chrono::milliseconds timeout = 2s) {
  const auto deadline = std::chrono::steady_clock::now() + timeout;
  while (std::chrono::steady_clock::now() < deadline) {
    executor.spin_some(10ms);
    if (predicate()) {
      return true;
    }
    std::this_thread::sleep_for(10ms);
  }
  return predicate();
}

std::vector<std::uint8_t> serialize(const std_msgs::msg::String& message) {
  rclcpp::Serialization<std_msgs::msg::String> serializer;
  rclcpp::SerializedMessage serialized;
  serializer.serialize_message(&message, &serialized);
  const auto& raw = serialized.get_rcl_serialized_message();
  return {raw.buffer, raw.buffer + raw.buffer_length};
}

std::vector<std::uint8_t> golden_event() {
  std::ifstream input(ENGRAM_GOLDEN_EVENT_PATH, std::ios::binary);
  EXPECT_TRUE(input.is_open());
  return {std::istreambuf_iterator<char>(input), std::istreambuf_iterator<char>()};
}

std::string fixture_uuid_bytes(const std::uint8_t suffix) {
  const std::array<std::uint8_t, 16> value{0x01, 0x98, 0x9a, 0xbc, 0x00, 0x00, 0x70, 0x00,
                                           0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, suffix};
  return {reinterpret_cast<const char*>(value.data()), value.size()};
}

rclcpp::NodeOptions relay_options(const std::string& topic, const std::string& endpoint) {
  return rclcpp::NodeOptions().parameter_overrides(
      {rclcpp::Parameter("input.topic", topic),
       rclcpp::Parameter("input.type", "engram_ros/msg/ExactEventWire"),
       rclcpp::Parameter("input.source_binding_id", "exact-event-wire"),
       rclcpp::Parameter("clock.uncertainty_ms", 7), rclcpp::Parameter("queue.max_items", 2),
       rclcpp::Parameter("queue.max_bytes", 2 * 1024 * 1024),
       rclcpp::Parameter("queue.max_message_bytes",
                         static_cast<std::int64_t>(kMaximumExactEventCarrierBytes)),
       rclcpp::Parameter("relay.endpoint", endpoint),
       rclcpp::Parameter("relay.tenant_id", "01989abc-0000-7000-8000-000000000002"),
       rclcpp::Parameter("relay.site_id", "01989abc-0000-7000-8000-000000000003"),
       rclcpp::Parameter("relay.principal_id", "01989abc-0000-7000-8000-000000000004"),
       rclcpp::Parameter("relay.robot_id", "01989abc-0000-7000-8000-000000000005"),
       rclcpp::Parameter("relay.purpose", "ros-exact-event-relay"),
       rclcpp::Parameter("relay.deadline_ms", 200),
       rclcpp::Parameter("relay.span_id", "0123456789abcdef")});
}

class LifecycleAppendService final : public engram::v1::EngramMemoryService::Service {
 public:
  enum class Mode : std::uint8_t { kAccept, kRetryThenAccept, kWrongScope };

  explicit LifecycleAppendService(const Mode mode) : mode_(mode) {}

  grpc::Status AppendEvents(grpc::ServerContext*, const engram::v1::AppendEventsRequest*,
                            engram::v1::AppendEventsResponse* response) override {
    const auto call = calls_.fetch_add(1, std::memory_order_relaxed) + 1;
    if (mode_ == Mode::kRetryThenAccept && call == 1) {
      return grpc::Status(grpc::StatusCode::UNAVAILABLE, "restart window");
    }
    auto* result = response->add_results();
    result->set_event_id(fixture_uuid_bytes(1));
    result->set_status(engram::v1::EVENT_APPEND_STATUS_ACCEPTED);
    result->set_reason_code(engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED);
    result->set_admission_scope(mode_ == Mode::kWrongScope
                                    ? engram::v1::EVENT_ADMISSION_SCOPE_UNSPECIFIED
                                    : engram::v1::EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY);
    response->set_highest_durable_source_sequence(9'007'199'254'740'993ULL);
    return grpc::Status::OK;
  }

  [[nodiscard]] std::uint64_t calls() const noexcept {
    return calls_.load(std::memory_order_relaxed);
  }

 private:
  Mode mode_;
  std::atomic<std::uint64_t> calls_{0};
};

class RunningLifecycleAppendServer final {
 public:
  explicit RunningLifecycleAppendServer(LifecycleAppendService::Mode mode) : service_(mode) {
    grpc::ServerBuilder builder;
    int port = 0;
    builder.AddListeningPort("127.0.0.1:0", grpc::InsecureServerCredentials(), &port);
    builder.RegisterService(&service_);
    server_ = builder.BuildAndStart();
    EXPECT_NE(server_, nullptr);
    EXPECT_GT(port, 0);
    endpoint_ = "127.0.0.1:" + std::to_string(port);
  }

  ~RunningLifecycleAppendServer() {
    if (server_ != nullptr) {
      server_->Shutdown(std::chrono::system_clock::now() + 1s);
      server_->Wait();
    }
  }

  [[nodiscard]] const std::string& endpoint() const noexcept { return endpoint_; }
  [[nodiscard]] std::uint64_t calls() const noexcept { return service_.calls(); }

 private:
  LifecycleAppendService service_;
  std::unique_ptr<grpc::Server> server_;
  std::string endpoint_;
};

class LifecycleNodeTest : public ::testing::Test {
 protected:
  static void SetUpTestSuite() { rclcpp::init(0, nullptr); }

  static void TearDownTestSuite() { rclcpp::shutdown(); }
};

TEST_F(LifecycleNodeTest, ConfigureRequiresClockAssertionAndRetainsExplicitZero) {
  auto adapter = std::make_shared<EngramRosLifecycleNode>(options_for("/engram/missing_clock", -1));
  CallbackReturn result = CallbackReturn::SUCCESS;

  const auto& state = adapter->configure(result);

  EXPECT_EQ(result, CallbackReturn::FAILURE);
  EXPECT_EQ(state.id(), lifecycle_msgs::msg::State::PRIMARY_STATE_UNCONFIGURED);
  EXPECT_EQ(adapter->configuration_result(), IntakeResult::kInvalidClockUncertainty);
  EXPECT_EQ(adapter->queued_item_count(), 0U);
  EXPECT_EQ(adapter->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);

  auto explicit_zero =
      std::make_shared<EngramRosLifecycleNode>(options_for("/engram/explicit_zero", 0));
  EXPECT_EQ(explicit_zero->configure(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  EXPECT_EQ(result, CallbackReturn::SUCCESS);
  EXPECT_EQ(explicit_zero->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);
}

TEST_F(LifecycleNodeTest, ConfigurePreloadsTheExactGenericType) {
  auto adapter = std::make_shared<EngramRosLifecycleNode>(
      options_for("/engram/missing_type", 7, 2, 4096, 2048, "engram_missing/msg/Nope"));
  CallbackReturn result = CallbackReturn::SUCCESS;

  const auto& state = adapter->configure(result);

  EXPECT_EQ(result, CallbackReturn::FAILURE);
  EXPECT_EQ(state.id(), lifecycle_msgs::msg::State::PRIMARY_STATE_UNCONFIGURED);
  EXPECT_EQ(adapter->configuration_result(), IntakeResult::kInvalidSourceConfiguration);
  EXPECT_EQ(adapter->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);
}

TEST_F(LifecycleNodeTest, LifecycleAdmitsOnlyActiveExactTopicBytesAndBindingMetadata) {
  const std::string topic = "/engram/lifecycle_exact";
  auto adapter = std::make_shared<EngramRosLifecycleNode>(options_for(topic));
  auto publisher_node = std::make_shared<rclcpp::Node>("engram_ros_test_publisher");
  auto publisher =
      publisher_node->create_publisher<std_msgs::msg::String>(topic, rclcpp::SystemDefaultsQoS());
  rclcpp::executors::SingleThreadedExecutor executor;
  executor.add_node(adapter->get_node_base_interface());
  executor.add_node(publisher_node);

  CallbackReturn result = CallbackReturn::FAILURE;
  ASSERT_EQ(adapter->configure(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(result, CallbackReturn::SUCCESS);
  EXPECT_EQ(publisher->get_subscription_count(), 0U);

  std_msgs::msg::String inactive_message;
  inactive_message.data = "inactive";
  publisher->publish(inactive_message);
  executor.spin_some(50ms);
  EXPECT_EQ(adapter->queued_item_count(), 0U);

  ASSERT_EQ(adapter->activate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_ACTIVE);
  ASSERT_EQ(result, CallbackReturn::SUCCESS);
  ASSERT_TRUE(
      spin_until(executor, [&publisher]() { return publisher->get_subscription_count() == 1U; }));
  executor.spin_some(100ms);
  EXPECT_EQ(adapter->queued_item_count(), 0U);

  std_msgs::msg::String active_message;
  active_message.data = "owned payload";
  publisher->publish(active_message);
  ASSERT_TRUE(spin_until(executor, [&adapter]() { return adapter->queued_item_count() == 1U; }));

  auto item = adapter->try_take();
  ASSERT_TRUE(item.has_value());
  EXPECT_TRUE(std::ranges::equal(item->exact_bytes(), serialize(active_message)));
  EXPECT_EQ(item->binding().resolved_topic(), topic);
  EXPECT_EQ(item->binding().interface_type(), "std_msgs/msg/String");
  EXPECT_EQ(item->binding().serialization_format(), "cdr");
  EXPECT_EQ(item->binding().source_binding_id(), "front-camera-binding");
  const auto* live = std::get_if<LiveDdsProvenance>(&item->provenance());
  ASSERT_NE(live, nullptr);
  EXPECT_EQ(live->configured_clock_uncertainty_ms, 7U);
  EXPECT_EQ(adapter->result_count(IntakeResult::kAccepted), 1U);

  ASSERT_EQ(adapter->deactivate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(result, CallbackReturn::SUCCESS);
  std_msgs::msg::String deactivated_message;
  deactivated_message.data = "deactivated";
  publisher->publish(deactivated_message);
  executor.spin_some(100ms);

  ASSERT_EQ(adapter->activate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_ACTIVE);
  ASSERT_EQ(result, CallbackReturn::SUCCESS);
  ASSERT_TRUE(
      spin_until(executor, [&publisher]() { return publisher->get_subscription_count() == 1U; }));
  executor.spin_some(100ms);
  EXPECT_EQ(adapter->queued_item_count(), 0U);

  ASSERT_EQ(adapter->deactivate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(result, CallbackReturn::SUCCESS);
  ASSERT_EQ(adapter->cleanup(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_UNCONFIGURED);
  ASSERT_EQ(result, CallbackReturn::SUCCESS);
  EXPECT_EQ(adapter->queued_item_count(), 0U);
  EXPECT_EQ(adapter->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);
}

TEST_F(LifecycleNodeTest, CapturedBindingUsesTheResolvedNamespacedTopic) {
  auto options = options_for("camera/frames");
  options.arguments({"--ros-args", "-r", "__ns:=/robot_a"});
  auto adapter = std::make_shared<EngramRosLifecycleNode>(options);
  auto publisher_node = std::make_shared<rclcpp::Node>("engram_ros_namespaced_publisher");
  auto publisher = publisher_node->create_publisher<std_msgs::msg::String>(
      "/robot_a/camera/frames", rclcpp::SystemDefaultsQoS());
  rclcpp::executors::SingleThreadedExecutor executor;
  executor.add_node(adapter->get_node_base_interface());
  executor.add_node(publisher_node);

  CallbackReturn result = CallbackReturn::FAILURE;
  ASSERT_EQ(adapter->configure(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(adapter->activate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_ACTIVE);
  ASSERT_TRUE(
      spin_until(executor, [&publisher]() { return publisher->get_subscription_count() == 1U; }));

  std_msgs::msg::String message;
  message.data = "resolved";
  publisher->publish(message);
  ASSERT_TRUE(spin_until(executor, [&adapter]() { return adapter->queued_item_count() == 1U; }));
  auto item = adapter->try_take();
  ASSERT_TRUE(item.has_value());
  EXPECT_EQ(item->binding().resolved_topic(), "/robot_a/camera/frames");

  ASSERT_EQ(adapter->deactivate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  EXPECT_EQ(adapter->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);
}

TEST_F(LifecycleNodeTest, ActiveNodeReportsOversizeAndQueueFullWithoutBlocking) {
  const std::string topic = "/engram/bounds";
  auto oversize_adapter = std::make_shared<EngramRosLifecycleNode>(options_for(topic, 7, 1, 64, 4));
  auto publisher_node = std::make_shared<rclcpp::Node>("engram_ros_bounds_publisher");
  auto publisher =
      publisher_node->create_publisher<std_msgs::msg::String>(topic, rclcpp::SystemDefaultsQoS());
  rclcpp::executors::SingleThreadedExecutor executor;
  executor.add_node(oversize_adapter->get_node_base_interface());
  executor.add_node(publisher_node);

  CallbackReturn result = CallbackReturn::FAILURE;
  ASSERT_EQ(oversize_adapter->configure(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(oversize_adapter->activate(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_ACTIVE);
  ASSERT_TRUE(
      spin_until(executor, [&publisher]() { return publisher->get_subscription_count() == 1U; }));

  std_msgs::msg::String message;
  message.data = "larger than four serialized bytes";
  publisher->publish(message);
  ASSERT_TRUE(spin_until(executor, [&oversize_adapter]() {
    return oversize_adapter->result_count(IntakeResult::kOversize) == 1U;
  }));
  EXPECT_EQ(oversize_adapter->queued_item_count(), 0U);

  ASSERT_EQ(oversize_adapter->deactivate(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(oversize_adapter->cleanup(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_UNCONFIGURED);
  ASSERT_EQ(oversize_adapter->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);

  executor.remove_node(oversize_adapter->get_node_base_interface());
  oversize_adapter.reset();
  auto full_adapter =
      std::make_shared<EngramRosLifecycleNode>(options_for(topic, 7, 1, 4096, 2048));
  executor.add_node(full_adapter->get_node_base_interface());
  ASSERT_EQ(full_adapter->configure(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(full_adapter->activate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_ACTIVE);
  ASSERT_TRUE(
      spin_until(executor, [&publisher]() { return publisher->get_subscription_count() == 1U; }));

  publisher->publish(message);
  ASSERT_TRUE(spin_until(executor, [&full_adapter]() {
    return full_adapter->result_count(IntakeResult::kAccepted) == 1U;
  }));
  publisher->publish(message);
  ASSERT_TRUE(spin_until(executor, [&full_adapter]() {
    return full_adapter->result_count(IntakeResult::kQueueFull) == 1U;
  }));
  EXPECT_EQ(full_adapter->queued_item_count(), 1U);

  ASSERT_EQ(full_adapter->deactivate(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(full_adapter->cleanup(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_UNCONFIGURED);
  EXPECT_EQ(full_adapter->queued_item_count(), 0U);
  EXPECT_EQ(full_adapter->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);
}

TEST_F(LifecycleNodeTest, RelayConfigurationIsAllOrNoneAndCaptureOnlyRemainsTheDefault) {
  CallbackReturn result = CallbackReturn::FAILURE;
  auto capture_only = std::make_shared<EngramRosLifecycleNode>(options_for("/engram/capture_only"));
  ASSERT_EQ(capture_only->configure(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  EXPECT_EQ(result, CallbackReturn::SUCCESS);
  EXPECT_FALSE(capture_only->relay_enabled());
  EXPECT_EQ(capture_only->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);

  auto partial_options = options_for("/engram/partial_relay");
  partial_options.append_parameter_override("relay.endpoint", "127.0.0.1:50051");
  auto partial = std::make_shared<EngramRosLifecycleNode>(partial_options);
  EXPECT_EQ(partial->configure(result).id(),
            lifecycle_msgs::msg::State::PRIMARY_STATE_UNCONFIGURED);
  EXPECT_EQ(result, CallbackReturn::FAILURE);
  EXPECT_FALSE(partial->relay_enabled());
  EXPECT_EQ(partial->configuration_result(), IntakeResult::kInvalidSourceConfiguration);
  EXPECT_EQ(partial->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);
}

TEST_F(LifecycleNodeTest, WorkerRetriesTheSameQueuedEventThenRecordsDurableAcceptance) {
  RunningLifecycleAppendServer server(LifecycleAppendService::Mode::kRetryThenAccept);
  const std::string topic = "/engram/exact_relay_retry";
  auto adapter = std::make_shared<EngramRosLifecycleNode>(relay_options(topic, server.endpoint()));
  auto publisher_node = std::make_shared<rclcpp::Node>("engram_exact_relay_publisher");
  auto publisher =
      publisher_node->create_publisher<msg::ExactEventWire>(topic, rclcpp::SystemDefaultsQoS());
  rclcpp::executors::SingleThreadedExecutor executor;
  executor.add_node(adapter->get_node_base_interface());
  executor.add_node(publisher_node);

  CallbackReturn result = CallbackReturn::FAILURE;
  ASSERT_EQ(adapter->configure(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(result, CallbackReturn::SUCCESS);
  ASSERT_TRUE(adapter->relay_enabled());
  ASSERT_EQ(adapter->activate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_ACTIVE);
  ASSERT_TRUE(
      spin_until(executor, [&publisher]() { return publisher->get_subscription_count() == 1U; }));

  msg::ExactEventWire message;
  const auto wire = golden_event();
  message.event_wire.assign(wire.begin(), wire.end());
  publisher->publish(message);

  ASSERT_TRUE(spin_until(executor, [&adapter]() {
    return adapter->relay_result_count(RelayStepCode::kDurableAccepted) == 1U;
  }));
  EXPECT_GE(adapter->relay_result_count(RelayStepCode::kRetryPending), 1U);
  EXPECT_GE(server.calls(), 2U);
  EXPECT_FALSE(adapter->relay_has_pending());
  EXPECT_EQ(adapter->queued_item_count(), 0U);

  ASSERT_EQ(adapter->deactivate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  EXPECT_EQ(result, CallbackReturn::SUCCESS);
  ASSERT_EQ(adapter->cleanup(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_UNCONFIGURED);
  EXPECT_EQ(adapter->shutdown().id(), lifecycle_msgs::msg::State::PRIMARY_STATE_FINALIZED);
}

TEST_F(LifecycleNodeTest, DestructorDrainsARetryingEventBeforeReleasingState) {
  RunningLifecycleAppendServer server(LifecycleAppendService::Mode::kRetryThenAccept);
  const std::string topic = "/engram/exact_relay_destructor_drain";
  auto adapter = std::make_shared<EngramRosLifecycleNode>(relay_options(topic, server.endpoint()));
  auto publisher_node = std::make_shared<rclcpp::Node>("engram_destructor_drain_publisher");
  auto publisher =
      publisher_node->create_publisher<msg::ExactEventWire>(topic, rclcpp::SystemDefaultsQoS());
  rclcpp::executors::SingleThreadedExecutor executor;
  executor.add_node(adapter->get_node_base_interface());
  executor.add_node(publisher_node);

  CallbackReturn result = CallbackReturn::FAILURE;
  ASSERT_EQ(adapter->configure(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(adapter->activate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_ACTIVE);
  ASSERT_TRUE(
      spin_until(executor, [&publisher]() { return publisher->get_subscription_count() == 1U; }));

  msg::ExactEventWire message;
  const auto wire = golden_event();
  message.event_wire.assign(wire.begin(), wire.end());
  publisher->publish(message);
  ASSERT_TRUE(spin_until(executor, [&adapter]() {
    return adapter->relay_result_count(RelayStepCode::kRetryPending) == 1U;
  }));
  ASSERT_TRUE(adapter->relay_has_pending());

  executor.remove_node(adapter->get_node_base_interface());
  adapter.reset();

  EXPECT_GE(server.calls(), 2U);
}

TEST_F(LifecycleNodeTest, MalformedDurabilityReceiptLeavesPendingEventAndFailsDeactivate) {
  RunningLifecycleAppendServer server(LifecycleAppendService::Mode::kWrongScope);
  const std::string topic = "/engram/exact_relay_bad_receipt";
  auto adapter = std::make_shared<EngramRosLifecycleNode>(relay_options(topic, server.endpoint()));
  auto publisher_node = std::make_shared<rclcpp::Node>("engram_bad_receipt_publisher");
  auto publisher =
      publisher_node->create_publisher<msg::ExactEventWire>(topic, rclcpp::SystemDefaultsQoS());
  rclcpp::executors::SingleThreadedExecutor executor;
  executor.add_node(adapter->get_node_base_interface());
  executor.add_node(publisher_node);

  CallbackReturn result = CallbackReturn::FAILURE;
  ASSERT_EQ(adapter->configure(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_INACTIVE);
  ASSERT_EQ(adapter->activate(result).id(), lifecycle_msgs::msg::State::PRIMARY_STATE_ACTIVE);
  ASSERT_TRUE(
      spin_until(executor, [&publisher]() { return publisher->get_subscription_count() == 1U; }));

  msg::ExactEventWire message;
  const auto wire = golden_event();
  message.event_wire.assign(wire.begin(), wire.end());
  publisher->publish(message);
  ASSERT_TRUE(spin_until(
      executor, [&adapter]() { return adapter->relay_result_count(RelayStepCode::kFatal) == 1U; }));
  EXPECT_TRUE(adapter->relay_has_pending());
  EXPECT_EQ(adapter->relay_result_count(RelayStepCode::kDurableAccepted), 0U);

  adapter->deactivate(result);
  EXPECT_EQ(result, CallbackReturn::FAILURE);
  EXPECT_TRUE(adapter->relay_has_pending());
  EXPECT_EQ(server.calls(), 1U);
  executor.remove_node(adapter->get_node_base_interface());
  adapter.reset();
}

}  // namespace
}  // namespace engram_ros
