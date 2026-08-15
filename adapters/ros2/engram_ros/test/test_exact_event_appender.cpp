#include <grpcpp/grpcpp.h>
#include <gtest/gtest.h>

#include <array>
#include <chrono>
#include <cstdint>
#include <fstream>
#include <iterator>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <ranges>
#include <rclcpp/serialization.hpp>
#include <rclcpp/serialized_message.hpp>
#include <span>
#include <string>
#include <thread>
#include <utility>
#include <variant>
#include <vector>

#include "engram/v1/event.pb.h"
#include "engram/v1/services.grpc.pb.h"
#include "engram_ros/captured_input.hpp"
#include "engram_ros/exact_event_appender.hpp"
#include "engram_ros/exact_event_relay.hpp"
#include "engram_ros/msg/exact_event_wire.hpp"

#ifndef ENGRAM_GOLDEN_EVENT_PATH
#error "ENGRAM_GOLDEN_EVENT_PATH must be provided by CMake"
#endif

namespace engram_ros {
namespace {

using namespace std::chrono_literals;

constexpr char kAppendReasonMetadataKey[] = "engram-append-reason-code";

template <std::size_t Size>
std::string bytes(const std::array<std::uint8_t, Size>& value) {
  return {reinterpret_cast<const char*>(value.data()), value.size()};
}

std::string bytes(const std::span<const std::uint8_t> value) {
  return {reinterpret_cast<const char*>(value.data()), value.size()};
}

template <std::size_t Size>
std::string lowercase_hex(const std::array<std::uint8_t, Size>& value) {
  constexpr char digits[] = "0123456789abcdef";
  std::string result;
  result.reserve(value.size() * 2);
  for (const auto byte : value) {
    result.push_back(digits[byte >> 4]);
    result.push_back(digits[byte & 0x0f]);
  }
  return result;
}

std::vector<std::uint8_t> golden_event() {
  std::ifstream input(ENGRAM_GOLDEN_EVENT_PATH, std::ios::binary);
  EXPECT_TRUE(input.is_open());
  return {std::istreambuf_iterator<char>(input), std::istreambuf_iterator<char>()};
}

std::vector<std::uint8_t> serialize_carrier(const std::vector<std::uint8_t>& wire) {
  msg::ExactEventWire message;
  message.event_wire.assign(wire.begin(), wire.end());
  rclcpp::Serialization<msg::ExactEventWire> serializer;
  rclcpp::SerializedMessage serialized;
  serializer.serialize_message(&message, &serialized);
  const auto& raw = serialized.get_rcl_serialized_message();
  return {raw.buffer, raw.buffer + raw.buffer_length};
}

PendingEventWire pending_event(std::vector<std::uint8_t> event_wire) {
  auto binding = freeze_ros_binding({
      .resolved_topic = "/engram/events",
      .interface_type = "engram_ros/msg/ExactEventWire",
      .serialization_format = "cdr",
      .type_description_hash = "",
      .source_binding_id = "canonical-events",
  });
  EXPECT_TRUE(std::holds_alternative<RosBindingHandle>(binding));
  auto captured = capture_ros_input(std::get<RosBindingHandle>(std::move(binding)),
                                    LiveDdsProvenance{.source_timestamp_ns = 0,
                                                      .received_timestamp_ns = 99,
                                                      .configured_clock_uncertainty_ms = 7,
                                                      .publication_sequence = std::nullopt,
                                                      .reception_sequence = std::nullopt,
                                                      .publisher_gid = {}},
                                    serialize_carrier(event_wire), kMaximumExactEventCarrierBytes);
  EXPECT_TRUE(std::holds_alternative<CapturedRosInput>(captured));
  auto prepared = prepare_exact_event(std::get<CapturedRosInput>(std::move(captured)));
  EXPECT_TRUE(std::holds_alternative<PendingEventWire>(prepared));
  return std::get<PendingEventWire>(std::move(prepared));
}

PendingEventWire pending_golden_event() { return pending_event(golden_event()); }

class FakeAppendService final : public engram::v1::EngramMemoryService::Service {
 public:
  grpc::Status AppendEvents(grpc::ServerContext* context,
                            const engram::v1::AppendEventsRequest* request,
                            engram::v1::AppendEventsResponse* response) override {
    grpc::Status status;
    engram::v1::AppendEventsResponse scripted_response;
    std::optional<std::pair<std::string, std::string>> trailing_metadata;
    std::optional<std::pair<std::string, std::string>> second_trailing_metadata;
    std::optional<std::pair<std::string, std::string>> initial_metadata;
    std::chrono::milliseconds delay;
    {
      std::lock_guard lock(mutex_);
      ++call_count_;
      request_ = *request;
      client_metadata_.clear();
      for (const auto& entry : context->client_metadata()) {
        client_metadata_.emplace(std::string(entry.first.data(), entry.first.size()),
                                 std::string(entry.second.data(), entry.second.size()));
      }
      deadline_ = context->deadline();
      status = status_;
      scripted_response = response_;
      trailing_metadata = trailing_metadata_;
      second_trailing_metadata = second_trailing_metadata_;
      initial_metadata = initial_metadata_;
      delay = delay_;
    }
    if (initial_metadata.has_value()) {
      context->AddInitialMetadata(initial_metadata->first, initial_metadata->second);
    }
    if (delay.count() > 0) {
      std::this_thread::sleep_for(delay);
    }
    if (trailing_metadata.has_value()) {
      context->AddTrailingMetadata(trailing_metadata->first, trailing_metadata->second);
    }
    if (second_trailing_metadata.has_value()) {
      context->AddTrailingMetadata(second_trailing_metadata->first,
                                   second_trailing_metadata->second);
    }
    *response = std::move(scripted_response);
    return status;
  }

