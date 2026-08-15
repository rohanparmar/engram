#include <gtest/gtest.h>
#include <unistd.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <filesystem>
#include <memory>
#include <rclcpp/serialization.hpp>
#include <rclcpp/serialized_message.hpp>
#include <rosbag2_cpp/writer.hpp>
#include <rosbag2_storage/storage_options.hpp>
#include <std_msgs/msg/string.hpp>
#include <string>
#include <system_error>
#include <variant>
#include <vector>

#include "engram_ros/direct_mcap_reader.hpp"

namespace engram_ros {
namespace {

std::string unique_bag_uri() {
  static std::atomic<std::uint64_t> sequence{0};
  static const auto process_nonce = std::chrono::steady_clock::now().time_since_epoch().count();
  return (std::filesystem::temp_directory_path() /
          ("engram-ros-direct-mcap-" + std::to_string(getpid()) + "-" +
           std::to_string(process_nonce) + "-" + std::to_string(sequence.fetch_add(1))))
      .string();
}

std::vector<std::uint8_t> serialize(const std::string& value) {
  std_msgs::msg::String message;
  message.data = value;
  rclcpp::Serialization<std_msgs::msg::String> serializer;
  rclcpp::SerializedMessage serialized;
  serializer.serialize_message(&message, &serialized);
  const auto& raw = serialized.get_rcl_serialized_message();
  return {raw.buffer, raw.buffer + raw.buffer_length};
}

void write_message(rosbag2_cpp::Writer& writer, const std::string& topic, const std::string& value,
                   const std::int64_t receive_timestamp_ns, const std::int64_t publish_timestamp_ns,
                   const std::uint32_t sequence) {
  std_msgs::msg::String message;
  message.data = value;
  auto serialized = std::make_shared<rclcpp::SerializedMessage>();
  rclcpp::Serialization<std_msgs::msg::String> serializer;
  serializer.serialize_message(&message, serialized.get());
  writer.write(serialized, topic, "std_msgs/msg/String", receive_timestamp_ns, publish_timestamp_ns,
               sequence);
}

struct BagFixture {
  BagFixture(std::string configured_uri, std::vector<std::uint8_t> configured_expected_bytes)
      : uri(std::move(configured_uri)), expected_bytes(std::move(configured_expected_bytes)) {}

  BagFixture(const BagFixture&) = delete;
  BagFixture& operator=(const BagFixture&) = delete;
  BagFixture(BagFixture&& other) noexcept
      : uri(std::move(other.uri)), expected_bytes(std::move(other.expected_bytes)) {
    other.uri.clear();
  }
  BagFixture& operator=(BagFixture&&) = delete;

  ~BagFixture() {
    if (!uri.empty()) {
      std::error_code ignored;
      std::filesystem::remove_all(uri, ignored);
    }
  }

