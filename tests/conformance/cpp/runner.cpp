#include <google/protobuf/io/coded_stream.h>
#include <google/protobuf/io/zero_copy_stream_impl_lite.h>
#include <google/protobuf/message.h>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <limits>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "blake3.h"
#include "engram/v1/event.pb.h"
#include "monocypher-ed25519.h"

namespace {

namespace fs = std::filesystem;
using engram::v1::EventEnvelope;
using engram::v1::EvidenceObject;
using engram::v1::EvidenceReference;

constexpr char kProfile[] = "engram-golden-event-v1";
constexpr char kHashDomain[] = "ENGRAM\0GOLDEN_EVENT_HASH\0V1\0";
constexpr char kSignatureDomain[] = "ENGRAM\0GOLDEN_EVENT_SIGNATURE\0V1\0";
constexpr char kPayloadTypeUrl[] = "type.googleapis.com/engram.v1.EvidenceObject";
constexpr char kSignatureAlgorithm[] = "Ed25519";
constexpr std::uint64_t kSourceSequence = 9007199254740993ULL;
constexpr std::uint64_t kPayloadByteSize = 9007199254740995ULL;
constexpr std::int64_t kObservedSeconds = 1785853800;
constexpr std::int32_t kObservedNanos = 123456789;
constexpr std::int64_t kRecordedSeconds = 1785853802;
constexpr std::int32_t kRecordedNanos = 223456789;
constexpr std::int64_t kHlcPhysicalTimeMs = 1785853800123;

class VerificationError final : public std::runtime_error {
 public:
  explicit VerificationError(std::string code, std::string detail = {})
      : std::runtime_error(detail.empty() ? code : code + ": " + detail), code_(std::move(code)) {}

  [[nodiscard]] const std::string& code() const noexcept { return code_; }