  void script_response(engram::v1::AppendEventsResponse response) {
    std::lock_guard lock(mutex_);
    response_ = std::move(response);
    status_ = grpc::Status::OK;
    trailing_metadata_.reset();
    second_trailing_metadata_.reset();
    initial_metadata_.reset();
    delay_ = 0ms;
  }

  void script_status(
      grpc::Status status,
      std::optional<std::pair<std::string, std::string>> trailing_metadata = std::nullopt) {
    std::lock_guard lock(mutex_);
    response_.Clear();
    status_ = std::move(status);
    trailing_metadata_ = std::move(trailing_metadata);
    second_trailing_metadata_.reset();
    initial_metadata_.reset();
    delay_ = 0ms;
  }

  void script_status_with_initial_metadata(grpc::Status status,
                                           std::pair<std::string, std::string> initial_metadata) {
    std::lock_guard lock(mutex_);
    response_.Clear();
    status_ = std::move(status);
    trailing_metadata_.reset();
    second_trailing_metadata_.reset();
    initial_metadata_ = std::move(initial_metadata);
    delay_ = 0ms;
  }

  void script_status_with_duplicate_trailing_metadata(grpc::Status status,
                                                      std::pair<std::string, std::string> first,
                                                      std::pair<std::string, std::string> second) {
    std::lock_guard lock(mutex_);
    response_.Clear();
    status_ = std::move(status);
    trailing_metadata_ = std::move(first);
    second_trailing_metadata_ = std::move(second);
    initial_metadata_.reset();
    delay_ = 0ms;
  }

  void set_delay(const std::chrono::milliseconds delay) {
    std::lock_guard lock(mutex_);
    delay_ = delay;
  }

  [[nodiscard]] std::size_t call_count() const {
    std::lock_guard lock(mutex_);
    return call_count_;
  }

  [[nodiscard]] engram::v1::AppendEventsRequest request() const {
    std::lock_guard lock(mutex_);
    return request_;
  }

  [[nodiscard]] std::map<std::string, std::string> client_metadata() const {
    std::lock_guard lock(mutex_);
    return client_metadata_;
  }

  [[nodiscard]] std::chrono::system_clock::time_point deadline() const {
    std::lock_guard lock(mutex_);
    return deadline_;
  }

