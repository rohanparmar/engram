#include "engram_ros/captured_input.hpp"

#include <algorithm>
#include <new>
#include <stdexcept>
#include <utility>

namespace engram_ros {

const char* capture_error_name(const CaptureError error) noexcept {
  switch (error) {
    case CaptureError::kInvalidBinding:
      return "invalid_binding";
    case CaptureError::kInvalidCaptureLimit:
      return "invalid_capture_limit";
    case CaptureError::kOversize:
      return "oversize";
    case CaptureError::kAllocationFailure:
      return "allocation_failure";
  }
  return "invalid_binding";
}

FrozenRosBinding::FrozenRosBinding(ConfiguredRosBinding configuration) noexcept
    : configuration_(std::move(configuration)) {}

const std::string& FrozenRosBinding::resolved_topic() const noexcept {
  return configuration_.resolved_topic;
}

const std::string& FrozenRosBinding::interface_type() const noexcept {
  return configuration_.interface_type;
}

const std::string& FrozenRosBinding::serialization_format() const noexcept {
  return configuration_.serialization_format;
}

const std::string& FrozenRosBinding::type_description_hash() const noexcept {
  return configuration_.type_description_hash;
}

const std::string& FrozenRosBinding::source_binding_id() const noexcept {
  return configuration_.source_binding_id;
}

FreezeBindingResult freeze_ros_binding(ConfiguredRosBinding configuration) noexcept {
  if (configuration.resolved_topic.empty() || configuration.interface_type.empty() ||
      configuration.serialization_format.empty() || configuration.source_binding_id.empty()) {
    return CaptureError::kInvalidBinding;
  }
  try {
    return RosBindingHandle(new FrozenRosBinding(std::move(configuration)));
  } catch (const std::bad_alloc&) {
    return CaptureError::kAllocationFailure;
  } catch (const std::length_error&) {
    return CaptureError::kOversize;
  }
}

CapturedRosInput::CapturedRosInput(RosBindingHandle binding, std::vector<std::uint8_t> exact_bytes,
                                   RosTransportProvenance provenance) noexcept
    : binding_(std::move(binding)),
      exact_bytes_(std::move(exact_bytes)),
      provenance_(std::move(provenance)) {}

CapturedRosInput::CapturedRosInput(CapturedRosInput&& other) noexcept
    : binding_(other.binding_),
      exact_bytes_(std::move(other.exact_bytes_)),
      provenance_(std::move(other.provenance_)) {}

CapturedRosInput& CapturedRosInput::operator=(CapturedRosInput&& other) noexcept {
  if (this != &other) {
    binding_ = other.binding_;
    exact_bytes_ = std::move(other.exact_bytes_);
    provenance_ = std::move(other.provenance_);
  }
  return *this;
}

const FrozenRosBinding& CapturedRosInput::binding() const noexcept { return *binding_; }

std::span<const std::uint8_t> CapturedRosInput::exact_bytes() const noexcept {
  return exact_bytes_;
}

std::size_t CapturedRosInput::byte_size() const noexcept { return exact_bytes_.size(); }

const RosTransportProvenance& CapturedRosInput::provenance() const noexcept { return provenance_; }

CaptureResult capture_ros_input(RosBindingHandle binding, RosTransportProvenance provenance,
                                const std::span<const std::uint8_t> exact_bytes,
                                const std::size_t maximum_serialized_bytes) noexcept {
  if (binding == nullptr) {
    return CaptureError::kInvalidBinding;
  }
  if (maximum_serialized_bytes == 0) {
    return CaptureError::kInvalidCaptureLimit;
  }
  if (exact_bytes.size() > maximum_serialized_bytes) {
    return CaptureError::kOversize;
  }
  try {
    return CapturedRosInput(std::move(binding), {exact_bytes.begin(), exact_bytes.end()},
                            std::move(provenance));
  } catch (const std::bad_alloc&) {
    return CaptureError::kAllocationFailure;
  }
}

bool same_captured_content(const CapturedRosInput& left, const CapturedRosInput& right) noexcept {
  const auto& left_binding = left.binding();
  const auto& right_binding = right.binding();
  return left_binding.resolved_topic() == right_binding.resolved_topic() &&
         left_binding.interface_type() == right_binding.interface_type() &&
         left_binding.serialization_format() == right_binding.serialization_format() &&
         left_binding.type_description_hash() == right_binding.type_description_hash() &&
         left_binding.source_binding_id() == right_binding.source_binding_id() &&
         left.byte_size() == right.byte_size() &&
         std::ranges::equal(left.exact_bytes(), right.exact_bytes());
}

}  // namespace engram_ros
