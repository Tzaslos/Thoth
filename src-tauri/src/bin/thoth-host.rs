use thoth_lib::remote_host::{run_host, HostCommand};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let command = match args.next().as_deref() {
        Some("--version") | Some("-V") => {
            println!("{}", thoth_lib::build_identity());
            return Ok(());
        }
        Some("serve") => HostCommand::Serve,
        Some("status") => HostCommand::Status,
        Some("clients") => HostCommand::Clients,
        Some("models") => HostCommand::Models,
        Some("allow-model") => HostCommand::AllowModel {
            model_id: args
                .next()
                .ok_or("usage: thoth-host allow-model <model-id>")?,
        },
        Some("disallow-model") => HostCommand::DisallowModel {
            model_id: args
                .next()
                .ok_or("usage: thoth-host disallow-model <model-id>")?,
        },
        Some("client-model") => {
            let client_id = args
                .next()
                .ok_or("usage: thoth-host client-model <client-id> <model-id> <on|off>")?;
            let model_id = args.next().ok_or("model ID is required")?;
            let allowed = match args.next().as_deref() {
                Some("on") => true,
                Some("off") => false,
                _ => return Err("model access state must be on or off".into()),
            };
            HostCommand::ClientModel {
                client_id,
                model_id,
                allowed,
            }
        }
        Some("capability") => {
            let client_id = args
                .next()
                .ok_or("usage: thoth-host capability <client-id> <capability> <on|off>")?;
            let capability = args.next().ok_or("capability is required")?;
            let enabled = match args.next().as_deref() {
                Some("on") => true,
                Some("off") => false,
                _ => return Err("capability state must be on or off".into()),
            };
            HostCommand::SetCapability {
                client_id,
                capability,
                enabled,
            }
        }
        Some("register") => {
            let name = args.collect::<Vec<_>>().join(" ");
            if name.is_empty() {
                return Err("usage: thoth-host register <display name>".into());
            }
            HostCommand::Register { name }
        }
        Some("revoke") => HostCommand::Revoke {
            client_id: args.next().ok_or("usage: thoth-host revoke <client-id>")?,
        },
        Some("rotate") => HostCommand::Rotate {
            client_id: args.next().ok_or("usage: thoth-host rotate <client-id>")?,
        },
        Some("--help") | Some("-h") | None => {
            println!("THOTH Remote AI Gateway\n\nUsage: thoth-host <serve|status|clients|models|allow-model|disallow-model|client-model|capability|register|revoke|rotate>\n\nserve: start the gateway in the foreground (Ctrl+C stops it)\nregister <name>: create an independent client credential (shown once)\nrevoke <id>: immediately disable and invalidate a client\nrotate <id>: issue a replacement credential (shown once)\nmodels: inspect downloaded local models and their remote allowlist status\nallow-model <model-id> / disallow-model <model-id>: manage host inference allowlist\nclient-model <client-id> <model-id> <on|off>: manage one client's model grant\ncapability <id> <capability> <on|off>: update one client capability grant\n\nEnvironment: THOTH_HOST_PORT (default 13307), THOTH_LEMONADE_ENDPOINT (default http://127.0.0.1:13305), THOTH_HOST_DATABASE_PATH");
            return Ok(());
        }
        Some(other) => return Err(format!("unknown command: {other}").into()),
    };
    run_host(command).await
}
