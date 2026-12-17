use thoth_lib::ServiceMode;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = match std::env::args().nth(1).as_deref() {
        Some("--once") => ServiceMode::Once,
        Some("--live-check") => ServiceMode::LiveCheck,
        Some("--help") | Some("-h") => {
            println!("THOTH collection service\n\nUsage: thoth-service [--once|--live-check]\n\nNo argument runs scheduled collection until Ctrl+C.");
            return Ok(());
        }
        Some(argument) => return Err(format!("unknown argument: {argument}").into()),
        None => ServiceMode::Scheduled,
    };
    thoth_lib::run_service(mode).await
}
