use std::process::ExitCode;

use engram_version::{ensure_protocol_compatible, BuildInfo};

fn usage() {
    eprintln!(
        "Usage:\n  engram version\n  engram version --json\n  engram version --check-protocol <SEMVER>"
    );
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [command] if command == "version" => {
            let info = BuildInfo::current();
            println!("Engram {}", info.build_version);
            println!("Git SHA: {}", info.git_sha);
            println!("Built: {}", info.build_timestamp);
            println!("EMP: {} ({})", info.emp_version, info.emp_stability);
            println!("Database schema: {}", info.database_schema_version);
            ExitCode::SUCCESS
        }
        [command, flag] if command == "version" && flag == "--json" => {
            println!("{}", BuildInfo::current().to_json());
            ExitCode::SUCCESS
        }
        [command, flag, peer] if command == "version" && flag == "--check-protocol" => {
            match ensure_protocol_compatible(peer) {
                Ok(version) => {
                    println!("compatible protocol version: {version}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::from(3)
                }
            }
        }
        [flag] if flag == "--help" || flag == "-h" => {
            usage();
            ExitCode::SUCCESS
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}
