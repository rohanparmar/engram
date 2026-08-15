#include <gtest/gtest.h>

#include <array>
#include <cstdint>
#include <fstream>
#include <iterator>
#include <optional>
#include <ranges>
#include <rclcpp/serialization.hpp>
#include <rclcpp/serialized_message.hpp>
#include <span>
#include <string>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include "engram/v1/event.pb.h"
#include "engram_ros/captured_input.hpp"
#include "engram_ros/exact_event_relay.hpp"
#include "engram_ros/msg/exact_event_wire.hpp"

#ifndef ENGRAM_GOLDEN_EVENT_PATH
#error "ENGRAM_GOLDEN_EVENT_PATH must be provided by CMake"
#endif

namespace engram_ros {
namespace {

std::vector<std::uint8_t> golden_event() {
  std::ifstream input(ENGRAM_GOLDEN_EVENT_PATH, std::ios::binary);
  EXPECT_TRUE(input.is_open());
  return {std::istreambuf_iterator<char>(input), std::istreambuf_iterator<char>()};
}

void append_varint(std::vector<std::uint8_t>& wire, std::uint64_t value) {
  while (value >= 0x80U) {
    wire.push_back(static_cast<std::uint8_t>(value & 0x7fU) | 0x80U);
    value >>= 7U;
  }
  wire.push_back(static_cast<std::uint8_t>(value));
}

void append_empty_length_delimited(std::vector<std::uint8_t>& wire,
                                   const std::uint32_t field_number) {
  append_varint(wire, (static_cast<std::uint64_t>(field_number) << 3U) | 2U);
  wire.push_back(0);
}

void append_varint_field(std::vector<std::uint8_t>& wire, const std::uint32_t field_number,
                         const std::uint64_t value) {
  append_varint(wire, static_cast<std::uint64_t>(field_number) << 3U);
  append_varint(wire, value);
}

void append_length_delimited(std::vector<std::uint8_t>& wire, const std::uint32_t field_number,
                             const std::span<const std::uint8_t> value) {
  append_varint(wire, (static_cast<std::uint64_t>(field_number) << 3U) | 2U);
  append_varint(wire, value.size());
  wire.insert(wire.end(), value.begin(), value.end());
}

void append_evidence_metadata(std::vector<std::uint8_t>& event_wire,
                              const std::span<const std::uint8_t> metadata_wire) {
  std::vector<std::uint8_t> evidence_reference;
  append_length_delimited(evidence_reference, 11, metadata_wire);
  append_length_delimited(event_wire, 16, evidence_reference);
}

std::vector<std::uint8_t> nested_metadata(const std::size_t container_depth) {
  std::vector<std::uint8_t> nested_struct;
  for (std::size_t depth = 1; depth < container_depth; ++depth) {
    std::vector<std::uint8_t> value;
    append_length_delimited(value, 5, nested_struct);
    std::vector<std::uint8_t> entry;
    append_length_delimited(entry, 2, value);
    std::vector<std::uint8_t> outer_struct;
    append_length_delimited(outer_struct, 1, entry);
    nested_struct = std::move(outer_struct);
  }
  return nested_struct;
}

std::size_t varint_size(std::uint64_t value) {
  std::size_t size = 1;
  while (value >= 0x80U) {
    value >>= 7U;
    ++size;
  }
  return size;
}

void pad_with_unknown_field(std::vector<std::uint8_t>& wire, const std::size_t target_size) {
  constexpr std::uint64_t key = (100U << 3U) | 2U;
  const auto prefix_size = wire.size() + varint_size(key);
  auto payload_size = target_size - prefix_size - 1;
  while (prefix_size + varint_size(payload_size) + payload_size != target_size) {
    payload_size = target_size - prefix_size - varint_size(payload_size);
  }
  append_varint(wire, key);
  append_varint(wire, payload_size);
  wire.resize(target_size, 0);
}

void append_unknown_groups(std::vector<std::uint8_t>& wire, const std::size_t depth) {
  constexpr std::uint64_t start_group = (100U << 3U) | 3U;
  constexpr std::uint64_t end_group = (100U << 3U) | 4U;
  for (std::size_t index = 0; index < depth; ++index) {
    append_varint(wire, start_group);
  }
  for (std::size_t index = 0; index < depth; ++index) {
    append_varint(wire, end_group);
  }
}

constexpr std::array<std::uint8_t, 16> fixture_uuid(const std::uint8_t suffix) {
  return {0x01, 0x98, 0x9a, 0xbc, 0x00, 0x00, 0x70, 0x00,
          0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, suffix};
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

std::vector<std::uint8_t> plain_cdr_carrier(const std::span<const std::uint8_t> wire,
                                            const bool little_endian,
                                            const std::uint8_t padding = 0) {
  std::vector<std::uint8_t> carrier{0, static_cast<std::uint8_t>(little_endian ? 1 : 0), 0,
                                    padding};
  const auto length = static_cast<std::uint32_t>(wire.size());
  for (std::size_t index = 0; index < sizeof(length); ++index) {
    const auto shift = little_endian ? index * 8U : (sizeof(length) - 1 - index) * 8U;
    carrier.push_back(static_cast<std::uint8_t>((length >> shift) & 0xffU));
  }
  carrier.insert(carrier.end(), wire.begin(), wire.end());
  carrier.resize(carrier.size() + padding, 0);
  return carrier;
}

CapturedRosInput capture_with_provenance(std::vector<std::uint8_t> serialized,
                                         RosTransportProvenance provenance,
                                         std::string type = "engram_ros/msg/ExactEventWire") {
  auto binding = freeze_ros_binding({
      .resolved_topic = "/engram/events",
      .interface_type = std::move(type),
      .serialization_format = "cdr",
      .type_description_hash = "",
      .source_binding_id = "canonical-events",
  });
  EXPECT_TRUE(std::holds_alternative<RosBindingHandle>(binding));
  auto captured = capture_ros_input(std::get<RosBindingHandle>(std::move(binding)),
                                    std::move(provenance), serialized, 1'048'704);
  EXPECT_TRUE(std::holds_alternative<CapturedRosInput>(captured));
  return std::get<CapturedRosInput>(std::move(captured));
}

CapturedRosInput capture(std::vector<std::uint8_t> serialized,
                         std::string type = "engram_ros/msg/ExactEventWire") {
  return capture_with_provenance(std::move(serialized),
                                 LiveDdsProvenance{.source_timestamp_ns = 0,
                                                   .received_timestamp_ns = 99,
                                                   .configured_clock_uncertainty_ms = 7,
                                                   .publication_sequence = std::nullopt,
                                                   .reception_sequence = std::nullopt,
                                                   .publisher_gid = {}},
                                 std::move(type));
}

class ScriptedAppender final : public EventAppendPort {
 public:
  explicit ScriptedAppender(std::vector<AppendDisposition> script) : script_(std::move(script)) {
    attempts_.reserve(script_.size());
  }

  AppendAttempt append(const PendingEventWire& event) noexcept override {
    const auto index = attempts_.size();
    if (index >= script_.size()) {
      return {.disposition = AppendDisposition::kFatal, .reason = 0};
    }
    try {
      attempts_.emplace_back(event.exact_wire().begin(), event.exact_wire().end());
    } catch (...) {
      return {.disposition = AppendDisposition::kFatal, .reason = 0};
    }
    return {.disposition = script_[index], .reason = 0};
  }

  const std::vector<std::vector<std::uint8_t>>& attempts() const noexcept { return attempts_; }

 private:
  std::vector<AppendDisposition> script_;
  std::vector<std::vector<std::uint8_t>> attempts_;
};

static_assert(!std::is_copy_constructible_v<ExactEventRelay>);
static_assert(!std::is_copy_assignable_v<ExactEventRelay>);
static_assert(!std::is_move_constructible_v<ExactEventRelay>);
static_assert(!std::is_move_assignable_v<ExactEventRelay>);

TEST(ExactEventRelay, PreparesTheExactCanonicalWireAndKnownBatchHash) {
  const auto wire = golden_event();

  auto prepared = prepare_exact_event(capture(serialize_carrier(wire)));

  ASSERT_TRUE(std::holds_alternative<PendingEventWire>(prepared));
  const auto& pending = std::get<PendingEventWire>(prepared);
  EXPECT_TRUE(std::ranges::equal(pending.exact_wire(), wire));
  constexpr std::array<std::uint8_t, 32> expected_hash{
      0xa5, 0x95, 0x77, 0xe4, 0x17, 0x5c, 0xa4, 0x11, 0x9b, 0xf4, 0xbe,
      0x59, 0x79, 0xbd, 0xdf, 0x5e, 0x8b, 0x55, 0x47, 0x46, 0xf4, 0x4c,
      0xd1, 0x96, 0xd2, 0x93, 0xda, 0x2d, 0xb6, 0x92, 0x0f, 0xfa};
  EXPECT_EQ(pending.batch_hash(), expected_hash);
  EXPECT_EQ(pending.event_id(), fixture_uuid(1));
  EXPECT_EQ(pending.tenant_id(), fixture_uuid(2));
  EXPECT_EQ(pending.site_id(), fixture_uuid(3));
  EXPECT_EQ(pending.source_actor_id(), fixture_uuid(4));
  EXPECT_EQ(pending.robot_id(), fixture_uuid(5));
  EXPECT_EQ(pending.robot_boot_id(), fixture_uuid(6));
  constexpr std::array<std::uint8_t, 16> expected_trace{0x10, 0x21, 0x32, 0x43, 0x54, 0x65,
                                                        0x76, 0x87, 0x98, 0xa9, 0xba, 0xcb,
                                                        0xdc, 0xed, 0xfe, 0x0f};
  EXPECT_EQ(pending.trace_id(), expected_trace);
  EXPECT_EQ(pending.source_sequence(), 9'007'199'254'740'993ULL);
}

TEST(ExactEventRelay, LiveAndMcapCapturesYieldIdenticalInnerWireAndBatchHash) {
  const auto wire = golden_event();
  const auto carrier = serialize_carrier(wire);
  auto live = prepare_exact_event(capture(carrier));
  auto mcap = prepare_exact_event(
      capture_with_provenance(carrier, DirectMcapProvenance{.storage_topic_id = 7,
                                                            .reader_record_index = 11,
                                                            .publish_timestamp_ns = 13,
                                                            .log_timestamp_ns = 17,
                                                            .message_sequence = 19}));

  ASSERT_TRUE(std::holds_alternative<PendingEventWire>(live));
  ASSERT_TRUE(std::holds_alternative<PendingEventWire>(mcap));
  EXPECT_TRUE(std::ranges::equal(std::get<PendingEventWire>(live).exact_wire(), wire));
  EXPECT_TRUE(std::ranges::equal(std::get<PendingEventWire>(mcap).exact_wire(), wire));
  EXPECT_EQ(std::get<PendingEventWire>(live).batch_hash(),
            std::get<PendingEventWire>(mcap).batch_hash());
}

TEST(ExactEventRelay, RejectsWrongCarrierTypeAndMalformedEventBeforeAppend) {
  auto wrong_type = prepare_exact_event(
      capture(serialize_carrier(golden_event()), "std_msgs/msg/UInt8MultiArray"));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(wrong_type));
  EXPECT_EQ(std::get<PrepareError>(wrong_type), PrepareError::kBindingMismatch);

  auto malformed = prepare_exact_event(capture(serialize_carrier({0x0a, 0x10, 0x01})));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(malformed));
  EXPECT_EQ(std::get<PrepareError>(malformed), PrepareError::kMalformedEvent);
}

TEST(ExactEventRelay, RejectsInvalidUuidAndZeroTraceIdentitiesBeforeAppend) {
  const auto golden = golden_event();
  engram::v1::EventEnvelope envelope;
  ASSERT_TRUE(envelope.ParseFromArray(golden.data(), static_cast<int>(golden.size())));
  const auto expect_invalid = [](const engram::v1::EventEnvelope& candidate) {
    const auto serialized = candidate.SerializeAsString();
    const auto* first = reinterpret_cast<const std::uint8_t*>(serialized.data());
    auto prepared = prepare_exact_event(
        capture(serialize_carrier(std::vector<std::uint8_t>(first, first + serialized.size()))));
    ASSERT_TRUE(std::holds_alternative<PrepareError>(prepared));
    EXPECT_EQ(std::get<PrepareError>(prepared), PrepareError::kInvalidEventIdentity);
  };

  auto invalid_event_id = envelope;
  invalid_event_id.set_event_id(std::string(16, '\0'));
  expect_invalid(invalid_event_id);

  auto invalid_actor_id = envelope;
  invalid_actor_id.set_source_actor_id(std::string(16, '\0'));
  expect_invalid(invalid_actor_id);

  auto invalid_boot_id = envelope;
  invalid_boot_id.set_robot_boot_id(std::string(16, '\0'));
  expect_invalid(invalid_boot_id);

  auto invalid_trace_id = envelope;
  invalid_trace_id.set_trace_id(std::string(16, '\0'));
  expect_invalid(invalid_trace_id);
}

TEST(ExactEventRelay, RejectsEmptyTruncatedAndTrailingCarriers) {
  auto empty = prepare_exact_event(capture({}));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(empty));
  EXPECT_EQ(std::get<PrepareError>(empty), PrepareError::kMalformedCarrier);

