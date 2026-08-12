use std::{env, fs, path::PathBuf, process::ExitCode};

use engram_property_tests::{run, Profile, RunConfig, RunStatus};
use serde_json::Value;

fn main() -> ExitCode {
    let config = match parse() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("property runner failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let report_dir = config.report_dir.clone();
    match run(config) {
        Ok(receipt) => {
            println!("property run staged with status {:?}", receipt.status());
            if receipt.status() == RunStatus::PropertyFailure {
                print_counterexample_guidance(&report_dir);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("property runner failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_counterexample_guidance(report_dir: &std::path::Path) {
    let Ok(bytes) = fs::read(report_dir.join("counterexample.json")) else {
        return;
    };
    let Ok(Value::Object(counterexample)) = serde_json::from_slice::<Value>(&bytes) else {
        return;
    };
    println!(
        "counterexample={}",
        report_dir.join("counterexample.json").display()
    );
    for key in ["reproduction_command", "promotion_path"] {
        if let Some(Value::String(value)) = counterexample.get(key) {
            println!("{key}={value}");
        }
    }
}

fn parse() -> Result<RunConfig, engram_property_tests::HarnessError> {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    let value = |flag: &str| {
        arguments
            .windows(2)
            .find(|pair| pair[0] == flag)
            .map(|pair| pair[1].clone())
            .ok_or_else(|| engram_property_tests::HarnessError(format!("missing {flag}")))
    };
    let profile = match value("--profile")?.as_str() {
        "smoke" => Profile::Smoke,
        "nightly" => Profile::Nightly,
        _ => {
            return Err(engram_property_tests::HarnessError(
                "invalid --profile".to_owned(),
            ))
        }
    };
    let cases = value("--cases")?
        .parse::<u64>()
        .map_err(|_| engram_property_tests::HarnessError("invalid --cases".to_owned()))?;
    let seed_text = value("--seed")?;
    if seed_text.len() != 64
        || !seed_text
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err(engram_property_tests::HarnessError(
            "--seed must be lowercase 64-hex".to_owned(),
        ));
    }
    let mut seed = [0_u8; 32];
    for (index, byte) in seed.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&seed_text[index * 2..index * 2 + 2], 16)
            .map_err(|_| engram_property_tests::HarnessError("invalid --seed".to_owned()))?;
    }
    Ok(RunConfig {
        profile,
        cases,
        seed,
        report_dir: PathBuf::from(value("--report-dir")?),
    })
}
