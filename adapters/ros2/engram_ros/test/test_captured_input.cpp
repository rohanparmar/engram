#include <gtest/gtest.h>

#include <algorithm>
#include <array>
#include <cstdint>
#include <memory>
#include <span>
#include <string>
#include <variant>
#include <vector>

#include "engram_ros/captured_input.hpp"

namespace engram_ros {
namespace {

ConfiguredRosBinding binding() {
  return {
      .resolved_topic = "/camera/frames",
      .interface_type = "std_msgs/msg/String",
      .serialization_format = "cdr",
      .type_description_hash = "",
      .source_binding_id = "front-camera-binding",
  };
}

TEST(CapturedInput, FreezesBindingAndPreservesExactBytesWithoutBlendingProvenance) {
  auto frozen = freeze_ros_binding(binding());
  ASSERT_TRUE(std::holds_alternative<RosBindingHandle>(frozen));
  const auto handle = std::get<RosBindingHandle>(std::move(frozen));
  const std::array<std::uint8_t, 4> bytes{0, 1, 2, 255};

  LiveDdsProvenance live;
  live.source_timestamp_ns = 123;
  live.received_timestamp_ns = 456;
  live.publication_sequence = 7;
  live.publisher_gid.fill(0x2a);
  auto live_input = capture_ros_input(handle, live, bytes, 4);

  DirectMcapProvenance recorded{
      .storage_topic_id = 17,
      .reader_record_index = 2,
      .publish_timestamp_ns = 123,
      .log_timestamp_ns = 456,
      .message_sequence = 7,
  };
  auto recorded_input = capture_ros_input(handle, recorded, bytes, 4);

  ASSERT_TRUE(std::holds_alternative<CapturedRosInput>(live_input));
  ASSERT_TRUE(std::holds_alternative<CapturedRosInput>(recorded_input));
  const auto& live_value = std::get<CapturedRosInput>(live_input);
  const auto& recorded_value = std::get<CapturedRosInput>(recorded_input);
  EXPECT_TRUE(std::ranges::equal(live_value.exact_bytes(), bytes));
  EXPECT_TRUE(std::ranges::equal(recorded_value.exact_bytes(), bytes));
  EXPECT_TRUE(same_captured_content(live_value, recorded_value));
  EXPECT_TRUE(std::holds_alternative<LiveDdsProvenance>(live_value.provenance()));
  EXPECT_TRUE(std::holds_alternative<DirectMcapProvenance>(recorded_value.provenance()));
  EXPECT_EQ(live_value.binding().source_binding_id(), "front-camera-binding");
}

TEST(CapturedInput, RejectsInvalidBindingAndOversizePayloadWithStableCodes) {
  auto invalid = binding();
  invalid.source_binding_id.clear();
  const auto rejected_binding = freeze_ros_binding(std::move(invalid));
  ASSERT_TRUE(std::holds_alternative<CaptureError>(rejected_binding));
  EXPECT_EQ(std::get<CaptureError>(rejected_binding), CaptureError::kInvalidBinding);
  EXPECT_STREQ(capture_error_name(CaptureError::kInvalidBinding), "invalid_binding");

  auto frozen = freeze_ros_binding(binding());
  ASSERT_TRUE(std::holds_alternative<RosBindingHandle>(frozen));
  const auto handle = std::get<RosBindingHandle>(std::move(frozen));
  const std::array<std::uint8_t, 2> bytes{1, 2};
  const auto oversized = capture_ros_input(handle, LiveDdsProvenance{}, bytes, 1);
  ASSERT_TRUE(std::holds_alternative<CaptureError>(oversized));
  EXPECT_EQ(std::get<CaptureError>(oversized), CaptureError::kOversize);
  EXPECT_STREQ(capture_error_name(CaptureError::kOversize), "oversize");
}

TEST(CapturedInput, SharedContentComparisonIncludesFrozenBindingFactsAndExactBytes) {
  auto first_frozen = freeze_ros_binding(binding());
  auto other_binding = binding();
  other_binding.resolved_topic = "/camera/other";
  auto second_frozen = freeze_ros_binding(std::move(other_binding));
  ASSERT_TRUE(std::holds_alternative<RosBindingHandle>(first_frozen));
  ASSERT_TRUE(std::holds_alternative<RosBindingHandle>(second_frozen));

  const std::array<std::uint8_t, 1> one{1};
  const std::array<std::uint8_t, 1> two{2};
  auto first = capture_ros_input(std::get<RosBindingHandle>(std::move(first_frozen)),
                                 LiveDdsProvenance{}, one, 1);
  auto second = capture_ros_input(std::get<RosBindingHandle>(std::move(second_frozen)),
                                  DirectMcapProvenance{}, one, 1);
  auto third_binding = freeze_ros_binding(binding());
  auto third = capture_ros_input(std::get<RosBindingHandle>(std::move(third_binding)),
                                 DirectMcapProvenance{}, two, 1);

  ASSERT_TRUE(std::holds_alternative<CapturedRosInput>(first));
  ASSERT_TRUE(std::holds_alternative<CapturedRosInput>(second));
  ASSERT_TRUE(std::holds_alternative<CapturedRosInput>(third));
  EXPECT_FALSE(
      same_captured_content(std::get<CapturedRosInput>(first), std::get<CapturedRosInput>(second)));
  EXPECT_FALSE(
      same_captured_content(std::get<CapturedRosInput>(first), std::get<CapturedRosInput>(third)));
}

TEST(CapturedInput, MovePreservesTheNonNullBindingInvariantForBothObjects) {
  auto frozen = freeze_ros_binding(binding());
  ASSERT_TRUE(std::holds_alternative<RosBindingHandle>(frozen));
  const std::array<std::uint8_t, 1> bytes{1};
  auto captured = capture_ros_input(std::get<RosBindingHandle>(std::move(frozen)),
                                    LiveDdsProvenance{}, bytes, 1);
  ASSERT_TRUE(std::holds_alternative<CapturedRosInput>(captured));

  auto source = std::get<CapturedRosInput>(std::move(captured));
  auto destination = std::move(source);

  EXPECT_EQ(destination.binding().resolved_topic(), "/camera/frames");
  EXPECT_EQ(source.binding().resolved_topic(), "/camera/frames");
}

}  // namespace
}  // namespace engram_ros