  auto truncated_wire = serialize_carrier(golden_event());
  truncated_wire.pop_back();
  auto truncated = prepare_exact_event(capture(std::move(truncated_wire)));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(truncated));
  EXPECT_EQ(std::get<PrepareError>(truncated), PrepareError::kMalformedCarrier);

  auto trailing_wire = serialize_carrier(golden_event());
  trailing_wire.push_back(0);
  auto trailing = prepare_exact_event(capture(std::move(trailing_wire)));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(trailing));
  EXPECT_EQ(std::get<PrepareError>(trailing), PrepareError::kMalformedCarrier);
}

TEST(ExactEventRelay, AcceptsPlainCdrLittleAndBigEndianWithDeclaredPadding) {
  auto wire = golden_event();
  while ((wire.size() + 8) % 4 == 0) {
    append_varint_field(wire, 100, 1);
  }
  const auto padding = static_cast<std::uint8_t>(4 - ((wire.size() + 8) % 4));

  for (const bool little_endian : {true, false}) {
    auto prepared = prepare_exact_event(capture(plain_cdr_carrier(wire, little_endian, padding)));

    ASSERT_TRUE(std::holds_alternative<PendingEventWire>(prepared));
    EXPECT_TRUE(std::ranges::equal(std::get<PendingEventWire>(prepared).exact_wire(), wire));
  }
}