 private:
  mutable std::mutex mutex_;
  grpc::Status status_;
  engram::v1::AppendEventsResponse response_;
  std::optional<std::pair<std::string, std::string>> trailing_metadata_;
  std::optional<std::pair<std::string, std::string>> second_trailing_metadata_;
  std::optional<std::pair<std::string, std::string>> initial_metadata_;
  std::chrono::milliseconds delay_{0};
  std::size_t call_count_{0};
  engram::v1::AppendEventsRequest request_;
  std::map<std::string, std::string> client_metadata_;
  std::chrono::system_clock::time_point deadline_{};
};

engram::v1::AppendEventsResponse append_response(
    const PendingEventWire& event, const engram::v1::EventAppendStatus status,
    const engram::v1::EventAppendReasonCode reason =
        engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED,
    const engram::v1::EventAdmissionScope scope =
        engram::v1::EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY) {
  engram::v1::AppendEventsResponse response;
  auto* result = response.add_results();
  result->set_event_id(bytes(event.event_id()));
  result->set_status(status);
  result->set_reason_code(reason);
  result->set_admission_scope(scope);
  if (status == engram::v1::EVENT_APPEND_STATUS_ACCEPTED ||
      status == engram::v1::EVENT_APPEND_STATUS_DUPLICATE) {
    response.set_highest_durable_source_sequence(event.source_sequence());
  }
  return response;
}

class GrpcLocalEventAppenderTest : public ::testing::Test {
 protected:
  void SetUp() override {
    grpc::ServerBuilder builder;
    int port = 0;
    builder.AddListeningPort("127.0.0.1:0", grpc::InsecureServerCredentials(), &port);
    builder.RegisterService(&service_);
    server_ = builder.BuildAndStart();
    ASSERT_NE(server_, nullptr);
    ASSERT_GT(port, 0);
    endpoint_ = "127.0.0.1:" + std::to_string(port);
  }

  void TearDown() override {
    if (server_ != nullptr) {
      server_->Shutdown(std::chrono::system_clock::now() + 1s);
      server_->Wait();
    }
  }

  GrpcLocalEventAppenderConfig config_for(const PendingEventWire& event) const {
    auto principal = event.source_actor_id();
    principal.back() ^= 0x01;
    return {
        .endpoint = endpoint_,
        .tenant_id = event.tenant_id(),
        .site_id = event.site_id(),
        .principal_id = principal,
        .robot_id = event.robot_id(),
        .purpose = "ros-exact-event-relay",
        .deadline = 2s,
        .span_id = {0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef},
    };
  }

  std::unique_ptr<GrpcLocalEventAppender> make_appender(GrpcLocalEventAppenderConfig config) {
    auto created = make_grpc_local_event_appender(std::move(config));
    EXPECT_TRUE(std::holds_alternative<std::unique_ptr<GrpcLocalEventAppender>>(created));
    if (!std::holds_alternative<std::unique_ptr<GrpcLocalEventAppender>>(created)) {
      return nullptr;
    }
    return std::get<std::unique_ptr<GrpcLocalEventAppender>>(std::move(created));
  }

