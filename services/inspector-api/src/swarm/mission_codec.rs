//! Descriptor-bound `ProtoJSON`; callers select fixed generated message types.
use super::MissionApiError;
use axum::extract::Query;
use axum::http::Uri;
use base64::Engine as _;
use engram_core::demo;
use prost::Message;
use prost_reflect::{
    DescriptorPool, DeserializeOptions, DynamicMessage, Kind, MessageDescriptor, Value as WireValue,
};
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::sync::LazyLock;

static DESCRIPTORS: LazyLock<Result<DescriptorPool, ()>> = LazyLock::new(|| {
    let bytes = include_bytes!(
        "../../../../proto/compatibility/draft-baselines/0044-swarm-full-verification.binpb"
    );
    if format!("{:x}", Sha256::digest(bytes))
        != "37505c497d2bcd731ba6de7c411f46a7e89ca671c9cae9d8126e25a59577a20c"
    {
        return Err(());
    }
    DescriptorPool::decode(bytes.as_slice()).map_err(|_| ())
});

static LEGACY_DESCRIPTORS: LazyLock<Result<DescriptorPool, ()>> = LazyLock::new(|| {
    let bytes = include_bytes!(
        "../../../../proto/compatibility/draft-baselines/0033-swarm-planning-http.binpb"
    );
    if format!("{:x}", Sha256::digest(bytes))
        != "8258dd8f1592ad108d0411378d187570a9341f19a7227437411b55b1aaa2f1a8"
    {
        return Err(());
    }
    DescriptorPool::decode(bytes.as_slice()).map_err(|_| ())
});

