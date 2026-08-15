#include <gtest/gtest.h>

#include <array>
#include <cstdint>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "engram_ros/intake_queue.hpp"

namespace engram_ros {
namespace {

IntakeMetadata metadata() {
  IntakeMetadata value;
  value.source_binding = std::make_shared<const IntakeSourceBindingMetadata>(
      IntakeSourceBindingMetadata{.topic_name = "/camera/frames",
                                  .topic_type = "std_msgs/msg/String",
                                  .source_binding_id = "front-camera-binding"});
  value.source_timestamp_ns = 123;
  value.received_timestamp_ns = 456;
  value.configured_clock_uncertainty_ms = 7;
  value.publication_sequence_number = 9;
  value.publication_sequence_number_supported = true;
  value.reception_sequence_number = 10;
  value.reception_sequence_number_supported = true;
  value.publisher_gid.fill(0x2a);
  return value;
}

TEST(IntakeQueue, RejectsMissingSharedSourceBindingMetadata) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 16, .max_message_bytes = 8});
  IntakeMetadata missing_source;
  ASSERT_EQ(queue.activate(), IntakeResult::kAccepted);

  EXPECT_EQ(queue.try_push(std::move(missing_source), std::array<std::uint8_t, 1>{1}),
            IntakeResult::kInvalidSourceConfiguration);
}

TEST(IntakeQueue, RejectsWhileInactiveWithoutRetainingPayload) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 16, .max_message_bytes = 8});
  const std::array<std::uint8_t, 3> bytes{1, 2, 3};

  EXPECT_EQ(queue.try_push(metadata(), bytes), IntakeResult::kInactive);
  EXPECT_EQ(queue.item_count(), 0U);
  EXPECT_EQ(queue.byte_count(), 0U);
}

TEST(IntakeQueue, OwnsAcceptedBytesAndSharesImmutableSourceBindingMetadata) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 16, .max_message_bytes = 8});
  std::vector<std::uint8_t> bytes{1, 2, 3};
  auto source = metadata();
  const auto expected_source_binding = source.source_binding;
  ASSERT_EQ(queue.activate(), IntakeResult::kAccepted);

  ASSERT_EQ(queue.try_push(source, bytes), IntakeResult::kAccepted);
  bytes[0] = 99;

  auto item = queue.try_pop();
  ASSERT_TRUE(item.has_value());
  EXPECT_EQ(item->serialized_bytes, (std::vector<std::uint8_t>{1, 2, 3}));
  EXPECT_EQ(item->metadata.source_binding, expected_source_binding);
  EXPECT_EQ(item->metadata.source_binding->topic_name, "/camera/frames");
  EXPECT_EQ(item->metadata.source_binding->topic_type, "std_msgs/msg/String");
  EXPECT_EQ(item->metadata.source_binding->source_binding_id, "front-camera-binding");
  EXPECT_EQ(item->metadata.source_timestamp_ns, 123);
  EXPECT_EQ(item->metadata.received_timestamp_ns, 456);
  EXPECT_EQ(item->metadata.configured_clock_uncertainty_ms, 7U);
}

TEST(IntakeQueue, ReportsOversizeBeforeCapacity) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 8, .max_message_bytes = 3});
  ASSERT_EQ(queue.activate(), IntakeResult::kAccepted);

  EXPECT_EQ(queue.try_push(metadata(), std::array<std::uint8_t, 4>{1, 2, 3, 4}),
            IntakeResult::kOversize);
  EXPECT_EQ(queue.item_count(), 0U);
}

TEST(IntakeQueue, EnforcesItemAndByteBounds) {
  const std::array<std::uint8_t, 3> bytes{1, 2, 3};
  BoundedIntakeQueue item_bounded({.max_items = 1, .max_bytes = 8, .max_message_bytes = 8});
  ASSERT_EQ(item_bounded.activate(), IntakeResult::kAccepted);
  ASSERT_EQ(item_bounded.try_push(metadata(), bytes), IntakeResult::kAccepted);
  EXPECT_EQ(item_bounded.try_push(metadata(), bytes), IntakeResult::kQueueFull);

  BoundedIntakeQueue byte_bounded({.max_items = 3, .max_bytes = 5, .max_message_bytes = 5});
  ASSERT_EQ(byte_bounded.activate(), IntakeResult::kAccepted);
  ASSERT_EQ(byte_bounded.try_push(metadata(), bytes), IntakeResult::kAccepted);
  EXPECT_EQ(byte_bounded.try_push(metadata(), bytes), IntakeResult::kQueueFull);
}

TEST(IntakeQueue, DeactivateClosesAdmissionAndClearReleasesAcceptedItems) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 16, .max_message_bytes = 8});
  const std::array<std::uint8_t, 3> bytes{1, 2, 3};
  ASSERT_EQ(queue.activate(), IntakeResult::kAccepted);
  ASSERT_EQ(queue.try_push(metadata(), bytes), IntakeResult::kAccepted);

  queue.deactivate();
  EXPECT_EQ(queue.try_push(metadata(), bytes), IntakeResult::kInactive);
  EXPECT_EQ(queue.item_count(), 1U);

  queue.clear();
  EXPECT_EQ(queue.item_count(), 0U);
  EXPECT_EQ(queue.byte_count(), 0U);
}

TEST(IntakeQueue, ResultNamesAreStableAndTyped) {
  EXPECT_STREQ(intake_result_name(IntakeResult::kAccepted), "accepted");
  EXPECT_STREQ(intake_result_name(IntakeResult::kInactive), "inactive");
  EXPECT_STREQ(intake_result_name(IntakeResult::kQueueFull), "queue_full");
  EXPECT_STREQ(intake_result_name(IntakeResult::kOversize), "oversize");
  EXPECT_STREQ(intake_result_name(IntakeResult::kInvalidClockUncertainty),
               "invalid_clock_uncertainty");
  EXPECT_STREQ(intake_result_name(IntakeResult::kInvalidQueueConfiguration),
               "invalid_queue_configuration");
  EXPECT_STREQ(intake_result_name(IntakeResult::kInvalidSourceConfiguration),
               "invalid_source_configuration");
}

}  // namespace
}  // namespace engram_ros
