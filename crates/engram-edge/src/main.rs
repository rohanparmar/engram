#![forbid(unsafe_code)]

use std::ffi::OsString;

use engram_edge::{write_failure_receipt, Config};

#[tokio::main]
async fn main() {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let json = arguments.iter().any(|argument| argument == "--json");
    let result = match Config::parse(arguments) {
        Ok(config) => engram_edge::run(config).await,
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        write_failure_receipt(error, json);
        std::process::exit(1);
    }
}
