//! Decode and re-encode unreleased demo wires with the pinned Rust generator.

use std::io::{self, Read, Write};

use prost::Message;

#[allow(clippy::all, clippy::pedantic, dead_code)]
mod engram {
    pub mod v1 {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../gen/rust/engram/v1/engram.v1.rs"
        ));
    }
    pub mod demo {
        pub mod v1 {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../gen/rust/engram/demo/v1/engram.demo.v1.rs"
            ));
        }
    }
}

use engram::demo::v1 as wire;

fn roundtrip<T: Message + Default>(bytes: &[u8]) -> Result<Vec<u8>, prost::DecodeError> {
    Ok(T::decode(bytes)?.encode_to_vec())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let kind = std::env::args().nth(1).ok_or("message kind required")?;
    let mut input = Vec::new();
    io::stdin().take(1_048_577).read_to_end(&mut input)?;
    if input.len() > 1_048_576 {
        return Err("wire too large".into());
    }
    let output = match kind.as_str() {
        "intent" => roundtrip::<wire::WorkerIntent>(&input)?,
        "receipt" => roundtrip::<wire::IntentReceipt>(&input)?,
        "command" => roundtrip::<wire::SkillCommand>(&input)?,
        "observation" => roundtrip::<wire::RobotObservation>(&input)?,
        "history" => roundtrip::<wire::MissionHistoryEvent>(&input)?,
        "presentation" => roundtrip::<wire::PresentationSnapshot>(&input)?,
        "execution" => roundtrip::<wire::MissionExecutionEvent>(&input)?,
        "gateway" => roundtrip::<wire::GatewayFrame>(&input)?,
        "context-query" => roundtrip::<wire::MissionContextRequest>(&input)?,
        "context" => roundtrip::<wire::MissionContext>(&input)?,
        "result-query" => roundtrip::<wire::MissionResultRequest>(&input)?,
        "result" => roundtrip::<wire::MissionResult>(&input)?,
        _ => return Err("unsupported message kind".into()),
    };
    io::stdout().write_all(&output)?;
    Ok(())
}
