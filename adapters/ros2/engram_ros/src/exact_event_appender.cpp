#include "engram_ros/exact_event_appender.hpp"

#include <arpa/inet.h>
#include <grpcpp/grpcpp.h>

#include <algorithm>
#include <array>
#include <charconv>
#include <chrono>
#include <cstdint>
#include <memory>
#include <new>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>

#include "engram/v1/services.grpc.pb.h"

namespace engram_ros {
namespace {

constexpr char kAppendReasonMetadataKey[] = "engram-append-reason-code";

template <std::size_t Size>
std::string protobuf_bytes(const std::array<std::uint8_t, Size>& value) {
  return {reinterpret_cast<const char*>(value.data()), value.size()};
}

std::string protobuf_bytes(const std::span<const std::uint8_t> value) {
  return {reinterpret_cast<const char*>(value.data()), value.size()};
}

bool valid_uuid_v7(const std::array<std::uint8_t, 16>& value) noexcept {
  return (value[6] & 0xf0U) == 0x70U && (value[8] & 0xc0U) == 0x80U;
}

bool valid_span_id(const std::array<std::uint8_t, 8>& value) noexcept {
  return std::ranges::any_of(value, [](const std::uint8_t byte) { return byte != 0; });
}

bool valid_purpose(const std::string_view purpose) noexcept {
  constexpr std::string_view whitespace{" \t\n\r\f\v"};
  return !purpose.empty() && whitespace.find(purpose.front()) == std::string_view::npos &&
         whitespace.find(purpose.back()) == std::string_view::npos;
}

bool valid_port(const std::string_view text) noexcept {
  if (text.empty()) {
    return false;
  }
  std::uint32_t port = 0;
  const auto [end, error] = std::from_chars(text.data(), text.data() + text.size(), port);
  return error == std::errc{} && end == text.data() + text.size() && port > 0 && port <= 65'535;
}

template <std::size_t BufferSize, typename Address>
bool parse_numeric_address(const int family, const std::string_view host,
                           Address& address) noexcept {
  if (host.empty() || host.size() >= BufferSize) {
    return false;
  }
  std::array<char, BufferSize> buffer{};
  std::ranges::copy(host, buffer.begin());
  return inet_pton(family, buffer.data(), &address) == 1;
}

bool valid_loopback_endpoint(const std::string_view endpoint) noexcept {
  if (endpoint.empty()) {
    return false;
  }
  if (endpoint.front() == '[') {
    const auto closing = endpoint.find(']');
    if (closing == std::string_view::npos || closing + 2 > endpoint.size() ||
        endpoint[closing + 1] != ':' || !valid_port(endpoint.substr(closing + 2))) {
      return false;
    }
    const auto host = endpoint.substr(1, closing - 1);
    in6_addr address{};
    return parse_numeric_address<INET6_ADDRSTRLEN>(AF_INET6, host, address) &&
           IN6_IS_ADDR_LOOPBACK(&address);
  }

  const auto separator = endpoint.rfind(':');
  if (separator == std::string_view::npos || endpoint.find(':') != separator ||
      !valid_port(endpoint.substr(separator + 1))) {
    return false;
  }
  const auto host = endpoint.substr(0, separator);
  in_addr address{};
  if (!parse_numeric_address<INET_ADDRSTRLEN>(AF_INET, host, address)) {
    return false;
  }
  return (ntohl(address.s_addr) & 0xff00'0000U) == 0x7f00'0000U;
}

template <std::size_t Size>
bool matches_protobuf_bytes(const std::string_view actual,
                            const std::array<std::uint8_t, Size>& expected) noexcept {
  return actual.size() == expected.size() &&
         std::equal(actual.begin(), actual.end(), expected.begin(),
                    [](const char left, const std::uint8_t right) {
                      return static_cast<std::uint8_t>(left) == right;
                    });
}

std::optional<GrpcLocalEventAppenderConfigError> config_error(
    const GrpcLocalEventAppenderConfig& config) noexcept {
  if (!valid_loopback_endpoint(config.endpoint)) {
    return GrpcLocalEventAppenderConfigError::kInvalidEndpoint;
  }
  if (!valid_uuid_v7(config.tenant_id) || !valid_uuid_v7(config.site_id) ||
      !valid_uuid_v7(config.principal_id) || !valid_uuid_v7(config.robot_id)) {
    return GrpcLocalEventAppenderConfigError::kInvalidIdentity;
  }
  if (!valid_purpose(config.purpose)) {
    return GrpcLocalEventAppenderConfigError::kInvalidPurpose;
  }
  if (config.deadline.count() <= 0) {
    return GrpcLocalEventAppenderConfigError::kInvalidDeadline;
  }
  if (!valid_span_id(config.span_id)) {
    return GrpcLocalEventAppenderConfigError::kInvalidSpanId;
  }
  return std::nullopt;
}

template <std::size_t Size>
void append_lowercase_hex(std::string& output, const std::array<std::uint8_t, Size>& value) {
  constexpr char digits[] = "0123456789abcdef";
  for (const auto byte : value) {
    output.push_back(digits[byte >> 4]);
    output.push_back(digits[byte & 0x0f]);
  }
}

std::string traceparent(const PendingEventWire& event, const std::array<std::uint8_t, 8>& span_id) {
  std::string value;
  value.reserve(55);
  value.append("00-");
  append_lowercase_hex(value, event.trace_id());
  value.push_back('-');
  append_lowercase_hex(value, span_id);
  value.append("-01");
  return value;
}

AppendAttempt fatal(const std::int32_t reason = 0) noexcept {
  return {.disposition = AppendDisposition::kFatal, .reason = reason};
}

AppendAttempt retry_storage() noexcept {
  return {.disposition = AppendDisposition::kRetryIdentical,
          .reason = engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE};
}

bool matches_trusted_scope(const GrpcLocalEventAppenderConfig& config,
                           const PendingEventWire& event) noexcept {
  return config.tenant_id == event.tenant_id() && config.site_id == event.site_id() &&
         config.robot_id == event.robot_id();
}

struct MetadataReason {
  bool present{false};
  bool valid{false};
  engram::v1::EventAppendReasonCode value{engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED};
};

template <typename Metadata>
void collect_reason_metadata(const Metadata& metadata, MetadataReason& result) {
  const auto range = metadata.equal_range(kAppendReasonMetadataKey);
  for (auto entry = range.first; entry != range.second; ++entry) {
    if (result.present) {
      result.valid = false;
      return;
    }
    result.present = true;
    const std::string value(entry->second.data(), entry->second.size());
    result.valid = engram::v1::EventAppendReasonCode_Parse(value, &result.value);
  }
}

MetadataReason transport_reason(const grpc::ClientContext& context) {
  MetadataReason result;
  collect_reason_metadata(context.GetServerTrailingMetadata(), result);
  return result;
}

AppendAttempt map_transport_status(const grpc::Status& status, const grpc::ClientContext& context) {
  switch (status.error_code()) {
    case grpc::StatusCode::UNAVAILABLE:
    case grpc::StatusCode::DEADLINE_EXCEEDED:
      return retry_storage();
    case grpc::StatusCode::RESOURCE_EXHAUSTED: {
      const auto reason = transport_reason(context);
      if (reason.present && reason.valid &&
          reason.value == engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE) {
        return retry_storage();
      }
      return fatal(reason.present && reason.valid ? static_cast<std::int32_t>(reason.value) : 0);
    }
    default:
      return fatal();
  }
}

AppendAttempt map_response(const engram::v1::AppendEventsResponse& response,
                           const PendingEventWire& event) noexcept {
  if (response.results_size() != 1) {
    return fatal();
  }
  const auto& result = response.results(0);
  const auto status = static_cast<std::int32_t>(result.status());
  const auto reason = static_cast<std::int32_t>(result.reason_code());
  if (!matches_protobuf_bytes(result.event_id(), event.event_id()) ||
      result.admission_scope() != engram::v1::EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY ||
      !engram::v1::EventAppendStatus_IsValid(status) ||
      !engram::v1::EventAppendReasonCode_IsValid(reason)) {
    return fatal(reason);
  }

  switch (result.status()) {
    case engram::v1::EVENT_APPEND_STATUS_ACCEPTED:
      if (result.reason_code() != engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED ||
          response.highest_durable_source_sequence() != event.source_sequence()) {
        return fatal(reason);
      }
      return {.disposition = AppendDisposition::kDurableAccepted, .reason = reason};
    case engram::v1::EVENT_APPEND_STATUS_DUPLICATE:
      if (result.reason_code() != engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED ||
          response.highest_durable_source_sequence() != event.source_sequence()) {
        return fatal(reason);
      }
      return {.disposition = AppendDisposition::kDurableDuplicate, .reason = reason};
    case engram::v1::EVENT_APPEND_STATUS_REJECTED:
      if (result.reason_code() == engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED ||
          result.reason_code() == engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE) {
        return fatal(reason);
      }
      return {.disposition = AppendDisposition::kRejected, .reason = reason};
    case engram::v1::EVENT_APPEND_STATUS_QUARANTINED:
      if (result.reason_code() == engram::v1::EVENT_APPEND_REASON_CODE_UNSPECIFIED ||
          result.reason_code() == engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE) {
        return fatal(reason);
      }
      return {.disposition = AppendDisposition::kQuarantined, .reason = reason};
    case engram::v1::EVENT_APPEND_STATUS_RETRYABLE_ERROR:
      if (result.reason_code() != engram::v1::EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE) {
        return fatal(reason);
      }
      return {.disposition = AppendDisposition::kRetryIdentical, .reason = reason};
    case engram::v1::EVENT_APPEND_STATUS_UNSPECIFIED:
      return fatal(reason);
  }
  return fatal(reason);
}

}  // namespace

struct GrpcLocalEventAppender::Impl {
  Impl(GrpcLocalEventAppenderConfig trusted_config,
       std::unique_ptr<engram::v1::EngramMemoryService::StubInterface> client_stub) noexcept
      : config(std::move(trusted_config)), stub(std::move(client_stub)) {}