pub(super) trait HttpMessage: Message + Default {
    const NAME: &'static str;
}
macro_rules! http_message {
    ($($name:ident),+ $(,)?) => {$(
        impl HttpMessage for demo::$name { const NAME: &'static str = stringify!($name); }
    )+};
}
http_message!(
    WorkerIntent,
    IntentReceipt,
    Error,
    MissionContextRequest,
    MissionContext,
    MissionResultRequest,
    MissionResult,
    ConstructionPlanIntent,
    ConstructionPlanContextRequest,
    ConstructionPlanContext,
    ConstructionPlanCandidate
);

fn descriptor<M: HttpMessage>() -> Result<MessageDescriptor, MissionApiError> {
    DESCRIPTORS
        .as_ref()
        .map_err(|()| MissionApiError::unavailable())?
        .get_message_by_name(&format!("engram.demo.v1.{}", M::NAME))
        .ok_or_else(MissionApiError::unavailable)
}

pub(super) fn check_descriptor() -> Result<(), MissionApiError> {
    descriptor::<demo::WorkerIntent>().map(|_| ())
}

pub(super) fn decode<M: HttpMessage>(bytes: &[u8]) -> Result<M, MissionApiError> {
    let mut raw = serde_json::Deserializer::from_slice(bytes);
    let value = BoundedJson(0)
        .deserialize(&mut raw)
        .map_err(|_| MissionApiError::invalid())?;
    raw.end().map_err(|_| MissionApiError::invalid())?;
    let descriptor = descriptor::<M>()?;
    validate_object(&descriptor, &value)?;
    let mut json = serde_json::Deserializer::from_slice(bytes);
    let dynamic = DynamicMessage::deserialize_with_options(
        descriptor,
        &mut json,
        &DeserializeOptions::new().deny_unknown_fields(true),
    )
    .map_err(|_| MissionApiError::invalid())?;
    json.end().map_err(|_| MissionApiError::invalid())?;
    dynamic
        .transcode_to::<M>()
        .map_err(|_| MissionApiError::invalid())
}

pub(super) fn decode_query<M: HttpMessage>(
    uri: &Uri,
    mission_id: &[u8],
) -> Result<M, MissionApiError> {
    let descriptor = descriptor::<M>()?;
    let Query(parameters) = Query::<Vec<(String, String)>>::try_from_uri(uri)
        .map_err(|_| MissionApiError::invalid())?;
    let mut object = Map::new();
    object.insert(
        "missionId".into(),
        Value::String(base64::engine::general_purpose::STANDARD.encode(mission_id)),
    );
    for (name, value) in parameters {
        if object.contains_key(&name) {
            return Err(MissionApiError::invalid());
        }
        let field = descriptor
            .get_field_by_json_name(&name)
            .ok_or_else(MissionApiError::invalid)?;
        let value = match field.kind() {
            Kind::Uint32 => {
                let number = value
                    .parse::<u32>()
                    .map_err(|_| MissionApiError::invalid())?;
                if number.to_string() != value {
                    return Err(MissionApiError::invalid());
                }
                Value::Number(number.into())
            }
            Kind::Uint64 | Kind::String | Kind::Bytes => Value::String(value),
            _ => return Err(MissionApiError::invalid()),
        };
        object.insert(name, value);
    }
    // Query keys are decoded without discarding duplicates. Only the fixed
    // descriptor's scalar fields are converted; model identity has no mapping.
    let json =
        serde_json::to_vec(&Value::Object(object)).map_err(|_| MissionApiError::invalid())?;
    decode(&json)
}

fn validate_object(descriptor: &MessageDescriptor, value: &Value) -> Result<(), MissionApiError> {
    let object = value.as_object().ok_or_else(MissionApiError::invalid)?;
    let mut oneofs = BTreeSet::new();
    for (name, value) in object {
        let field = descriptor
            .get_field_by_json_name(name)
            .ok_or_else(MissionApiError::invalid)?;
        if let Some(oneof) = field.containing_oneof() {
            if !oneofs.insert(oneof.name().to_owned()) {
                return Err(MissionApiError::invalid());
            }
        }
        if field.is_map() {
            return Err(MissionApiError::invalid());
        }
        let kind = field.kind();
        if field.is_list() {
            for item in value.as_array().ok_or_else(MissionApiError::invalid)? {
                validate_kind(&kind, item)?;
            }
        } else {
            validate_kind(&kind, value)?;
        }
    }
    Ok(())
}

fn validate_kind(kind: &Kind, value: &Value) -> Result<(), MissionApiError> {
    let valid = match kind {
        Kind::Message(message) => return validate_object(message, value),
        Kind::Enum(enumeration) => value
            .as_str()
            .is_some_and(|name| enumeration.get_value_by_name(name).is_some()),
        Kind::Uint64 | Kind::Fixed64 => value
            .as_str()
            .is_some_and(|s| s.parse::<u64>().is_ok_and(|n| n.to_string() == s)),
        Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => value
            .as_str()
            .is_some_and(|s| s.parse::<i64>().is_ok_and(|n| n.to_string() == s)),
        Kind::Uint32 | Kind::Fixed32 => value.as_u64().is_some_and(|n| u32::try_from(n).is_ok()),
        Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => {
            value.as_i64().is_some_and(|n| i32::try_from(n).is_ok())
        }
        Kind::Bool => value.is_boolean(),
        Kind::String => value.is_string(),
        Kind::Float => value
            .as_f64()
            .is_some_and(|n| n.is_finite() && n.abs() <= f64::from(f32::MAX)),
        Kind::Double => value.as_f64().is_some_and(f64::is_finite),
        Kind::Bytes => value.as_str().is_some_and(|s| {
            base64::engine::general_purpose::STANDARD
                .decode(s)
                .is_ok_and(|bytes| base64::engine::general_purpose::STANDARD.encode(bytes) == s)
        }),
    };
    if valid {
        Ok(())
    } else {
        Err(MissionApiError::invalid())
    }
}

// Preserve duplicate-key evidence before the maintained ProtoJSON parser can
// merge fields. Request-size limits are enforced before entering this module.
struct BoundedJson(usize);
impl<'de> DeserializeSeed<'de> for BoundedJson {
    type Value = Value;
    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        if self.0 > 16 {
            return Err(serde::de::Error::custom("JSON nesting limit"));
        }
        deserializer.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for BoundedJson {
    type Value = Value;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("bounded non-null JSON with unique keys")
    }
    fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }
    fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }
    fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }
    fn visit_f64<E: serde::de::Error>(self, value: f64) -> Result<Value, E> {
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("nonfinite JSON"))
    }
    fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Value, E> {
        if value.len() > 4096 {
            return Err(E::custom("JSON string limit"));
        }
        Ok(Value::String(value.into()))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = sequence.next_element_seed(BoundedJson(self.0 + 1))? {
            if values.len() == 256 {
                return Err(serde::de::Error::custom("JSON collection limit"));
            }
            values.push(value);
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut values = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if key.len() > 128 || values.len() == 64 || values.contains_key(&key) {
                return Err(serde::de::Error::custom(
                    "duplicate or oversized JSON object",
                ));
            }
            let value = map.next_value_seed(BoundedJson(self.0 + 1))?;
            values.insert(key, value);
        }
        Ok(Value::Object(values))
    }
}