TEST(ExactEventRelay, RejectsUnsupportedCdrAndInvalidDeclaredPadding) {
  const auto wire = golden_event();
  auto unsupported = plain_cdr_carrier(wire, true);
  unsupported[1] = 7;
  auto unsupported_result = prepare_exact_event(capture(std::move(unsupported)));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(unsupported_result));
  EXPECT_EQ(std::get<PrepareError>(unsupported_result), PrepareError::kMalformedCarrier);

  auto corrupt_padding = plain_cdr_carrier(wire, true, 3);
  corrupt_padding.back() = 1;
  auto corrupt_result = prepare_exact_event(capture(std::move(corrupt_padding)));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(corrupt_result));
  EXPECT_EQ(std::get<PrepareError>(corrupt_result), PrepareError::kMalformedCarrier);
}

TEST(ExactEventRelay, RejectsEmptyAndTrailingMalformedEventWires) {
  auto empty = prepare_exact_event(capture(serialize_carrier({})));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(empty));
  EXPECT_EQ(std::get<PrepareError>(empty), PrepareError::kEmptyEvent);

  auto wire = golden_event();
  wire.push_back(0x80);
  auto malformed = prepare_exact_event(capture(serialize_carrier(wire)));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(malformed));
  EXPECT_EQ(std::get<PrepareError>(malformed), PrepareError::kMalformedEvent);
}

