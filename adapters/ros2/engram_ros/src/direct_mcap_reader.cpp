#include "engram_ros/direct_mcap_reader.hpp"

#include <exception>
#include <limits>
#include <memory>
#include <new>
#include <rosbag2_cpp/converter_options.hpp>
#include <rosbag2_cpp/reader.hpp>
#include <rosbag2_storage/serialized_bag_message.hpp>
#include <rosbag2_storage/storage_options.hpp>
#include <rosbag2_storage/topic_metadata.hpp>
#include <span>
#include <stdexcept>
#include <utility>
#include <variant>
#include <vector>

namespace engram_ros {

class DirectMcapReader::Implementation final {
 public:
  Implementation(RosBindingHandle configured_binding,
                 const std::size_t configured_maximum_serialized_bytes)
      : binding(std::move(configured_binding)),
        maximum_serialized_bytes(configured_maximum_serialized_bytes) {}

  rosbag2_cpp::Reader reader;
  RosBindingHandle binding;
  std::size_t maximum_serialized_bytes;
  std::uint16_t storage_topic_id{0};
  std::uint64_t reader_record_index{0};
  std::optional<DirectMcapStatus> terminal_status;
};

const char* direct_mcap_status_name(const DirectMcapStatus status) noexcept {
  switch (status) {
    case DirectMcapStatus::kReady:
      return "ready";
    case DirectMcapStatus::kInput:
      return "input";
    case DirectMcapStatus::kStorageExhaustedUnverified:
      return "storage_exhausted_unverified";
    case DirectMcapStatus::kNotOpen:
      return "not_open";
    case DirectMcapStatus::kInvalidConfiguration:
      return "invalid_configuration";
    case DirectMcapStatus::kOpenFailed:
      return "open_failed";
    case DirectMcapStatus::kTopicNotFound:
      return "topic_not_found";
    case DirectMcapStatus::kAmbiguousTopic:
      return "ambiguous_topic";
    case DirectMcapStatus::kInterfaceTypeMismatch:
      return "interface_type_mismatch";
    case DirectMcapStatus::kSerializationFormatMismatch:
      return "serialization_format_mismatch";
    case DirectMcapStatus::kTypeDescriptionHashMismatch:
      return "type_description_hash_mismatch";
    case DirectMcapStatus::kOversize:
      return "oversize";
    case DirectMcapStatus::kAllocationFailure:
      return "allocation_failure";
    case DirectMcapStatus::kReadFailed:
      return "read_failed";
  }
  return "read_failed";
}

DirectMcapReader::DirectMcapReader() noexcept = default;
DirectMcapReader::~DirectMcapReader() = default;
DirectMcapReader::DirectMcapReader(DirectMcapReader&&) noexcept = default;
DirectMcapReader& DirectMcapReader::operator=(DirectMcapReader&&) noexcept = default;

DirectMcapStatus DirectMcapReader::open(const std::string& uri, RosBindingHandle binding,
                                        const std::size_t maximum_serialized_bytes) noexcept {
  implementation_.reset();
  if (uri.empty() || binding == nullptr || maximum_serialized_bytes == 0) {
    return DirectMcapStatus::kInvalidConfiguration;
  }

  try {
    auto candidate = std::make_unique<Implementation>(std::move(binding), maximum_serialized_bytes);
    candidate->reader.open({.uri = uri, .storage_id = "mcap"},
                           {.input_serialization_format = "", .output_serialization_format = ""});

    const auto topics = candidate->reader.get_all_topics_and_types();
    const rosbag2_storage::TopicMetadata* match = nullptr;
    for (const auto& topic : topics) {
      if (topic.name != candidate->binding->resolved_topic()) {
        continue;
      }
      if (match != nullptr) {
        return DirectMcapStatus::kAmbiguousTopic;
      }
      match = &topic;
    }
    if (match == nullptr) {
      return DirectMcapStatus::kTopicNotFound;
    }
    if (match->type != candidate->binding->interface_type()) {
      return DirectMcapStatus::kInterfaceTypeMismatch;
    }
    if (match->serialization_format != candidate->binding->serialization_format()) {
      return DirectMcapStatus::kSerializationFormatMismatch;
    }
    if (match->type_description_hash != candidate->binding->type_description_hash()) {
      return DirectMcapStatus::kTypeDescriptionHashMismatch;
    }

    candidate->storage_topic_id = match->id;
    implementation_ = std::move(candidate);
    return DirectMcapStatus::kReady;
  } catch (const std::bad_alloc&) {
    return DirectMcapStatus::kAllocationFailure;
  } catch (const std::exception&) {
    return DirectMcapStatus::kOpenFailed;
  }
}

DirectMcapReadResult DirectMcapReader::read_next() noexcept {
  if (implementation_ == nullptr) {
    return {.status = DirectMcapStatus::kNotOpen, .input = std::nullopt};
  }
  if (implementation_->terminal_status.has_value()) {
    return {.status = *implementation_->terminal_status, .input = std::nullopt};
  }

  const auto terminal = [this](const DirectMcapStatus status) noexcept {
    implementation_->terminal_status = status;
    return DirectMcapReadResult{.status = status, .input = std::nullopt};
  };

  try {
    for (;;) {
      if (!implementation_->reader.has_next()) {
        return terminal(DirectMcapStatus::kStorageExhaustedUnverified);
      }
      const auto message = implementation_->reader.read_next();
      if (message == nullptr || message->serialized_data == nullptr) {
        return terminal(DirectMcapStatus::kReadFailed);
      }
      if (message->topic_name != implementation_->binding->resolved_topic()) {
        continue;
      }
      const auto& bytes = *message->serialized_data;
      if (bytes.buffer_length != 0 && bytes.buffer == nullptr) {
        return terminal(DirectMcapStatus::kReadFailed);
      }
      if (implementation_->reader_record_index == std::numeric_limits<std::uint64_t>::max()) {
        return terminal(DirectMcapStatus::kReadFailed);
      }

      DirectMcapProvenance provenance{
          .storage_topic_id = implementation_->storage_topic_id,
          .reader_record_index = implementation_->reader_record_index++,
          .publish_timestamp_ns = message->send_timestamp,
          .log_timestamp_ns = message->recv_timestamp,
          .message_sequence = std::nullopt,
      };
      if (message->sequence_number != 0) {
        provenance.message_sequence = message->sequence_number;
      }

      const auto exact_bytes = std::span<const std::uint8_t>(bytes.buffer, bytes.buffer_length);
      auto captured = capture_ros_input(implementation_->binding, std::move(provenance),
                                        exact_bytes, implementation_->maximum_serialized_bytes);
      if (auto* input = std::get_if<CapturedRosInput>(&captured); input != nullptr) {
        return {.status = DirectMcapStatus::kInput, .input = std::move(*input)};
      }
      switch (std::get<CaptureError>(captured)) {
        case CaptureError::kOversize:
          return terminal(DirectMcapStatus::kOversize);
        case CaptureError::kAllocationFailure:
          return terminal(DirectMcapStatus::kAllocationFailure);
        case CaptureError::kInvalidBinding:
        case CaptureError::kInvalidCaptureLimit:
          return terminal(DirectMcapStatus::kInvalidConfiguration);
      }
    }
  } catch (const std::bad_alloc&) {
    return terminal(DirectMcapStatus::kAllocationFailure);
  } catch (const std::length_error&) {
    return terminal(DirectMcapStatus::kOversize);
  } catch (const std::exception&) {
    return terminal(DirectMcapStatus::kReadFailed);
  }
}

}  // namespace engram_ros