  FakeAppendService service_;
  std::unique_ptr<grpc::Server> server_;
  std::string endpoint_;
};

TEST_F(GrpcLocalEventAppenderTest, SendsOneExactWireWithTrustedContextAndTrace) {
  const auto event = pending_golden_event();
  const auto config = config_for(event);
  service_.script_response(append_response(event, engram::v1::EVENT_APPEND_STATUS_ACCEPTED));
  auto appender = make_appender(config);
  ASSERT_NE(appender, nullptr);
  const auto before = std::chrono::system_clock::now();

  const auto attempt = appender->append(event);

  EXPECT_EQ(attempt.disposition, AppendDisposition::kDurableAccepted);
  EXPECT_EQ(attempt.reason, engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED);
  ASSERT_EQ(service_.call_count(), 1U);
  const auto request = service_.request();
  ASSERT_TRUE(request.has_context());
  EXPECT_EQ(request.context().request_id(), bytes(event.event_id()));
  EXPECT_EQ(request.context().trace_id(), bytes(event.trace_id()));
  EXPECT_EQ(request.context().span_id(), bytes(config.span_id));
  EXPECT_EQ(request.context().principal_id(), bytes(config.principal_id));
  EXPECT_EQ(request.context().tenant_id(), bytes(config.tenant_id));
  EXPECT_EQ(request.context().site_id(), bytes(config.site_id));
  EXPECT_EQ(request.context().robot_id(), bytes(config.robot_id));
  EXPECT_EQ(request.context().purpose(), config.purpose);
  EXPECT_TRUE(request.context().on_behalf_of_id().empty());
  EXPECT_EQ(request.robot_boot_id(), bytes(event.robot_boot_id()));
  const auto* typed_events = request.GetDescriptor()->FindFieldByNumber(3);
  ASSERT_NE(typed_events, nullptr);
  EXPECT_EQ(request.GetReflection()->FieldSize(request, typed_events), 0);
  EXPECT_EQ(request.compression(), engram::v1::COMPRESSION_NONE);
  EXPECT_EQ(request.batch_hash(), bytes(event.batch_hash()));
  ASSERT_EQ(request.event_wires_size(), 1);
  EXPECT_EQ(request.event_wires(0), bytes(event.exact_wire()));
  const auto metadata = service_.client_metadata();
  const auto traceparent = metadata.find("traceparent");
  ASSERT_NE(traceparent, metadata.end());
  EXPECT_EQ(traceparent->second,
            "00-" + lowercase_hex(event.trace_id()) + "-" + lowercase_hex(config.span_id) + "-01");
  EXPECT_GT(service_.deadline(), before);
  EXPECT_LE(service_.deadline(), before + config.deadline + 250ms);
}

TEST_F(GrpcLocalEventAppenderTest, MapsTypedTerminalAndRetryableResults) {
  const auto event = pending_golden_event();
  auto appender = make_appender(config_for(event));
  ASSERT_NE(appender, nullptr);
  struct Case {
    engram::v1::EventAppendStatus status;
    engram::v1::EventAppendReasonCode reason;
    AppendDisposition disposition;
  };
  constexpr std::array cases{
      Case{engram::v1::EVENT_APPEND_STATUS_DUPLICATE,
           engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED, AppendDisposition::kDurableDuplicate},
      Case{engram::v1::EVENT_APPEND_STATUS_REJECTED,
           engram::v1::EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE, AppendDisposition::kRejected},
      Case{engram::v1::EVENT_APPEND_STATUS_QUARANTINED,
           engram::v1::EVENT_APPEND_REASON_CODE_INTEGRITY_OR_SOURCE_REJECTED,
           AppendDisposition::kQuarantined},
      Case{engram::v1::EVENT_APPEND_STATUS_RETRYABLE_ERROR,
           engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE,
           AppendDisposition::kRetryIdentical},
  };
  for (const auto& test_case : cases) {
    service_.script_response(append_response(event, test_case.status, test_case.reason));
    const auto attempt = appender->append(event);
    EXPECT_EQ(attempt.disposition, test_case.disposition);
    EXPECT_EQ(attempt.reason, test_case.reason);
  }
}

TEST_F(GrpcLocalEventAppenderTest, RetriesOnlyExplicitRetryableTransportFailures) {
  const auto event = pending_golden_event();
  auto appender = make_appender(config_for(event));
  ASSERT_NE(appender, nullptr);

  for (const auto code : {grpc::StatusCode::UNAVAILABLE, grpc::StatusCode::DEADLINE_EXCEEDED}) {
    service_.script_status(grpc::Status(code, "transient"));
    const auto attempt = appender->append(event);
    EXPECT_EQ(attempt.disposition, AppendDisposition::kRetryIdentical);
    EXPECT_EQ(attempt.reason, engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE);
  }

  service_.script_status(
      grpc::Status(grpc::StatusCode::RESOURCE_EXHAUSTED, "writer busy"),
      std::pair<std::string, std::string>{kAppendReasonMetadataKey,
                                          "EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE"});
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kRetryIdentical);

