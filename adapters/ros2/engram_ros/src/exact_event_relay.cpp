#include "engram_ros/exact_event_relay.hpp"

#include <openssl/evp.h>

#include <algorithm>
#include <array>
#include <limits>
#include <memory>
#include <new>
#include <utility>

namespace engram_ros {
namespace {

constexpr char kExactEventWireType[] = "engram_ros/msg/ExactEventWire";
constexpr char kCdrSerializationFormat[] = "cdr";
constexpr char kEventBatchHashDomain[] = "engram.append-events.batch-hash/draft-v1\0";
constexpr std::size_t kMaximumCausalParentIds = 256;
constexpr std::size_t kMaximumEvidenceReferences = 256;
constexpr std::size_t kMaximumMetadataNodes = 4'096;
constexpr std::size_t kMaximumMetadataNestingDepth = 32;
constexpr std::size_t kMaximumUnknownGroupDepth = 32;
constexpr std::uint8_t kPlainCdrBigEndian = 0;
constexpr std::uint8_t kPlainCdrLittleEndian = 1;
constexpr std::uint8_t kCdrPaddingMask = 0x03U;

using DigestContext = std::unique_ptr<EVP_MD_CTX, decltype(&EVP_MD_CTX_free)>;

enum class EventPreflightResult : std::uint8_t {
  kAccepted,
  kMalformed,
  kResourceLimit,
  kInvalidIdentity,
};

struct EventIdentity {
  std::array<std::uint8_t, 16> event_id{};
  std::array<std::uint8_t, 16> tenant_id{};
  std::array<std::uint8_t, 16> site_id{};
  std::array<std::uint8_t, 16> source_actor_id{};
  std::array<std::uint8_t, 16> robot_id{};
  std::array<std::uint8_t, 16> robot_boot_id{};
  std::array<std::uint8_t, 16> trace_id{};
  std::uint64_t source_sequence{0};
  std::uint8_t fields_seen{0};
};

bool valid_uuid_v7(const std::array<std::uint8_t, 16>& value) noexcept {
  return (value[6] & 0xf0U) == 0x70U && (value[8] & 0xc0U) == 0x80U;
}

bool valid_event_identity(const EventIdentity& identity) noexcept {
  return valid_uuid_v7(identity.event_id) && valid_uuid_v7(identity.tenant_id) &&
         valid_uuid_v7(identity.site_id) && valid_uuid_v7(identity.source_actor_id) &&
         valid_uuid_v7(identity.robot_id) && valid_uuid_v7(identity.robot_boot_id) &&
         std::ranges::any_of(identity.trace_id, [](const std::uint8_t byte) { return byte != 0; });
}

class WireCursor final {
 public:
  explicit WireCursor(const std::span<const std::uint8_t> wire) noexcept : remaining_(wire) {}

  [[nodiscard]] bool empty() const noexcept { return remaining_.empty(); }
  [[nodiscard]] EventPreflightResult result() const noexcept { return result_; }

  bool read_key(std::uint32_t& field_number, std::uint8_t& wire_type) noexcept {
    std::uint64_t key = 0;
    if (!read_varint(key) || (key >> 3U) > std::numeric_limits<std::uint32_t>::max()) {
      return false;
    }
    field_number = static_cast<std::uint32_t>(key >> 3U);
    wire_type = static_cast<std::uint8_t>(key & 0x07U);
    if (field_number == 0) {
      result_ = EventPreflightResult::kMalformed;
      return false;
    }
    return true;
  }

  bool take_length_delimited(std::span<const std::uint8_t>& value) noexcept {
    std::uint64_t length = 0;
    if (!read_varint(length) || length > remaining_.size()) {
      result_ = EventPreflightResult::kMalformed;
      return false;
    }
    value = remaining_.first(static_cast<std::size_t>(length));
    remaining_ = remaining_.subspan(static_cast<std::size_t>(length));
    return true;
  }

  bool take_varint(std::uint64_t& value) noexcept { return read_varint(value); }