  std::string uri;
  std::vector<std::uint8_t> expected_bytes;
};

BagFixture write_fixture(const std::string& target_topic = "/camera/frames") {
  BagFixture fixture(unique_bag_uri(), serialize("target"));
  rosbag2_cpp::Writer writer;
  writer.open({.uri = fixture.uri, .storage_id = "mcap"});
  write_message(writer, "/ignored", "ignored", 100, 90, 1);
  write_message(writer, target_topic, "target", 456, 123, 7);
  writer.close();
  return fixture;
}

RosBindingHandle binding(const std::string& topic = "/camera/frames",
                         const std::string& type = "std_msgs/msg/String",
                         const std::string& serialization_format = "cdr",
                         const std::string& type_description_hash = "") {
  return std::get<RosBindingHandle>(
      freeze_ros_binding({.resolved_topic = topic,
                          .interface_type = type,
                          .serialization_format = serialization_format,
                          .type_description_hash = type_description_hash,
                          .source_binding_id = "front-camera-binding"}));
}

TEST(DirectMcapReader, StreamsOnlyTheExactConfiguredTopicIntoTheSharedCaptureSeam) {
  const auto fixture = write_fixture();
  const auto configured_binding = binding();
  DirectMcapReader reader;

  ASSERT_EQ(reader.open(fixture.uri, configured_binding, 4096), DirectMcapStatus::kReady);
  auto read = reader.read_next();
  ASSERT_EQ(read.status, DirectMcapStatus::kInput);
  ASSERT_TRUE(read.input.has_value());
  EXPECT_TRUE(std::ranges::equal(read.input->exact_bytes(), fixture.expected_bytes));
  EXPECT_EQ(read.input->binding().resolved_topic(), "/camera/frames");
  const auto* recorded = std::get_if<DirectMcapProvenance>(&read.input->provenance());
  ASSERT_NE(recorded, nullptr);
  EXPECT_EQ(recorded->reader_record_index, 0U);
  EXPECT_EQ(recorded->publish_timestamp_ns, 123);
  EXPECT_EQ(recorded->log_timestamp_ns, 456);
  // The Lyrical public rosbag2 reader surfaces zero for this writer-produced
  // fixture even though the writer was passed sequence 7. Keep absence explicit.
  EXPECT_FALSE(recorded->message_sequence.has_value());

  auto live =
      capture_ros_input(configured_binding, LiveDdsProvenance{}, fixture.expected_bytes, 4096);
  ASSERT_TRUE(std::holds_alternative<CapturedRosInput>(live));
  EXPECT_TRUE(same_captured_content(std::get<CapturedRosInput>(live), *read.input));

  const auto end = reader.read_next();
  EXPECT_EQ(end.status, DirectMcapStatus::kStorageExhaustedUnverified);
  EXPECT_FALSE(end.input.has_value());
  EXPECT_EQ(reader.read_next().status, DirectMcapStatus::kStorageExhaustedUnverified);
}

TEST(DirectMcapReader, FailsClosedOnMissingOrMismatchedTopicMetadata) {
  const auto fixture = write_fixture();

  DirectMcapReader missing;
  EXPECT_EQ(missing.open(fixture.uri, binding("/missing"), 4096), DirectMcapStatus::kTopicNotFound);

  DirectMcapReader type_mismatch;
  EXPECT_EQ(type_mismatch.open(fixture.uri, binding("/camera/frames", "std_msgs/msg/Int32"), 4096),
            DirectMcapStatus::kInterfaceTypeMismatch);

  DirectMcapReader serialization_mismatch;
  EXPECT_EQ(serialization_mismatch.open(
                fixture.uri, binding("/camera/frames", "std_msgs/msg/String", "xcdr2"), 4096),
            DirectMcapStatus::kSerializationFormatMismatch);

  DirectMcapReader hash_mismatch;
  EXPECT_EQ(hash_mismatch.open(
                fixture.uri,
                binding("/camera/frames", "std_msgs/msg/String", "cdr", "RIHS01_expected"), 4096),
            DirectMcapStatus::kTypeDescriptionHashMismatch);
}

TEST(DirectMcapReader, EnforcesTheCaptureBoundBeforeReturningBytes) {
  const auto fixture = write_fixture();
  DirectMcapReader reader;
  ASSERT_EQ(reader.open(fixture.uri, binding(), 1), DirectMcapStatus::kReady);

  const auto read = reader.read_next();
  EXPECT_EQ(read.status, DirectMcapStatus::kOversize);
  EXPECT_FALSE(read.input.has_value());
  EXPECT_STREQ(direct_mcap_status_name(read.status), "oversize");
  EXPECT_EQ(reader.read_next().status, DirectMcapStatus::kOversize);
}

TEST(DirectMcapReader, ReadsAnExactServiceEventShapedTopicWithoutCategoryFiltering) {
  const std::string topic = "/camera/_service_event";
  const auto fixture = write_fixture(topic);
  DirectMcapReader reader;
  ASSERT_EQ(reader.open(fixture.uri, binding(topic), 4096), DirectMcapStatus::kReady);

  const auto read = reader.read_next();
  ASSERT_EQ(read.status, DirectMcapStatus::kInput);
  ASSERT_TRUE(read.input.has_value());
  EXPECT_TRUE(std::ranges::equal(read.input->exact_bytes(), fixture.expected_bytes));
}

}  // namespace
}  // namespace engram_ros