  service_.script_status(grpc::Status(grpc::StatusCode::RESOURCE_EXHAUSTED, "oversize"));
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  service_.script_status(
      grpc::Status(grpc::StatusCode::RESOURCE_EXHAUSTED, "oversize"),
      std::pair<std::string, std::string>{kAppendReasonMetadataKey,
                                          "EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE"});
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  service_.script_status_with_initial_metadata(
      grpc::Status(grpc::StatusCode::RESOURCE_EXHAUSTED, "wrong metadata location"),
      {kAppendReasonMetadataKey, "EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE"});
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  service_.script_status_with_duplicate_trailing_metadata(
      grpc::Status(grpc::StatusCode::RESOURCE_EXHAUSTED, "duplicate reason"),
      {kAppendReasonMetadataKey, "EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE"},
      {kAppendReasonMetadataKey, "EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE"});
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  service_.script_status(grpc::Status(grpc::StatusCode::INVALID_ARGUMENT, "malformed"));
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);
}

TEST_F(GrpcLocalEventAppenderTest, TreatsMalformedOrUnknownResponsesAsFatal) {
  const auto event = pending_golden_event();
  auto appender = make_appender(config_for(event));
  ASSERT_NE(appender, nullptr);

  service_.script_response({});
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  auto two_results = append_response(event, engram::v1::EVENT_APPEND_STATUS_ACCEPTED);
  *two_results.add_results() = two_results.results(0);
  service_.script_response(std::move(two_results));
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  auto mismatched_id = append_response(event, engram::v1::EVENT_APPEND_STATUS_ACCEPTED);
  mismatched_id.mutable_results(0)->mutable_event_id()->at(15) ^= 0x01;
  service_.script_response(std::move(mismatched_id));
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  auto mismatched_sequence = append_response(event, engram::v1::EVENT_APPEND_STATUS_ACCEPTED);
  mismatched_sequence.set_highest_durable_source_sequence(event.source_sequence() + 1);
  service_.script_response(std::move(mismatched_sequence));
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  service_.script_response(append_response(event, engram::v1::EVENT_APPEND_STATUS_ACCEPTED,
                                           engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED,
                                           engram::v1::EVENT_ADMISSION_SCOPE_UNSPECIFIED));
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  auto unknown_status = append_response(event, engram::v1::EVENT_APPEND_STATUS_ACCEPTED);
  unknown_status.mutable_results(0)->set_status(static_cast<engram::v1::EventAppendStatus>(99));
  service_.script_response(std::move(unknown_status));
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  auto unknown_reason = append_response(event, engram::v1::EVENT_APPEND_STATUS_REJECTED);
  unknown_reason.mutable_results(0)->set_reason_code(
      static_cast<engram::v1::EventAppendReasonCode>(99));
  service_.script_response(std::move(unknown_reason));
  EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);

  struct InconsistentCase {
    engram::v1::EventAppendStatus status;
    engram::v1::EventAppendReasonCode reason;
  };
  constexpr std::array inconsistent_cases{
      InconsistentCase{engram::v1::EVENT_APPEND_STATUS_ACCEPTED,
                       engram::v1::EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE},
      InconsistentCase{engram::v1::EVENT_APPEND_STATUS_DUPLICATE,
                       engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE},
      InconsistentCase{engram::v1::EVENT_APPEND_STATUS_RETRYABLE_ERROR,
                       engram::v1::EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE},
      InconsistentCase{engram::v1::EVENT_APPEND_STATUS_REJECTED,
                       engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED},
      InconsistentCase{engram::v1::EVENT_APPEND_STATUS_QUARANTINED,
                       engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE},
  };
  for (const auto& test_case : inconsistent_cases) {
    service_.script_response(append_response(event, test_case.status, test_case.reason));
    EXPECT_EQ(appender->append(event).disposition, AppendDisposition::kFatal);
  }
}