  GrpcLocalEventAppenderConfig config;
  std::unique_ptr<engram::v1::EngramMemoryService::StubInterface> stub;
};

GrpcLocalEventAppender::GrpcLocalEventAppender(std::unique_ptr<Impl> impl) noexcept
    : impl_(std::move(impl)) {}

GrpcLocalEventAppender::~GrpcLocalEventAppender() = default;

AppendAttempt GrpcLocalEventAppender::append(const PendingEventWire& event) noexcept {
  if (impl_ == nullptr || impl_->stub == nullptr || !matches_trusted_scope(impl_->config, event)) {
    return fatal(engram::v1::EVENT_APPEND_REASON_CODE_SCOPE_MISMATCH);
  }

  try {
    const auto now = std::chrono::system_clock::now();
    const auto maximum_delta = std::chrono::duration_cast<std::chrono::milliseconds>(
        std::chrono::system_clock::time_point::max() - now);
    if (impl_->config.deadline > maximum_delta) {
      return fatal();
    }

    engram::v1::AppendEventsRequest request;
    auto* context = request.mutable_context();
    context->set_request_id(protobuf_bytes(event.event_id()));
    context->set_trace_id(protobuf_bytes(event.trace_id()));
    context->set_span_id(protobuf_bytes(impl_->config.span_id));
    context->set_principal_id(protobuf_bytes(impl_->config.principal_id));
    context->set_tenant_id(protobuf_bytes(impl_->config.tenant_id));
    context->set_site_id(protobuf_bytes(impl_->config.site_id));
    context->set_robot_id(protobuf_bytes(impl_->config.robot_id));
    context->set_purpose(impl_->config.purpose);
    request.set_robot_boot_id(protobuf_bytes(event.robot_boot_id()));
    request.set_compression(engram::v1::COMPRESSION_NONE);
    request.set_batch_hash(protobuf_bytes(event.batch_hash()));
    request.add_event_wires(protobuf_bytes(event.exact_wire()));

    grpc::ClientContext client_context;
    client_context.set_deadline(now + impl_->config.deadline);
    client_context.AddMetadata("traceparent", traceparent(event, impl_->config.span_id));
    engram::v1::AppendEventsResponse response;
    const auto status = impl_->stub->AppendEvents(&client_context, request, &response);
    if (!status.ok()) {
      return map_transport_status(status, client_context);
    }
    return map_response(response, event);
  } catch (const std::bad_alloc&) {
    return fatal();
  } catch (...) {
    return fatal();
  }
}

MakeGrpcLocalEventAppenderResult make_grpc_local_event_appender(
    GrpcLocalEventAppenderConfig config) noexcept {
  if (const auto error = config_error(config); error.has_value()) {
    return *error;
  }
  try {
    auto channel = grpc::CreateChannel(config.endpoint, grpc::InsecureChannelCredentials());
    if (channel == nullptr) {
      return GrpcLocalEventAppenderConfigError::kTransportInitializationFailure;
    }
    auto stub = engram::v1::EngramMemoryService::NewStub(std::move(channel));
    if (stub == nullptr) {
      return GrpcLocalEventAppenderConfigError::kTransportInitializationFailure;
    }
    auto impl = std::make_unique<GrpcLocalEventAppender::Impl>(std::move(config), std::move(stub));
    return std::unique_ptr<GrpcLocalEventAppender>(new GrpcLocalEventAppender(std::move(impl)));
  } catch (const std::bad_alloc&) {
    return GrpcLocalEventAppenderConfigError::kAllocationFailure;
  } catch (...) {
    return GrpcLocalEventAppenderConfigError::kTransportInitializationFailure;
  }
}

}  // namespace engram_ros