TEST(ExactEventRelay, AcceptsTheInclusiveEventSizeBoundaryAndRejectsOversizeCarrier) {
  auto wire = golden_event();
  pad_with_unknown_field(wire, kMaximumExactEventWireBytes);
  ASSERT_EQ(wire.size(), kMaximumExactEventWireBytes);
  ASSERT_EQ(serialize_carrier(wire).size(), kMaximumExactEventCarrierBytes);

  auto maximum = prepare_exact_event(capture(serialize_carrier(wire)));

  ASSERT_TRUE(std::holds_alternative<PendingEventWire>(maximum));
  EXPECT_TRUE(std::ranges::equal(std::get<PendingEventWire>(maximum).exact_wire(), wire));

  std::vector<std::uint8_t> oversize_carrier(kMaximumExactEventCarrierBytes + 1, 0);
  auto oversize = prepare_exact_event(capture(std::move(oversize_carrier)));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(oversize));
  EXPECT_EQ(std::get<PrepareError>(oversize), PrepareError::kOversizeEvent);
}

TEST(ExactEventRelay, RejectsOverLimitCausalParentsDuringStructuralPreflight) {
  auto wire = golden_event();
  for (std::size_t index = 0; index < 255; ++index) {
    append_empty_length_delimited(wire, 15);
  }

  auto prepared = prepare_exact_event(capture(serialize_carrier(wire)));

  ASSERT_TRUE(std::holds_alternative<PrepareError>(prepared));
  EXPECT_EQ(std::get<PrepareError>(prepared), PrepareError::kEventResourceLimit);
}