  bool skip_field(const std::uint32_t field_number, const std::uint8_t wire_type,
                  const std::size_t group_depth = 0) noexcept {
    switch (wire_type) {
      case 0: {
        std::uint64_t ignored = 0;
        return read_varint(ignored);
      }
      case 1:
        return take(8);
      case 2: {
        std::span<const std::uint8_t> ignored;
        return take_length_delimited(ignored);
      }
      case 3: {
        if (group_depth >= kMaximumUnknownGroupDepth) {
          result_ = EventPreflightResult::kResourceLimit;
          return false;
        }
        while (!empty()) {
          std::uint32_t nested_field = 0;
          std::uint8_t nested_type = 0;
          if (!read_key(nested_field, nested_type)) {
            return false;
          }
          if (nested_type == 4) {
            if (nested_field != field_number) {
              result_ = EventPreflightResult::kMalformed;
              return false;
            }
            return true;
          }
          if (!skip_field(nested_field, nested_type, group_depth + 1)) {
            return false;
          }
        }
        result_ = EventPreflightResult::kMalformed;
        return false;
      }
      case 4:
        result_ = EventPreflightResult::kMalformed;
        return false;
      case 5:
        return take(4);
      default:
        result_ = EventPreflightResult::kMalformed;
        return false;
    }
  }

 private:
  bool read_varint(std::uint64_t& value) noexcept {
    value = 0;
    for (std::size_t index = 0; index < 10; ++index) {
      if (remaining_.empty()) {
        result_ = EventPreflightResult::kMalformed;
        return false;
      }
      const auto byte = remaining_.front();
      remaining_ = remaining_.subspan(1);
      if (index == 9 && byte > 1) {
        result_ = EventPreflightResult::kMalformed;
        return false;
      }
      value |= static_cast<std::uint64_t>(byte & 0x7fU) << (index * 7U);
      if (byte < 0x80U) {
        return true;
      }
    }
    result_ = EventPreflightResult::kMalformed;
    return false;
  }

  bool take(const std::size_t length) noexcept {
    if (length > remaining_.size()) {
      result_ = EventPreflightResult::kMalformed;
      return false;
    }
    remaining_ = remaining_.subspan(length);
    return true;
  }

