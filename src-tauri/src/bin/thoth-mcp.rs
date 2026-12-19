use thoth_lib::{run_mcp, McpMode};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = match std::env::args().nth(1).as_deref() {
        Some("--version") | Some("-V") => {
            println!("{}", thoth_lib::build_identity());
            return Ok(());
        }
        Some("--stdio") => McpMode::Stdio,
        Some("--http") => {
            let port = std::env::var("THOTH_MCP_PORT")
                .ok()
                .map(|value| value.parse::<u16>())
                .transpose()?;
            McpMode::Http {
                port: port.unwrap_or(13306),
            }
        }
        Some("--help") | Some("-h") => {
            println!("THOTH MCP server\n\nUsage: thoth-mcp --stdio | --http\n\nHTTP listens on 127.0.0.1:13306 by default. Set THOTH_MCP_PORT to change the local port.");
            return Ok(());
        }
        Some(argument) => return Err(format!("unknown argument: {argument}").into()),
        None => return Err("choose --stdio or --http".into()),
    };
    run_mcp(mode).await
}