TEST(ExactEventRelay, RejectsOverLimitEvidenceReferencesDuringStructuralPreflight) {
  auto wire = golden_event();
  for (std::size_t index = 0; index < 255; ++index) {
    append_empty_length_delimited(wire, 16);
  }

  auto prepared = prepare_exact_event(capture(serialize_carrier(wire)));

  ASSERT_TRUE(std::holds_alternative<PrepareError>(prepared));
  EXPECT_EQ(std::get<PrepareError>(prepared), PrepareError::kEventResourceLimit);
}

TEST(ExactEventRelay, RejectsOverLimitMetadataNodesDuringStructuralPreflight) {
  auto wire = golden_event();
  std::vector<std::uint8_t> metadata;
  for (std::size_t index = 0; index < 4'097; ++index) {
    append_empty_length_delimited(metadata, 1);
  }
  append_evidence_metadata(wire, metadata);

  auto prepared = prepare_exact_event(capture(serialize_carrier(wire)));

  ASSERT_TRUE(std::holds_alternative<PrepareError>(prepared));
  EXPECT_EQ(std::get<PrepareError>(prepared), PrepareError::kEventResourceLimit);
}

TEST(ExactEventRelay, RejectsOverLimitMetadataDepthDuringStructuralPreflight) {
  auto wire = golden_event();
  append_evidence_metadata(wire, nested_metadata(33));

  auto prepared = prepare_exact_event(capture(serialize_carrier(wire)));

  ASSERT_TRUE(std::holds_alternative<PrepareError>(prepared));
  EXPECT_EQ(std::get<PrepareError>(prepared), PrepareError::kEventResourceLimit);
}

TEST(ExactEventRelay, AcceptsInclusiveCountAndMetadataDepthBoundaries) {
  auto causal_wire = golden_event();
  for (std::size_t index = 0; index < 254; ++index) {
    append_empty_length_delimited(causal_wire, 15);
  }
  EXPECT_TRUE(std::holds_alternative<PendingEventWire>(
      prepare_exact_event(capture(serialize_carrier(causal_wire)))));

  auto evidence_wire = golden_event();
  for (std::size_t index = 0; index < 254; ++index) {
    append_empty_length_delimited(evidence_wire, 16);
  }
  EXPECT_TRUE(std::holds_alternative<PendingEventWire>(
      prepare_exact_event(capture(serialize_carrier(evidence_wire)))));

  auto metadata_wire = golden_event();
  append_evidence_metadata(metadata_wire, nested_metadata(32));
  EXPECT_TRUE(std::holds_alternative<PendingEventWire>(
      prepare_exact_event(capture(serialize_carrier(metadata_wire)))));
}

TEST(ExactEventRelay, EnforcesUnknownGroupDepthDuringStructuralPreflight) {
  auto at_limit = golden_event();
  append_unknown_groups(at_limit, 32);
  EXPECT_TRUE(std::holds_alternative<PendingEventWire>(
      prepare_exact_event(capture(serialize_carrier(at_limit)))));

  auto over_limit = golden_event();
  append_unknown_groups(over_limit, 33);
  auto prepared = prepare_exact_event(capture(serialize_carrier(over_limit)));
  ASSERT_TRUE(std::holds_alternative<PrepareError>(prepared));
  EXPECT_EQ(std::get<PrepareError>(prepared), PrepareError::kEventResourceLimit);
}

TEST(ExactEventRelay, RejectsDuplicateRequiredIdentityFields) {
  auto wire = golden_event();
  constexpr auto duplicate_id = fixture_uuid(1);
  append_length_delimited(wire, 1, duplicate_id);

  auto prepared = prepare_exact_event(capture(serialize_carrier(wire)));

  ASSERT_TRUE(std::holds_alternative<PrepareError>(prepared));
  EXPECT_EQ(std::get<PrepareError>(prepared), PrepareError::kInvalidEventIdentity);
}

TEST(ExactEventRelay, RetainsIdenticalBytesAcrossRetryAndThenResolvesAccepted) {
  const auto wire = golden_event();
  ScriptedAppender appender(
      {AppendDisposition::kRetryIdentical, AppendDisposition::kDurableAccepted});
  ExactEventRelay relay(appender);

  EXPECT_EQ(relay.step(capture(serialize_carrier(wire))).code, RelayStepCode::kRetryPending);
  EXPECT_TRUE(relay.has_pending());
  EXPECT_EQ(relay.step(std::nullopt).code, RelayStepCode::kDurableAccepted);
  EXPECT_FALSE(relay.has_pending());
  ASSERT_EQ(appender.attempts().size(), 2U);
  EXPECT_EQ(appender.attempts()[0], wire);
  EXPECT_EQ(appender.attempts()[1], wire);
}

