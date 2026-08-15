#include <gtest/gtest.h>

#include <algorithm>
#include <array>
#include <cstdint>
#include <memory>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "engram_ros/intake_queue.hpp"

namespace engram_ros {
namespace {

RosBindingHandle binding() {
  return std::get<RosBindingHandle>(
      freeze_ros_binding({.resolved_topic = "/camera/frames",
                          .interface_type = "std_msgs/msg/String",
                          .serialization_format = "cdr",
                          .type_description_hash = "",
                          .source_binding_id = "front-camera-binding"}));
}

LiveDdsProvenance provenance() {
  LiveDdsProvenance value;
  value.source_timestamp_ns = 123;
  value.received_timestamp_ns = 456;
  value.configured_clock_uncertainty_ms = 7;
  value.publication_sequence = 9;
  value.reception_sequence = 10;
  value.publisher_gid.fill(0x2a);
  return value;
}

TEST(IntakeQueue, RejectsMissingSharedSourceBindingMetadata) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 16, .max_message_bytes = 8});
  ASSERT_EQ(queue.activate(), IntakeResult::kAccepted);

  EXPECT_EQ(queue.try_push(nullptr, LiveDdsProvenance{}, std::array<std::uint8_t, 1>{1}),
            IntakeResult::kInvalidSourceConfiguration);
}

TEST(IntakeQueue, RejectsWhileInactiveWithoutRetainingPayload) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 16, .max_message_bytes = 8});
  const std::array<std::uint8_t, 3> bytes{1, 2, 3};

  EXPECT_EQ(queue.try_push(binding(), provenance(), bytes), IntakeResult::kInactive);
  EXPECT_EQ(queue.item_count(), 0U);
  EXPECT_EQ(queue.byte_count(), 0U);
}

TEST(IntakeQueue, OwnsAcceptedBytesAndSharesImmutableSourceBindingMetadata) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 16, .max_message_bytes = 8});
  std::vector<std::uint8_t> bytes{1, 2, 3};
  const auto expected_binding = binding();
  ASSERT_EQ(queue.activate(), IntakeResult::kAccepted);

  ASSERT_EQ(queue.try_push(expected_binding, provenance(), bytes), IntakeResult::kAccepted);
  bytes[0] = 99;

  auto item = queue.try_pop();
  ASSERT_TRUE(item.has_value());
  EXPECT_TRUE(std::ranges::equal(item->exact_bytes(), std::array<std::uint8_t, 3>{1, 2, 3}));
  EXPECT_EQ(&item->binding(), expected_binding.get());
  EXPECT_EQ(item->binding().resolved_topic(), "/camera/frames");
  EXPECT_EQ(item->binding().interface_type(), "std_msgs/msg/String");
  EXPECT_EQ(item->binding().source_binding_id(), "front-camera-binding");
  const auto* live = std::get_if<LiveDdsProvenance>(&item->provenance());
  ASSERT_NE(live, nullptr);
  EXPECT_EQ(live->source_timestamp_ns, 123);
  EXPECT_EQ(live->received_timestamp_ns, 456);
  EXPECT_EQ(live->configured_clock_uncertainty_ms, 7U);
}

TEST(IntakeQueue, ReportsOversizeBeforeCapacity) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 8, .max_message_bytes = 3});
  ASSERT_EQ(queue.activate(), IntakeResult::kAccepted);

  EXPECT_EQ(queue.try_push(binding(), provenance(), std::array<std::uint8_t, 4>{1, 2, 3, 4}),
            IntakeResult::kOversize);
  EXPECT_EQ(queue.item_count(), 0U);
}

TEST(IntakeQueue, EnforcesItemAndByteBounds) {
  const std::array<std::uint8_t, 3> bytes{1, 2, 3};
  BoundedIntakeQueue item_bounded({.max_items = 1, .max_bytes = 8, .max_message_bytes = 8});
  ASSERT_EQ(item_bounded.activate(), IntakeResult::kAccepted);
  ASSERT_EQ(item_bounded.try_push(binding(), provenance(), bytes), IntakeResult::kAccepted);
  EXPECT_EQ(item_bounded.try_push(binding(), provenance(), bytes), IntakeResult::kQueueFull);

  BoundedIntakeQueue byte_bounded({.max_items = 3, .max_bytes = 5, .max_message_bytes = 5});
  ASSERT_EQ(byte_bounded.activate(), IntakeResult::kAccepted);
  ASSERT_EQ(byte_bounded.try_push(binding(), provenance(), bytes), IntakeResult::kAccepted);
  EXPECT_EQ(byte_bounded.try_push(binding(), provenance(), bytes), IntakeResult::kQueueFull);
}

TEST(IntakeQueue, DeactivateClosesAdmissionAndClearReleasesAcceptedItems) {
  BoundedIntakeQueue queue({.max_items = 2, .max_bytes = 16, .max_message_bytes = 8});
  const std::array<std::uint8_t, 3> bytes{1, 2, 3};
  ASSERT_EQ(queue.activate(), IntakeResult::kAccepted);
  ASSERT_EQ(queue.try_push(binding(), provenance(), bytes), IntakeResult::kAccepted);

  queue.deactivate();
  EXPECT_EQ(queue.try_push(binding(), provenance(), bytes), IntakeResult::kInactive);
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
