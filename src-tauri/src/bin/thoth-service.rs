use std::path::{Path, PathBuf};
use thoth_lib::ServiceMode;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = match std::env::args().nth(1).as_deref() {
        Some("--version") | Some("-V") => {
            println!("{}", thoth_lib::build_identity());
            return Ok(());
        }
        Some("--backup") => {
            let directory = std::env::args()
                .nth(2)
                .map(PathBuf::from)
                .ok_or("usage: thoth-service --backup <destination-directory>")?;
            let receipt = thoth_lib::backup_default_database(&directory).await?;
            println!("{}", serde_json::to_string_pretty(&receipt)?);
            return Ok(());
        }
        Some("--verify-backup") => {
            let path = std::env::args()
                .nth(2)
                .map(PathBuf::from)
                .ok_or("usage: thoth-service --verify-backup <backup.sqlite3>")?;
            let checksum = thoth_lib::verify_database_backup(&path).await?;
            println!("Backup is valid. SHA-256: {checksum}");
            return Ok(());
        }
        Some("--restore") => {
            let mut args = std::env::args().skip(2);
            let source = args
                .next()
                .map(PathBuf::from)
                .ok_or("usage: thoth-service --restore <backup.sqlite3> --confirm-overwrite [--backup-directory <dir>]")?;
            let options = args.collect::<Vec<_>>();
            let confirmed = options.iter().any(|value| value == "--confirm-overwrite");
            let directory = options
                .windows(2)
                .find(|pair| pair[0] == "--backup-directory")
                .map(|pair| PathBuf::from(&pair[1]))
                .or_else(|| std::env::var_os("THOTH_BACKUP_DIRECTORY").map(PathBuf::from))
                .or_else(|| {
                    thoth_lib::config::independent_database_path()
                        .ok()
                        .and_then(|path| path.parent().map(Path::to_path_buf))
                        .map(|path| path.join("backups"))
                })
                .ok_or("set --backup-directory or THOTH_BACKUP_DIRECTORY")?;
            let receipt =
                thoth_lib::restore_default_database(&source, &directory, confirmed).await?;
            println!(
                "Restore complete. Pre-restore recovery backup: {} (SHA-256 {})",
                receipt.path.display(),
                receipt.sha256
            );
            return Ok(());
        }
        Some("--once") => ServiceMode::Once,
        Some("--live-check") => ServiceMode::LiveCheck,
        Some("--help") | Some("-h") => {
            println!("THOTH collection and database maintenance service\n\nUsage: thoth-service [--once|--live-check]\n       thoth-service --backup <destination-directory>\n       thoth-service --verify-backup <backup.sqlite3>\n       thoth-service --restore <backup.sqlite3> --confirm-overwrite [--backup-directory <dir>]\n\nNo argument runs scheduled collection until Ctrl+C. Close THOTH and other processes using the database before restore. A pre-restore backup is created automatically.");
            return Ok(());
        }
        Some(argument) => return Err(format!("unknown argument: {argument}").into()),
        None => ServiceMode::Scheduled,
    };
    thoth_lib::run_service(mode).await
}