 private:
  std::string code_;
};

[[nodiscard]] std::uint8_t HexNibble(char character) {
  if (character >= '0' && character <= '9') {
    return static_cast<std::uint8_t>(character - '0');
  }
  if (character >= 'a' && character <= 'f') {
    return static_cast<std::uint8_t>(character - 'a' + 10);
  }
  throw std::invalid_argument("invalid lowercase hexadecimal input");
}

[[nodiscard]] std::string FromHex(std::string_view value) {
  if (value.size() % 2 != 0) {
    throw std::invalid_argument("odd-length hexadecimal input");
  }
  std::string output(value.size() / 2, '\0');
  for (std::size_t index = 0; index < output.size(); ++index) {
    const auto high = HexNibble(value[index * 2]);
    const auto low = HexNibble(value[index * 2 + 1]);
    output[index] = static_cast<char>((high << 4U) | low);
  }
  return output;
}

template <std::size_t Size>
[[nodiscard]] std::array<std::uint8_t, Size> HexArray(std::string_view value) {
  const std::string decoded = FromHex(value);
  if (decoded.size() != Size) {
    throw std::invalid_argument("hexadecimal input has unexpected size");
  }
  std::array<std::uint8_t, Size> output{};
  std::copy(decoded.begin(), decoded.end(), reinterpret_cast<char*>(output.data()));
  return output;
}

[[nodiscard]] std::string ToHex(std::string_view value) {
  constexpr char kDigits[] = "0123456789abcdef";
  std::string output(value.size() * 2, '0');
  for (std::size_t index = 0; index < value.size(); ++index) {
    const auto byte = static_cast<std::uint8_t>(value[index]);
    output[index * 2] = kDigits[byte >> 4U];
    output[index * 2 + 1] = kDigits[byte & 0x0FU];
  }
  return output;
}

template <std::size_t Size>
[[nodiscard]] std::string ArrayString(const std::array<std::uint8_t, Size>& value) {
  return {reinterpret_cast<const char*>(value.data()), value.size()};
}

[[nodiscard]] std::string Deterministic(const google::protobuf::Message& message) {
  const std::size_t size = message.ByteSizeLong();
  if (size > static_cast<std::size_t>(std::numeric_limits<int>::max())) {
    throw std::runtime_error("protobuf message is too large for fixture serializer");
  }
  std::string output(size, '\0');
  google::protobuf::io::ArrayOutputStream raw(output.data(), static_cast<int>(size));
  google::protobuf::io::CodedOutputStream coded(&raw);
  coded.SetSerializationDeterministic(true);
  if (!message.SerializeToCodedStream(&coded) || coded.HadError() ||
      coded.ByteCount() != static_cast<int>(size)) {
    throw std::runtime_error("deterministic protobuf serialization failed");
  }
  return output;
}

[[nodiscard]] std::array<std::uint8_t, 32> Blake3(std::string_view input) {
  std::array<std::uint8_t, 32> output{};
  blake3_hasher hasher;
  blake3_hasher_init(&hasher);
  blake3_hasher_update(&hasher, input.data(), input.size());
  blake3_hasher_finalize(&hasher, output.data(), output.size());
  return output;
}

void AppendU32(std::string& output, std::uint32_t value) {
  for (int shift = 24; shift >= 0; shift -= 8) {
    output.push_back(static_cast<char>((value >> static_cast<unsigned>(shift)) & 0xFFU));
  }
}

void AppendU64(std::string& output, std::uint64_t value) {
  for (int shift = 56; shift >= 0; shift -= 8) {
    output.push_back(static_cast<char>((value >> static_cast<unsigned>(shift)) & 0xFFU));
  }
}

void AppendLengthU32(std::string& output, std::string_view value) {
  if (value.size() > std::numeric_limits<std::uint32_t>::max()) {
    throw std::runtime_error("signature field exceeds uint32 length prefix");
  }
  AppendU32(output, static_cast<std::uint32_t>(value.size()));
  output.append(value);
}

void SetTimestamp(google::protobuf::Timestamp* timestamp, std::int64_t seconds,
                  std::int32_t nanos) {
  timestamp->set_seconds(seconds);
  timestamp->set_nanos(nanos);
}

[[nodiscard]] std::string EventId() { return FromHex("01989abc000070008000000000000001"); }

[[nodiscard]] std::string TenantId() { return FromHex("01989abc000070008000000000000002"); }

[[nodiscard]] std::string SiteId() { return FromHex("01989abc000070008000000000000003"); }

[[nodiscard]] std::string SourceActorId() { return FromHex("01989abc000070008000000000000004"); }

[[nodiscard]] std::string RobotId() { return FromHex("01989abc000070008000000000000005"); }

[[nodiscard]] std::string RobotBootId() { return FromHex("01989abc000070008000000000000006"); }

[[nodiscard]] std::string KeyReference() { return FromHex("01989abc00007000800000000000000b"); }

[[nodiscard]] std::string TraceId() { return FromHex("102132435465768798a9bacbdcedfe0f"); }

[[nodiscard]] std::array<std::uint8_t, 32> PublicTestSeed() {
  return HexArray<32>("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
}

[[nodiscard]] std::array<std::uint8_t, 32> PublicTestKey() {
  return HexArray<32>("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
}

struct KeyMaterial {
  std::array<std::uint8_t, 64> secret{};
  std::array<std::uint8_t, 32> public_key{};
};

[[nodiscard]] KeyMaterial GeneratePublicTestKeys() {
  auto seed = PublicTestSeed();
  KeyMaterial keys;
  crypto_ed25519_key_pair(keys.secret.data(), keys.public_key.data(), seed.data());
  if (keys.public_key != PublicTestKey()) {
    throw std::runtime_error("RFC 8032 public-key derivation mismatch");
  }
  return keys;
}

[[nodiscard]] std::string KeyId() {
  const auto hash = Blake3(ArrayString(PublicTestKey()));
  return {reinterpret_cast<const char*>(hash.data()), 16};
}

[[nodiscard]] EventEnvelope ConstructUnsignedEvent() {
  EventEnvelope event;
  event.set_event_id(EventId());
  event.set_tenant_id(TenantId());
  event.set_site_id(SiteId());
  event.set_source_actor_id(SourceActorId());
  event.set_robot_id(RobotId());
  event.set_robot_boot_id(RobotBootId());
  event.set_source_sequence(kSourceSequence);
  SetTimestamp(event.mutable_observed_at(), kObservedSeconds, kObservedNanos);
  SetTimestamp(event.mutable_recorded_at(), kRecordedSeconds, kRecordedNanos);
  event.set_clock_uncertainty_ms(37);
  event.mutable_hlc()->set_physical_time_ms(kHlcPhysicalTimeMs);
  event.mutable_hlc()->set_logical_counter(7);
  event.mutable_hlc()->set_node_id("edge-a");
  event.mutable_hlc()->set_source_clock_uncertainty_ms(37);
  event.set_event_type("engram.evidence.image.observed");
  event.set_schema_version("draft-0001");

  EvidenceObject payload;
  payload.set_evidence_id(FromHex("01989abc000070008000000000000009"));
  payload.set_site_id(SiteId());
  payload.set_kind(engram::v1::EVIDENCE_KIND_IMAGE);
  payload.set_uri("mcap://site-fixture/camera/front/000042");
  payload.set_mime_type("image/jpeg");
  payload.set_byte_size(kPayloadByteSize);
  std::string payload_sha(32, '\0');
  for (std::size_t index = 0; index < payload_sha.size(); ++index) {
    payload_sha[index] = static_cast<char>(index);
  }
  payload.set_sha256(payload_sha);
  SetTimestamp(payload.mutable_created_at(), kObservedSeconds, kObservedNanos);
  payload.set_encrypted(true);
  payload.set_key_reference(KeyReference());
  payload.set_retention_class(engram::v1::RETENTION_CLASS_TASK_WINDOW);
  payload.set_privacy_class(engram::v1::PRIVACY_CLASS_SENSITIVE_PERSONAL);
  payload.set_source_actor_id(SourceActorId());
  event.mutable_payload()->set_type_url(kPayloadTypeUrl);
  event.mutable_payload()->set_value(Deterministic(payload));

  event.add_causal_parent_ids(FromHex("01989abc000070008000000000000007"));
  event.add_causal_parent_ids(FromHex("01989abc000070008000000000000008"));

  auto* first = event.add_evidence_refs();
  first->set_evidence_id(FromHex("01989abc000070008000000000000009"));
  SetTimestamp(first->mutable_start_time(), kObservedSeconds, kObservedNanos);
  SetTimestamp(first->mutable_end_time(), kObservedSeconds + 1, kObservedNanos);
  first->set_frame_start(0);
  first->set_frame_end(42);
  first->mutable_region_2d()->set_x(0.125);
  first->mutable_region_2d()->set_y(0.25);
  first->mutable_region_2d()->set_width(0.5);
  first->mutable_region_2d()->set_height(0.375);
  first->set_coordinate_frame("camera_front_optical");
  first->set_channel_or_topic("/camera/front/image_raw");

  auto* second = event.add_evidence_refs();
  second->set_evidence_id(FromHex("01989abc00007000800000000000000a"));
  SetTimestamp(second->mutable_start_time(), kObservedSeconds, 100000000);
  SetTimestamp(second->mutable_end_time(), kObservedSeconds + 2, 100000000);
  second->set_coordinate_frame("microphone_front");
  second->set_channel_or_topic("/microphone/front/audio");
  second->set_transcript_span("sample:1200-1840");

  event.set_trace_id(TraceId());
  event.set_privacy_class(engram::v1::PRIVACY_CLASS_SENSITIVE_PERSONAL);
  event.set_retention_class(engram::v1::RETENTION_CLASS_TASK_WINDOW);
  return event;
}

[[nodiscard]] std::string CanonicalContent(const EventEnvelope& event) {
  EventEnvelope content = event;
  content.clear_content_hash();
  content.clear_signature();
  return Deterministic(content);
}

[[nodiscard]] std::array<std::uint8_t, 32> ComputeContentHash(const EventEnvelope& event) {
  const std::string content = CanonicalContent(event);
  std::string preimage;
  preimage.reserve(sizeof(kHashDomain) - 1 + 8 + content.size());
  preimage.append(kHashDomain, sizeof(kHashDomain) - 1);
  AppendU64(preimage, content.size());
  preimage.append(content);
  return Blake3(preimage);
}

[[nodiscard]] std::string SignaturePreimage(const EventEnvelope& event) {
  if (!event.has_signature() || !event.signature().has_signed_at()) {
    throw VerificationError("SIGNATURE_METADATA_INVALID");
  }
  if (event.content_hash().size() != 32) {
    throw VerificationError("HASH_LENGTH_INVALID");
  }
  if (event.signature().signed_at().nanos() < 0) {
    throw VerificationError("SIGNATURE_METADATA_INVALID");
  }
  std::string preimage;
  preimage.append(kSignatureDomain, sizeof(kSignatureDomain) - 1);
  AppendLengthU32(preimage, event.content_hash());
  AppendLengthU32(preimage, event.signature().algorithm());
  AppendLengthU32(preimage, event.signature().key_id());
  AppendU64(preimage, static_cast<std::uint64_t>(event.signature().signed_at().seconds()));
  AppendU32(preimage, static_cast<std::uint32_t>(event.signature().signed_at().nanos()));
  return preimage;
}

[[nodiscard]] EventEnvelope ConstructSignedEvent() {
  EventEnvelope event = ConstructUnsignedEvent();
  event.set_content_hash(ArrayString(ComputeContentHash(event)));
  auto* signature = event.mutable_signature();
  signature->set_algorithm(kSignatureAlgorithm);
  signature->set_key_id(KeyId());
  SetTimestamp(signature->mutable_signed_at(), kRecordedSeconds, kRecordedNanos);
  const std::string preimage = SignaturePreimage(event);
  const KeyMaterial keys = GeneratePublicTestKeys();
  std::array<std::uint8_t, 64> value{};
  crypto_ed25519_sign(value.data(), keys.secret.data(),
                      reinterpret_cast<const std::uint8_t*>(preimage.data()), preimage.size());
  signature->set_value(ArrayString(value));
  return event;
}

[[nodiscard]] EvidenceObject DecodePayload(const EventEnvelope& event) {
  if (!event.has_payload() || event.payload().type_url() != kPayloadTypeUrl) {
    throw VerificationError("UNSUPPORTED_PAYLOAD");
  }
  EvidenceObject payload;
  if (!payload.ParseFromString(event.payload().value())) {
    throw VerificationError("PAYLOAD_DECODE_ERROR");
  }
  EvidenceObject known = payload;
  known.DiscardUnknownFields();
  if (Deterministic(known) != event.payload().value()) {
    throw VerificationError("NON_CANONICAL_OR_UNKNOWN_FIELDS",
                            "Any payload is unknown-bearing or noncanonical");
  }
  if (payload.has_metadata()) {
    throw VerificationError("PROFILE_VIOLATION", "Struct metadata is forbidden");
  }
  return payload;
}

void ValidateEvidenceReference(const EvidenceReference& reference) {
  if (reference.has_metadata()) {
    throw VerificationError("PROFILE_VIOLATION", "Struct metadata is forbidden");
  }
  if (reference.has_region_2d()) {
    const auto& region = reference.region_2d();
    if (!(std::isfinite(region.x()) && std::isfinite(region.y()) && std::isfinite(region.width()) &&
          std::isfinite(region.height()))) {
      throw VerificationError("PROFILE_VIOLATION", "non-finite geometry is forbidden");
    }
  }
  if (reference.has_region_3d()) {
    const auto& region = reference.region_3d();
    if (!(std::isfinite(region.min_x_m()) && std::isfinite(region.min_y_m()) &&
          std::isfinite(region.min_z_m()) && std::isfinite(region.max_x_m()) &&
          std::isfinite(region.max_y_m()) && std::isfinite(region.max_z_m()))) {
      throw VerificationError("PROFILE_VIOLATION", "non-finite geometry is forbidden");
    }
  }
}

[[nodiscard]] EventEnvelope ParseAndValidateWire(std::string_view wire) {
  if (wire.size() > static_cast<std::size_t>(std::numeric_limits<int>::max())) {
    throw VerificationError("DECODE_ERROR", "fixture exceeds protobuf ParseFromArray limit");
  }
  EventEnvelope event;
  if (!event.ParseFromArray(wire.data(), static_cast<int>(wire.size()))) {
    throw VerificationError("DECODE_ERROR");
  }
  EventEnvelope known = event;
  known.DiscardUnknownFields();
  if (Deterministic(known) != wire) {
    throw VerificationError("NON_CANONICAL_OR_UNKNOWN_FIELDS",
                            "outer event is unknown-bearing or noncanonical");
  }
  static_cast<void>(DecodePayload(event));
  for (const auto& reference : event.evidence_refs()) {
    ValidateEvidenceReference(reference);
  }
  return event;
}

[[nodiscard]] EventEnvelope VerifyWire(std::string_view wire) {
  EventEnvelope event = ParseAndValidateWire(wire);
  if (event.content_hash().size() != 32 ||
      event.content_hash() != ArrayString(ComputeContentHash(event))) {
    throw VerificationError("HASH_MISMATCH");
  }
  if (!event.has_signature() || event.signature().algorithm() != kSignatureAlgorithm ||
      event.signature().key_id() != KeyId() || !event.signature().has_signed_at() ||
      event.signature().value().size() != 64) {
    throw VerificationError("SIGNATURE_METADATA_INVALID");
  }
  const std::string preimage = SignaturePreimage(event);
  const KeyMaterial keys = GeneratePublicTestKeys();
  if (crypto_ed25519_check(reinterpret_cast<const std::uint8_t*>(event.signature().value().data()),
                           keys.public_key.data(),
                           reinterpret_cast<const std::uint8_t*>(preimage.data()),
                           preimage.size()) != 0) {
    throw VerificationError("SIGNATURE_INVALID");
  }
  std::array<std::uint8_t, 64> generated{};
  crypto_ed25519_sign(generated.data(), keys.secret.data(),
                      reinterpret_cast<const std::uint8_t*>(preimage.data()), preimage.size());
  if (event.signature().value() != ArrayString(generated)) {
    throw VerificationError("SIGNATURE_INVALID", "generation mismatch");
  }
  return event;
}

[[nodiscard]] std::string DoubleText(double value) {
  std::ostringstream output;
  output << std::setprecision(std::numeric_limits<double>::max_digits10) << value;
  return output.str();
}

[[nodiscard]] std::string SemanticProjection(const EventEnvelope& event) {
  const EvidenceObject payload = DecodePayload(event);
  if (!event.has_source_sequence()) {
    throw VerificationError("PROFILE_VIOLATION", "missing source_sequence");
  }
  std::ostringstream output;
  output << "profile=" << kProfile << '\n'
         << "event_id=" << ToHex(event.event_id()) << '\n'
         << "tenant_id=" << ToHex(event.tenant_id()) << '\n'
         << "site_id=" << ToHex(event.site_id()) << '\n'
         << "source_actor_id=" << ToHex(event.source_actor_id()) << '\n'
         << "robot_id=" << ToHex(event.robot_id()) << '\n'
         << "robot_boot_id=" << ToHex(event.robot_boot_id()) << '\n'
         << "source_sequence=" << event.source_sequence() << '\n'
         << "observed_at=" << event.observed_at().seconds() << ':' << event.observed_at().nanos()
         << '\n'
         << "recorded_at=" << event.recorded_at().seconds() << ':' << event.recorded_at().nanos()
         << '\n'
         << "clock_uncertainty_ms=" << event.clock_uncertainty_ms() << '\n'
         << "hlc=" << event.hlc().physical_time_ms() << ':' << event.hlc().logical_counter() << ':'
         << ToHex(event.hlc().node_id()) << ':' << event.hlc().source_clock_uncertainty_ms() << '\n'
         << "event_type=" << event.event_type() << '\n'
         << "schema_version=" << event.schema_version() << '\n'
         << "payload.type_url=" << event.payload().type_url() << '\n'
         << "payload.evidence_id=" << ToHex(payload.evidence_id()) << '\n'
         << "payload.site_id=" << ToHex(payload.site_id()) << '\n'
         << "payload.kind=" << static_cast<int>(payload.kind()) << '\n'
         << "payload.uri=" << payload.uri() << '\n'
         << "payload.mime_type=" << payload.mime_type() << '\n'
         << "payload.byte_size=" << payload.byte_size() << '\n'
         << "payload.sha256=" << ToHex(payload.sha256()) << '\n'
         << "payload.created_at=" << payload.created_at().seconds() << ':'
         << payload.created_at().nanos() << '\n'
         << "payload.encrypted=" << (payload.encrypted() ? "true" : "false") << '\n'
         << "payload.key_reference=" << ToHex(payload.key_reference()) << '\n'
         << "payload.retention_class=" << static_cast<int>(payload.retention_class()) << '\n'
         << "payload.privacy_class=" << static_cast<int>(payload.privacy_class()) << '\n'
         << "payload.source_actor_id=" << ToHex(payload.source_actor_id()) << '\n';

  for (int index = 0; index < event.causal_parent_ids_size(); ++index) {
    output << "causal_parent_ids[" << index << "]=" << ToHex(event.causal_parent_ids(index))
           << '\n';
  }
  for (int index = 0; index < event.evidence_refs_size(); ++index) {
    const auto& reference = event.evidence_refs(index);
    output << "evidence_refs[" << index << "].evidence_id=" << ToHex(reference.evidence_id())
           << '\n'
           << "evidence_refs[" << index << "].start_time=" << reference.start_time().seconds()
           << ':' << reference.start_time().nanos() << '\n'
           << "evidence_refs[" << index << "].end_time=" << reference.end_time().seconds() << ':'
           << reference.end_time().nanos() << '\n'
           << "evidence_refs[" << index << "].frame_start="
           << (reference.has_frame_start() ? "present:" + std::to_string(reference.frame_start())
                                           : "absent")
           << '\n'
           << "evidence_refs[" << index << "].frame_end="
           << (reference.has_frame_end() ? "present:" + std::to_string(reference.frame_end())
                                         : "absent")
           << '\n'
           << "evidence_refs[" << index << "].region_2d=";
    if (reference.has_region_2d()) {
      output << DoubleText(reference.region_2d().x()) << ','
             << DoubleText(reference.region_2d().y()) << ','
             << DoubleText(reference.region_2d().width()) << ','
             << DoubleText(reference.region_2d().height());
    } else {
      output << "absent";
    }
    output << '\n'
           << "evidence_refs[" << index << "].coordinate_frame=" << reference.coordinate_frame()
           << '\n'
           << "evidence_refs[" << index << "].channel_or_topic=" << reference.channel_or_topic()
           << '\n'
           << "evidence_refs[" << index << "].transcript_span=" << reference.transcript_span()
           << '\n';
  }
  output << "trace_id=" << ToHex(event.trace_id()) << '\n'
         << "content_hash=" << ToHex(event.content_hash()) << '\n'
         << "signature.algorithm=" << event.signature().algorithm() << '\n'
         << "signature.key_id=" << ToHex(event.signature().key_id()) << '\n'
         << "signature.value=" << ToHex(event.signature().value()) << '\n'
         << "signature.signed_at=" << event.signature().signed_at().seconds() << ':'
         << event.signature().signed_at().nanos() << '\n'
         << "privacy_class=" << static_cast<int>(event.privacy_class()) << '\n'
         << "retention_class=" << static_cast<int>(event.retention_class()) << '\n';
  return output.str();
}

class LosslessEnvelope final {
 public:
  static LosslessEnvelope Parse(std::string wire) {
    if (wire.size() > static_cast<std::size_t>(std::numeric_limits<int>::max())) {
      throw VerificationError("DECODE_ERROR");
    }
    EventEnvelope typed;
    if (!typed.ParseFromArray(wire.data(), static_cast<int>(wire.size()))) {
      throw VerificationError("DECODE_ERROR");
    }
    return LosslessEnvelope(std::move(wire), std::move(typed));
  }

  [[nodiscard]] EventEnvelope TypedView() const { return typed_; }
  [[nodiscard]] std::string ForwardBytes() const { return original_wire_; }

 private:
  LosslessEnvelope(std::string wire, EventEnvelope typed)
      : original_wire_(std::move(wire)), typed_(std::move(typed)) {}

  const std::string original_wire_;
  const EventEnvelope typed_;
};

[[nodiscard]] std::string ReadFile(const fs::path& path) {
  std::ifstream input(path, std::ios::binary);
  if (!input) {
    throw std::runtime_error("cannot read " + path.string());
  }
  return {std::istreambuf_iterator<char>(input), std::istreambuf_iterator<char>()};
}

void WriteFile(const fs::path& path, std::string_view value) {
  fs::create_directories(path.parent_path());
  std::ofstream output(path, std::ios::binary | std::ios::trunc);
  if (!output) {
    throw std::runtime_error("cannot write " + path.string());
  }
  output.write(value.data(), static_cast<std::streamsize>(value.size()));
  if (!output) {
    throw std::runtime_error("failed writing " + path.string());
  }
}

void SelftestAlgorithms() {
  const auto expected_blake3 =
      HexArray<32>("af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
  if (Blake3({}) != expected_blake3) {
    throw std::runtime_error("BLAKE3 empty-input vector mismatch");
  }
  const auto expected_signature = HexArray<64>(
      "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155"
      "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b");
  const KeyMaterial keys = GeneratePublicTestKeys();
  std::array<std::uint8_t, 64> generated{};
  crypto_ed25519_sign(generated.data(), keys.secret.data(), nullptr, 0);
  if (generated != expected_signature) {
    throw std::runtime_error("RFC 8032 signature generation mismatch");
  }
  if (crypto_ed25519_check(expected_signature.data(), keys.public_key.data(), nullptr, 0) != 0) {
    throw std::runtime_error("RFC 8032 signature verification mismatch");
  }
  const std::array<double, 3> invalid_values{std::numeric_limits<double>::quiet_NaN(),
                                             std::numeric_limits<double>::infinity(),
                                             -std::numeric_limits<double>::infinity()};
  for (std::size_t coordinate = 0; coordinate < 6; ++coordinate) {
    for (const double invalid : invalid_values) {
      EvidenceReference reference;
      auto* region = reference.mutable_region_3d();
      switch (coordinate) {
        case 0:
          region->set_min_x_m(invalid);
          break;
        case 1:
          region->set_min_y_m(invalid);
          break;
        case 2:
          region->set_min_z_m(invalid);
          break;
        case 3:
          region->set_max_x_m(invalid);
          break;
        case 4:
          region->set_max_y_m(invalid);
          break;
        case 5:
          region->set_max_z_m(invalid);
          break;
        default:
          throw std::logic_error("unreachable Region3D coordinate");
      }
      try {
        ValidateEvidenceReference(reference);
      } catch (const VerificationError& error) {
        if (error.code() == "PROFILE_VIOLATION") {
          continue;
        }
        throw;
      }
      throw std::runtime_error("non-finite Region3D coordinate was accepted");
    }
  }
}

constexpr std::array<std::pair<std::string_view, std::string_view>, 13> kNegativeCases{{
    {"golden_event_nonfinite_region3d.pb", "PROFILE_VIOLATION"},
    {"golden_event_tampered_actor.pb", "HASH_MISMATCH"},
    {"golden_event_tampered_evidence.pb", "HASH_MISMATCH"},
    {"golden_event_tampered_hash.pb", "HASH_MISMATCH"},
    {"golden_event_tampered_payload.pb", "HASH_MISMATCH"},
    {"golden_event_tampered_signature.pb", "SIGNATURE_INVALID"},
    {"golden_event_tampered_signature_metadata.pb", "SIGNATURE_INVALID"},
    {"golden_event_tampered_time.pb", "HASH_MISMATCH"},
    {"golden_event_truncated.pb", "DECODE_ERROR"},
    {"golden_event_unknown_any_payload.pb", "NON_CANONICAL_OR_UNKNOWN_FIELDS"},
    {"golden_event_unknown_nested.pb", "NON_CANONICAL_OR_UNKNOWN_FIELDS"},
    {"golden_event_unknown_top_level.pb", "NON_CANONICAL_OR_UNKNOWN_FIELDS"},
    {"golden_event_wrong_any_type.pb", "UNSUPPORTED_PAYLOAD"},
}};

[[nodiscard]] std::string NegativeCaseReceipt() {
  std::ostringstream receipt;
  for (const auto& [filename, code] : kNegativeCases) {
    receipt << filename << '=' << code << '\n';
  }
  return receipt.str();
}

void Run(const fs::path& fixture_dir, const fs::path& output_dir) {
  SelftestAlgorithms();
  const EventEnvelope constructed = ConstructSignedEvent();
  const std::string constructed_wire = Deterministic(constructed);
  const std::string committed = ReadFile(fixture_dir / "golden_event.pb");
  if (constructed_wire != committed) {
    throw std::runtime_error("C++ typed construction differs from committed golden bytes");
  }
  const EventEnvelope verified = VerifyWire(committed);
  WriteFile(output_dir / "constructed.pb", constructed_wire);
  WriteFile(output_dir / "canonical-content.pb", CanonicalContent(constructed));
  WriteFile(output_dir / "semantic.txt", SemanticProjection(verified));
  WriteFile(output_dir / "hash.txt", ToHex(constructed.content_hash()) + "\n");
  WriteFile(output_dir / "signature.txt", ToHex(constructed.signature().value()) + "\n");

  for (const auto& [filename, expected_code] : kNegativeCases) {
    try {
      static_cast<void>(VerifyWire(ReadFile(fixture_dir / filename)));
    } catch (const VerificationError& error) {
      if (error.code() == expected_code) {
        continue;
      }
      throw std::runtime_error(std::string(filename) + ": expected " + std::string(expected_code) +
                               ", got " + error.code());
    }
    throw std::runtime_error("negative fixture unexpectedly verified: " + std::string(filename));
  }
  WriteFile(output_dir / "negative-cases.txt", NegativeCaseReceipt());

  const std::string unknown_wire = ReadFile(fixture_dir / "golden_event_unknown_top_level.pb");
  const LosslessEnvelope lossless = LosslessEnvelope::Parse(unknown_wire);
  if (SemanticProjection(lossless.TypedView()) != SemanticProjection(verified)) {
    throw std::runtime_error("unknown-bearing typed view changed known semantics");
  }
  const std::string forwarded = lossless.ForwardBytes();
  if (forwarded != unknown_wire) {
    throw std::runtime_error("lossless forwarding changed original bytes");
  }
  const std::string typed_reencoded = Deterministic(lossless.TypedView());
  WriteFile(output_dir / "unknown-forwarded.pb", forwarded);
  WriteFile(output_dir / "unknown-typed-reencode.pb", typed_reencoded);
  WriteFile(output_dir / "unknown-behavior.txt",
            std::string("typed_reencode_preserved=") +
                (typed_reencoded == unknown_wire ? "true\n" : "false\n") +
                "forwarding_strategy=immutable-original-bytes\n");
  std::cout << "PASS cpp\n";
}

struct Arguments {
  fs::path fixture_dir;
  fs::path output_dir;
};

[[nodiscard]] Arguments ParseArguments(int argc, char** argv) {
  Arguments arguments;
  for (int index = 1; index < argc; ++index) {
    const std::string_view argument = argv[index];
    if (argument == "--fixture-dir" && index + 1 < argc) {
      arguments.fixture_dir = argv[++index];
    } else if (argument == "--output-dir" && index + 1 < argc) {
      arguments.output_dir = argv[++index];
    } else {
      throw std::invalid_argument("unknown or incomplete argument: " + std::string(argument));
    }
  }
  if (arguments.fixture_dir.empty() || arguments.output_dir.empty()) {
    throw std::invalid_argument("--fixture-dir and --output-dir are required");
  }
  return arguments;
}

}  // namespace

int main(int argc, char** argv) {
  try {
    const Arguments arguments = ParseArguments(argc, argv);
    Run(fs::absolute(arguments.fixture_dir), fs::absolute(arguments.output_dir));
    return 0;
  } catch (const std::exception& error) {
    std::cerr << "C++ golden conformance failed: " << error.what() << '\n';
    return 1;
  }
}