TEST_F(GrpcLocalEventAppenderTest, AcceptsZeroAsAnExactDurableSourceSequence) {
  engram::v1::EventEnvelope envelope;
  const auto golden = golden_event();
  ASSERT_TRUE(envelope.ParseFromArray(golden.data(), static_cast<int>(golden.size())));
  envelope.set_source_sequence(0);
  const auto serialized = envelope.SerializeAsString();
  const auto* first = reinterpret_cast<const std::uint8_t*>(serialized.data());
  const auto event = pending_event(std::vector<std::uint8_t>(first, first + serialized.size()));
  auto appender = make_appender(config_for(event));
  ASSERT_NE(appender, nullptr);
  service_.script_response(append_response(event, engram::v1::EVENT_APPEND_STATUS_ACCEPTED));

  const auto attempt = appender->append(event);

  EXPECT_EQ(event.source_sequence(), 0U);
  EXPECT_EQ(attempt.disposition, AppendDisposition::kDurableAccepted);
}

TEST_F(GrpcLocalEventAppenderTest, RejectsEventScopeMismatchWithoutCallingEngramd) {
  const auto event = pending_golden_event();
  auto config = config_for(event);
  config.tenant_id.back() ^= 0x01;
  auto appender = make_appender(std::move(config));
  ASSERT_NE(appender, nullptr);

  const auto attempt = appender->append(event);

  EXPECT_EQ(attempt.disposition, AppendDisposition::kFatal);
  EXPECT_EQ(attempt.reason, engram::v1::EVENT_APPEND_REASON_CODE_SCOPE_MISMATCH);
  EXPECT_EQ(service_.call_count(), 0U);
}

TEST_F(GrpcLocalEventAppenderTest, AppliesConfiguredDeadline) {
  const auto event = pending_golden_event();
  auto config = config_for(event);
  config.deadline = 20ms;
  service_.script_response(append_response(event, engram::v1::EVENT_APPEND_STATUS_ACCEPTED));
  service_.set_delay(200ms);
  auto appender = make_appender(std::move(config));
  ASSERT_NE(appender, nullptr);

  const auto attempt = appender->append(event);

  EXPECT_EQ(attempt.disposition, AppendDisposition::kRetryIdentical);
  EXPECT_EQ(attempt.reason, engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE);
}

TEST_F(GrpcLocalEventAppenderTest, FailsClosedForInvalidTrustedConfiguration) {
  const auto event = pending_golden_event();

  for (const std::string endpoint :
       {"localhost:50051", "0.0.0.0:50051", "127.0.0.1:0", "127.0.0.1:not-a-port"}) {
    auto config = config_for(event);
    config.endpoint = endpoint;
    const auto created = make_grpc_local_event_appender(std::move(config));
    ASSERT_TRUE(std::holds_alternative<GrpcLocalEventAppenderConfigError>(created));
    EXPECT_EQ(std::get<GrpcLocalEventAppenderConfigError>(created),
              GrpcLocalEventAppenderConfigError::kInvalidEndpoint);
  }

  auto invalid_identity = config_for(event);
  invalid_identity.principal_id = {};
  EXPECT_EQ(std::get<GrpcLocalEventAppenderConfigError>(
                make_grpc_local_event_appender(std::move(invalid_identity))),
            GrpcLocalEventAppenderConfigError::kInvalidIdentity);

  auto invalid_purpose = config_for(event);
  invalid_purpose.purpose = " trailing-space ";
  EXPECT_EQ(std::get<GrpcLocalEventAppenderConfigError>(
                make_grpc_local_event_appender(std::move(invalid_purpose))),
            GrpcLocalEventAppenderConfigError::kInvalidPurpose);

  auto invalid_deadline = config_for(event);
  invalid_deadline.deadline = 0ms;
  EXPECT_EQ(std::get<GrpcLocalEventAppenderConfigError>(
                make_grpc_local_event_appender(std::move(invalid_deadline))),
            GrpcLocalEventAppenderConfigError::kInvalidDeadline);

  auto invalid_span = config_for(event);
  invalid_span.span_id = {};
  EXPECT_EQ(std::get<GrpcLocalEventAppenderConfigError>(
                make_grpc_local_event_appender(std::move(invalid_span))),
            GrpcLocalEventAppenderConfigError::kInvalidSpanId);
}

}  // namespace
}  // namespace engram_ros