  std::span<const std::uint8_t> remaining_;
  EventPreflightResult result_{EventPreflightResult::kAccepted};
};

struct MetadataBudget {
  std::size_t nodes{0};
};

EventPreflightResult scan_value(std::span<const std::uint8_t> wire, std::size_t depth,
                                MetadataBudget& budget) noexcept;

EventPreflightResult scan_struct(const std::span<const std::uint8_t> wire, const std::size_t depth,
                                 MetadataBudget& budget) noexcept;

EventPreflightResult scan_struct_entry(const std::span<const std::uint8_t> wire,
                                       const std::size_t depth, MetadataBudget& budget) noexcept {
  WireCursor cursor(wire);
  while (!cursor.empty()) {
    std::uint32_t field_number = 0;
    std::uint8_t wire_type = 0;
    if (!cursor.read_key(field_number, wire_type)) {
      return cursor.result();
    }
    if (field_number == 2 && wire_type == 2) {
      std::span<const std::uint8_t> value;
      if (!cursor.take_length_delimited(value)) {
        return cursor.result();
      }
      const auto result = scan_value(value, depth, budget);
      if (result != EventPreflightResult::kAccepted) {
        return result;
      }
    } else if (!cursor.skip_field(field_number, wire_type)) {
      return cursor.result();
    }
  }
  return EventPreflightResult::kAccepted;
}

EventPreflightResult scan_struct(const std::span<const std::uint8_t> wire, const std::size_t depth,
                                 MetadataBudget& budget) noexcept {
  if (depth > kMaximumMetadataNestingDepth) {
    return EventPreflightResult::kResourceLimit;
  }
  WireCursor cursor(wire);
  while (!cursor.empty()) {
    std::uint32_t field_number = 0;
    std::uint8_t wire_type = 0;
    if (!cursor.read_key(field_number, wire_type)) {
      return cursor.result();
    }
    if (field_number == 1 && wire_type == 2) {
      ++budget.nodes;
      if (budget.nodes > kMaximumMetadataNodes) {
        return EventPreflightResult::kResourceLimit;
      }
      std::span<const std::uint8_t> entry;
      if (!cursor.take_length_delimited(entry)) {
        return cursor.result();
      }
      const auto result = scan_struct_entry(entry, depth, budget);
      if (result != EventPreflightResult::kAccepted) {
        return result;
      }
    } else if (!cursor.skip_field(field_number, wire_type)) {
      return cursor.result();
    }
  }
  return EventPreflightResult::kAccepted;
}

EventPreflightResult scan_list(const std::span<const std::uint8_t> wire, const std::size_t depth,
                               MetadataBudget& budget) noexcept {
  if (depth > kMaximumMetadataNestingDepth) {
    return EventPreflightResult::kResourceLimit;
  }
  WireCursor cursor(wire);
  while (!cursor.empty()) {
    std::uint32_t field_number = 0;
    std::uint8_t wire_type = 0;
    if (!cursor.read_key(field_number, wire_type)) {
      return cursor.result();
    }
    if (field_number == 1 && wire_type == 2) {
      ++budget.nodes;
      if (budget.nodes > kMaximumMetadataNodes) {
        return EventPreflightResult::kResourceLimit;
      }
      std::span<const std::uint8_t> value;
      if (!cursor.take_length_delimited(value)) {
        return cursor.result();
      }
      const auto result = scan_value(value, depth, budget);
      if (result != EventPreflightResult::kAccepted) {
        return result;
      }
    } else if (!cursor.skip_field(field_number, wire_type)) {
      return cursor.result();
    }
  }
  return EventPreflightResult::kAccepted;
}

EventPreflightResult scan_value(const std::span<const std::uint8_t> wire, const std::size_t depth,
                                MetadataBudget& budget) noexcept {
  WireCursor cursor(wire);
  while (!cursor.empty()) {
    std::uint32_t field_number = 0;
    std::uint8_t wire_type = 0;
    if (!cursor.read_key(field_number, wire_type)) {
      return cursor.result();
    }
    if ((field_number == 5 || field_number == 6) && wire_type == 2) {
      std::span<const std::uint8_t> nested;
      if (!cursor.take_length_delimited(nested)) {
        return cursor.result();
      }
      const auto result = field_number == 5 ? scan_struct(nested, depth + 1, budget)
                                            : scan_list(nested, depth + 1, budget);
      if (result != EventPreflightResult::kAccepted) {
        return result;
      }
    } else if (!cursor.skip_field(field_number, wire_type)) {
      return cursor.result();
    }
  }
  return EventPreflightResult::kAccepted;
}

EventPreflightResult scan_evidence_reference(const std::span<const std::uint8_t> wire,
                                             MetadataBudget& budget) noexcept {
  WireCursor cursor(wire);
  while (!cursor.empty()) {
    std::uint32_t field_number = 0;
    std::uint8_t wire_type = 0;
    if (!cursor.read_key(field_number, wire_type)) {
      return cursor.result();
    }
    if (field_number == 11 && wire_type == 2) {
      std::span<const std::uint8_t> metadata;
      if (!cursor.take_length_delimited(metadata)) {
        return cursor.result();
      }
      const auto result = scan_struct(metadata, 1, budget);
      if (result != EventPreflightResult::kAccepted) {
        return result;
      }
    } else if (!cursor.skip_field(field_number, wire_type)) {
      return cursor.result();
    }
  }
  return EventPreflightResult::kAccepted;
}

std::array<std::uint8_t, 16>* identity_field(EventIdentity& identity,
                                             const std::uint32_t field_number) noexcept {
  switch (field_number) {
    case 1:
      return &identity.event_id;
    case 2:
      return &identity.tenant_id;
    case 3:
      return &identity.site_id;
    case 4:
      return &identity.source_actor_id;
    case 5:
      return &identity.robot_id;
    case 6:
      return &identity.robot_boot_id;
    case 17:
      return &identity.trace_id;
    default:
      return nullptr;
  }
}

std::uint8_t identity_field_bit(const std::uint32_t field_number) noexcept {
  return field_number == 17 ? 6U : static_cast<std::uint8_t>(field_number - 1U);
}

EventPreflightResult preflight_event_wire(const std::span<const std::uint8_t> wire,
                                          EventIdentity& identity) noexcept {
  constexpr std::uint8_t kAllIdentityFieldsSeen = 0xffU;
  WireCursor cursor(wire);
  std::size_t causal_parents = 0;
  std::size_t evidence_references = 0;
  MetadataBudget metadata_budget;
  while (!cursor.empty()) {
    std::uint32_t field_number = 0;
    std::uint8_t wire_type = 0;
    if (!cursor.read_key(field_number, wire_type)) {
      return cursor.result();
    }
    if (auto* identifier = identity_field(identity, field_number);
        identifier != nullptr && wire_type == 2) {
      std::span<const std::uint8_t> value;
      if (!cursor.take_length_delimited(value)) {
        return cursor.result();
      }
      const auto bit = identity_field_bit(field_number);
      const auto mask = static_cast<std::uint8_t>(1U << bit);
      if (value.size() != identifier->size() || (identity.fields_seen & mask) != 0) {
        return EventPreflightResult::kInvalidIdentity;
      }
      std::copy(value.begin(), value.end(), identifier->begin());
      identity.fields_seen = static_cast<std::uint8_t>(identity.fields_seen | mask);
    } else if (field_number == 7 && wire_type == 0) {
      std::uint64_t source_sequence = 0;
      if (!cursor.take_varint(source_sequence)) {
        return cursor.result();
      }
      constexpr std::uint8_t kSourceSequenceMask = 0x80U;
      if ((identity.fields_seen & kSourceSequenceMask) != 0) {
        return EventPreflightResult::kInvalidIdentity;
      }
      identity.source_sequence = source_sequence;
      identity.fields_seen = static_cast<std::uint8_t>(identity.fields_seen | kSourceSequenceMask);
    } else if (field_number == 15 && wire_type == 2) {
      ++causal_parents;
      if (causal_parents > kMaximumCausalParentIds) {
        return EventPreflightResult::kResourceLimit;
      }
      std::span<const std::uint8_t> ignored;
      if (!cursor.take_length_delimited(ignored)) {
        return cursor.result();
      }
    } else if (field_number == 16 && wire_type == 2) {
      ++evidence_references;
      if (evidence_references > kMaximumEvidenceReferences) {
        return EventPreflightResult::kResourceLimit;
      }
      std::span<const std::uint8_t> evidence_reference;
      if (!cursor.take_length_delimited(evidence_reference)) {
        return cursor.result();
      }
      const auto result = scan_evidence_reference(evidence_reference, metadata_budget);
      if (result != EventPreflightResult::kAccepted) {
        return result;
      }
    } else if (!cursor.skip_field(field_number, wire_type)) {
      return cursor.result();
    }
  }
  return identity.fields_seen == kAllIdentityFieldsSeen && valid_event_identity(identity)
             ? EventPreflightResult::kAccepted
             : EventPreflightResult::kInvalidIdentity;
}

std::variant<std::span<const std::uint8_t>, PrepareError> preflight_carrier(
    const std::span<const std::uint8_t> carrier) noexcept {
  constexpr std::size_t kEncapsulationBytes = 4;
  constexpr std::size_t kSequenceLengthBytes = 4;
  constexpr std::size_t kEventOffset = kEncapsulationBytes + kSequenceLengthBytes;
  if (carrier.size() < kEventOffset || carrier[0] != 0 ||
      (carrier[1] != kPlainCdrBigEndian && carrier[1] != kPlainCdrLittleEndian) ||
      carrier[2] != 0 || (carrier[3] & static_cast<std::uint8_t>(~kCdrPaddingMask)) != 0) {
    return PrepareError::kMalformedCarrier;
  }

  const bool little_endian = carrier[1] == kPlainCdrLittleEndian;
  std::uint32_t event_size = 0;
  for (std::size_t index = 0; index < kSequenceLengthBytes; ++index) {
    const auto shift = little_endian ? index * 8U : (kSequenceLengthBytes - 1 - index) * 8U;
    event_size |= static_cast<std::uint32_t>(carrier[kEncapsulationBytes + index]) << shift;
  }
  if (event_size > kMaximumExactEventWireBytes) {
    return PrepareError::kOversizeEvent;
  }

  const auto event_end = kEventOffset + static_cast<std::size_t>(event_size);
  const auto padding = static_cast<std::size_t>(carrier[3] & kCdrPaddingMask);
  if (event_end > carrier.size() || carrier.size() - event_end != padding ||
      (padding != 0 && padding != (4 - (event_end % 4)) % 4)) {
    return PrepareError::kMalformedCarrier;
  }
  const auto padding_bytes = carrier.subspan(event_end);
  if (!std::all_of(padding_bytes.begin(), padding_bytes.end(),
                   [](const std::uint8_t byte) { return byte == 0; })) {
    return PrepareError::kMalformedCarrier;
  }
  return carrier.subspan(kEventOffset, event_size);
}

std::array<std::uint8_t, 8> big_endian_u64(const std::uint64_t value) noexcept {
  std::array<std::uint8_t, 8> encoded{};
  for (std::size_t index = 0; index < encoded.size(); ++index) {
    encoded[encoded.size() - 1 - index] =
        static_cast<std::uint8_t>((value >> (index * 8U)) & 0xffU);
  }
  return encoded;
}

std::optional<std::array<std::uint8_t, 32>> single_event_batch_hash(
    const std::span<const std::uint8_t> wire) noexcept {
  DigestContext context(EVP_MD_CTX_new(), EVP_MD_CTX_free);
  if (context == nullptr || EVP_DigestInit_ex(context.get(), EVP_sha256(), nullptr) != 1) {
    return std::nullopt;
  }
  const auto count = big_endian_u64(1);
  const auto length = big_endian_u64(static_cast<std::uint64_t>(wire.size()));
  if (EVP_DigestUpdate(context.get(), kEventBatchHashDomain, sizeof(kEventBatchHashDomain) - 1) !=
          1 ||
      EVP_DigestUpdate(context.get(), count.data(), count.size()) != 1 ||
      EVP_DigestUpdate(context.get(), length.data(), length.size()) != 1 ||
      EVP_DigestUpdate(context.get(), wire.data(), wire.size()) != 1) {
    return std::nullopt;
  }
  std::array<std::uint8_t, 32> digest{};
  unsigned int digest_size = 0;
  if (EVP_DigestFinal_ex(context.get(), digest.data(), &digest_size) != 1 ||
      digest_size != digest.size()) {
    return std::nullopt;
  }
  return digest;
}

}  // namespace

PendingEventWire::PendingEventWire(
    std::vector<std::uint8_t> exact_wire, std::array<std::uint8_t, 32> batch_hash,
    std::array<std::uint8_t, 16> event_id, std::array<std::uint8_t, 16> tenant_id,
    std::array<std::uint8_t, 16> site_id, std::array<std::uint8_t, 16> source_actor_id,
    std::array<std::uint8_t, 16> robot_id, std::array<std::uint8_t, 16> robot_boot_id,
    std::array<std::uint8_t, 16> trace_id, const std::uint64_t source_sequence) noexcept
    : exact_wire_(std::move(exact_wire)),
      batch_hash_(batch_hash),
      event_id_(event_id),
      tenant_id_(tenant_id),
      site_id_(site_id),
      source_actor_id_(source_actor_id),
      robot_id_(robot_id),
      robot_boot_id_(robot_boot_id),
      trace_id_(trace_id),
      source_sequence_(source_sequence) {}

std::span<const std::uint8_t> PendingEventWire::exact_wire() const noexcept { return exact_wire_; }
const std::array<std::uint8_t, 32>& PendingEventWire::batch_hash() const noexcept {
  return batch_hash_;
}
const std::array<std::uint8_t, 16>& PendingEventWire::event_id() const noexcept {
  return event_id_;
}
const std::array<std::uint8_t, 16>& PendingEventWire::tenant_id() const noexcept {
  return tenant_id_;
}
const std::array<std::uint8_t, 16>& PendingEventWire::site_id() const noexcept { return site_id_; }
const std::array<std::uint8_t, 16>& PendingEventWire::source_actor_id() const noexcept {
  return source_actor_id_;
}
const std::array<std::uint8_t, 16>& PendingEventWire::robot_id() const noexcept {
  return robot_id_;
}
const std::array<std::uint8_t, 16>& PendingEventWire::robot_boot_id() const noexcept {
  return robot_boot_id_;
}
const std::array<std::uint8_t, 16>& PendingEventWire::trace_id() const noexcept {
  return trace_id_;
}
std::uint64_t PendingEventWire::source_sequence() const noexcept { return source_sequence_; }

PrepareResult prepare_exact_event(const CapturedRosInput& input) noexcept {
  if (input.binding().interface_type() != kExactEventWireType ||
      input.binding().serialization_format() != kCdrSerializationFormat) {
    return PrepareError::kBindingMismatch;
  }
  if (input.byte_size() == 0) {
    return PrepareError::kMalformedCarrier;
  }
  if (input.byte_size() > kMaximumExactEventCarrierBytes) {
    return PrepareError::kOversizeEvent;
  }

  try {
    auto carrier = preflight_carrier(input.exact_bytes());
    if (auto* error = std::get_if<PrepareError>(&carrier); error != nullptr) {
      return *error;
    }
    const auto event_wire = std::get<std::span<const std::uint8_t>>(carrier);
    if (event_wire.empty()) {
      return PrepareError::kEmptyEvent;
    }

    EventIdentity identity;
    switch (preflight_event_wire(event_wire, identity)) {
      case EventPreflightResult::kAccepted:
        break;
      case EventPreflightResult::kMalformed:
        return PrepareError::kMalformedEvent;
      case EventPreflightResult::kResourceLimit:
        return PrepareError::kEventResourceLimit;
      case EventPreflightResult::kInvalidIdentity:
        return PrepareError::kInvalidEventIdentity;
    }

    std::vector<std::uint8_t> exact_wire(event_wire.begin(), event_wire.end());
    const auto hash = single_event_batch_hash(exact_wire);
    if (!hash.has_value()) {
      return PrepareError::kHashFailure;
    }
    return PendingEventWire(std::move(exact_wire), *hash, identity.event_id, identity.tenant_id,
                            identity.site_id, identity.source_actor_id, identity.robot_id,
                            identity.robot_boot_id, identity.trace_id, identity.source_sequence);
  } catch (const std::bad_alloc&) {
    return PrepareError::kAllocationFailure;
  } catch (...) {
    return PrepareError::kMalformedCarrier;
  }
}

ExactEventRelay::ExactEventRelay(EventAppendPort& appender) noexcept : appender_(&appender) {}

RelayStepResult ExactEventRelay::step(std::optional<CapturedRosInput> input) noexcept {
  if (fatal_) {
    return {.code = RelayStepCode::kFatal, .unconsumed_input = std::move(input)};
  }
  if (pending_.has_value() && input.has_value()) {
    return {.code = RelayStepCode::kInputWhilePending, .unconsumed_input = std::move(input)};
  }
  if (!pending_.has_value() && input.has_value()) {
    auto prepared = prepare_exact_event(*input);
    if (auto* error = std::get_if<PrepareError>(&prepared); error != nullptr) {
      if (*error == PrepareError::kAllocationFailure || *error == PrepareError::kHashFailure) {
        fatal_ = true;
        return {.code = RelayStepCode::kFatal,
                .prepare_error = *error,
                .unconsumed_input = std::move(input)};
      }
      return {.code = RelayStepCode::kPrepareRejected, .prepare_error = *error};
    }
    pending_.emplace(std::get<PendingEventWire>(std::move(prepared)));
  }
  if (!pending_.has_value()) {
    return {.code = RelayStepCode::kIdle};
  }

  const auto attempt = appender_->append(*pending_);
  switch (attempt.disposition) {
    case AppendDisposition::kRetryIdentical:
      return {.code = RelayStepCode::kRetryPending, .reason = attempt.reason};
    case AppendDisposition::kDurableAccepted:
      pending_.reset();
      return {.code = RelayStepCode::kDurableAccepted, .reason = attempt.reason};
    case AppendDisposition::kDurableDuplicate:
      pending_.reset();
      return {.code = RelayStepCode::kDurableDuplicate, .reason = attempt.reason};
    case AppendDisposition::kRejected:
      pending_.reset();
      return {.code = RelayStepCode::kRejected, .reason = attempt.reason};
    case AppendDisposition::kQuarantined:
      pending_.reset();
      return {.code = RelayStepCode::kQuarantined, .reason = attempt.reason};
    case AppendDisposition::kFatal:
      fatal_ = true;
      return {.code = RelayStepCode::kFatal, .reason = attempt.reason};
  }
  fatal_ = true;
  return {.code = RelayStepCode::kFatal, .reason = attempt.reason};
}

bool ExactEventRelay::has_pending() const noexcept { return pending_.has_value(); }
bool ExactEventRelay::fatal() const noexcept { return fatal_; }
const PendingEventWire* ExactEventRelay::pending() const noexcept {
  return pending_.has_value() ? &*pending_ : nullptr;
}

}  // namespace engram_ros