TEST(ExactEventRelay, RetainsDuplicateUnknownFieldWireAcrossRetryAndDuplicateResolution) {
  auto wire = golden_event();
  append_varint_field(wire, 100, 1);
  append_varint_field(wire, 100, 1);
  ScriptedAppender appender(
      {AppendDisposition::kRetryIdentical, AppendDisposition::kDurableDuplicate});
  ExactEventRelay relay(appender);

  const auto retry = relay.step(capture(serialize_carrier(wire)));

  ASSERT_EQ(retry.code, RelayStepCode::kRetryPending);
  ASSERT_NE(relay.pending(), nullptr);
  constexpr std::array<std::uint8_t, 32> expected_hash{
      0x08, 0x42, 0x3a, 0x1c, 0x30, 0x2d, 0x7e, 0xef, 0x46, 0xba, 0x7c,
      0x21, 0x16, 0xbe, 0xca, 0x30, 0x0f, 0xc6, 0x97, 0x3f, 0xbe, 0x48,
      0xad, 0xe8, 0xa6, 0xe9, 0x22, 0x46, 0x4d, 0x02, 0xed, 0x24};
  EXPECT_EQ(relay.pending()->batch_hash(), expected_hash);
  EXPECT_EQ(relay.step(std::nullopt).code, RelayStepCode::kDurableDuplicate);
  ASSERT_EQ(appender.attempts().size(), 2U);
  EXPECT_EQ(appender.attempts()[0], wire);
  EXPECT_EQ(appender.attempts()[1], wire);
}

TEST(ExactEventRelay, ReturnsInputUnconsumedWhileAnExactRetryIsPending) {
  const auto first_wire = golden_event();
  auto second_wire = golden_event();
  append_varint_field(second_wire, 100, 2);
  const auto second_carrier = serialize_carrier(second_wire);
  ScriptedAppender appender(
      {AppendDisposition::kRetryIdentical, AppendDisposition::kDurableAccepted});
  ExactEventRelay relay(appender);
  ASSERT_EQ(relay.step(capture(serialize_carrier(first_wire))).code, RelayStepCode::kRetryPending);

  auto blocked = relay.step(capture(second_carrier));

  ASSERT_EQ(blocked.code, RelayStepCode::kInputWhilePending);
  ASSERT_TRUE(blocked.unconsumed_input.has_value());
  EXPECT_TRUE(std::ranges::equal(blocked.unconsumed_input->exact_bytes(), second_carrier));
  EXPECT_EQ(appender.attempts().size(), 1U);
  EXPECT_EQ(relay.step(std::nullopt).code, RelayStepCode::kDurableAccepted);
}

TEST(ExactEventRelay, FatalDispositionLatchesAndReturnsLaterInputUnconsumed) {
  const auto later_carrier = serialize_carrier(golden_event());
  ScriptedAppender appender({AppendDisposition::kFatal, AppendDisposition::kDurableAccepted});
  ExactEventRelay relay(appender);

  const auto failed = relay.step(capture(serialize_carrier(golden_event())));

  EXPECT_EQ(failed.code, RelayStepCode::kFatal);
  EXPECT_TRUE(relay.fatal());
  EXPECT_TRUE(relay.has_pending());
  auto latched = relay.step(capture(later_carrier));
  EXPECT_EQ(latched.code, RelayStepCode::kFatal);
  ASSERT_TRUE(latched.unconsumed_input.has_value());
  EXPECT_TRUE(std::ranges::equal(latched.unconsumed_input->exact_bytes(), later_carrier));
  EXPECT_EQ(appender.attempts().size(), 1U);
}

TEST(ExactEventRelay, RejectedAndQuarantinedDispositionsResolveWithoutDurableSuccess) {
  for (const auto [disposition, expected] :
       {std::pair{AppendDisposition::kRejected, RelayStepCode::kRejected},
        std::pair{AppendDisposition::kQuarantined, RelayStepCode::kQuarantined}}) {
    ScriptedAppender appender({disposition});
    ExactEventRelay relay(appender);

    EXPECT_EQ(relay.step(capture(serialize_carrier(golden_event()))).code, expected);
    EXPECT_FALSE(relay.has_pending());
    EXPECT_FALSE(relay.fatal());
    EXPECT_EQ(appender.attempts().size(), 1U);
  }
}

}  // namespace
}  // namespace engram_ros
