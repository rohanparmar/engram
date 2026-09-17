#![forbid(unsafe_code)]

use std::io::{Read as _, Write as _};

use engram_inspector_api::swarm::launch;

#[tokio::main]
async fn main() {
    if let Err(error) = Box::pin(run()).await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 1
        || !matches!(
            args[0].as_str(),
            "prepare" | "bind" | "serve" | "db-provision"
        )
    {
        return Err(
            "usage: engram-swarm prepare|bind|serve|db-provision (private JSON on stdin)".into(),
        );
    }
    let mut input = Vec::new();
    std::io::stdin().take(2_097_153).read_to_end(&mut input)?;
    if args[0] == "db-provision" {
        let output = engram_hub::mission::local_database::provision_json(&input).await?;
        std::io::stdout().write_all(&output)?;
        std::io::stdout().write_all(b"\n")?;
        return Ok(());
    }
    if args[0] == "serve" {
        Box::pin(launch::serve_json(&input, |ready| {
            let mut output = std::io::stdout().lock();
            output.write_all(ready)?;
            output.write_all(b"\n")?;
            output.flush()
        }))
        .await?;
        return Ok(());
    }
    let output = if args[0] == "prepare" {
        launch::prepare_json(&input)?
    } else {
        launch::bind_json(&input).await?
    };
    std::io::stdout().write_all(&output)?;
    std::io::stdout().write_all(b"\n")?;
    Ok(())
}
