//! Observation-local error mapping; native JSON semantics have a shared owner.

use super::NativeObservationError as Error;
use serde_json::Value;

pub(super) fn material(wire: &[u8]) -> Result<Value, Error> {
    crate::homewalk_native_json::material(wire).map_err(|_| Error::InvalidJson)
}

pub(super) fn encode(value: &Value) -> Result<Vec<u8>, Error> {
    crate::homewalk_native_json::encode(value).map_err(|_| Error::InvalidJson)
}