pub(super) fn encode<M: HttpMessage>(
    message: &M,
    limit: usize,
) -> Result<Vec<u8>, MissionApiError> {
    if message.encoded_len() > limit {
        return Err(MissionApiError::budget());
    }
    let descriptor = descriptor::<M>()?;
    let wire = message.encode_to_vec();
    let dynamic = DynamicMessage::decode(descriptor, wire.as_slice())
        .map_err(|_| MissionApiError::unavailable())?;
    validate_output(&dynamic)?;
    // Preserve the exact legacy JSON shape when all nondefault fields are
    // representable there. New staged fields select the additive descriptor;
    // no field may be silently discarded to force a legacy response.
    let legacy = LEGACY_DESCRIPTORS
        .as_ref()
        .map_err(|()| MissionApiError::unavailable())?
        .get_message_by_name(&format!("engram.demo.v1.{}", M::NAME))
        .and_then(|descriptor| DynamicMessage::decode(descriptor, wire.as_slice()).ok())
        .filter(|value| validate_output(value).is_ok());
    let dynamic = legacy.unwrap_or(dynamic);
    let mut output = BoundedOutput {
        bytes: Vec::new(),
        limit,
        exceeded: false,
    };
    let mut serializer = serde_json::Serializer::new(&mut output);
    // Omitted optional/oneof messages remain absent. Explicit scalar defaults
    // make false/zero dispositions visible without changing protobuf presence.
    let result = dynamic.serialize_with_options(
        &mut serializer,
        &prost_reflect::SerializeOptions::new().skip_default_fields(false),
    );
    if output.exceeded {
        return Err(MissionApiError::budget());
    }
    result.map_err(|_| MissionApiError::unavailable())?;
    Ok(output.bytes)
}

fn validate_output(message: &DynamicMessage) -> Result<(), MissionApiError> {
    if message.unknown_fields().next().is_some() || message.extensions().next().is_some() {
        return Err(MissionApiError::unavailable());
    }
    for (field, value) in message.fields() {
        validate_output_value(&field.kind(), value)?;
    }
    Ok(())
}
fn validate_output_value(kind: &Kind, value: &WireValue) -> Result<(), MissionApiError> {
    match value {
        WireValue::Message(message) => validate_output(message),
        WireValue::List(items) => {
            for item in items {
                validate_output_value(kind, item)?;
            }
            Ok(())
        }
        WireValue::EnumNumber(number) => {
            if let Kind::Enum(enumeration) = kind {
                if enumeration.get_value(*number).is_some() {
                    return Ok(());
                }
            }
            Err(MissionApiError::unavailable())
        }
        WireValue::F32(number) if !number.is_finite() => Err(MissionApiError::unavailable()),
        WireValue::F64(number) if !number.is_finite() => Err(MissionApiError::unavailable()),
        WireValue::Map(_) => Err(MissionApiError::unavailable()),
        _ => Ok(()),
    }
}
struct BoundedOutput {
    bytes: Vec<u8>,
    limit: usize,
    exceeded: bool,
}
impl std::io::Write for BoundedOutput {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.limit.saturating_sub(self.bytes.len()) {
            self.exceeded = true;
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
