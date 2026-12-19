use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::{config, db::Database};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupReceipt {
    pub path: PathBuf,
    pub created_at: String,
    pub sha256: String,
}

pub async fn create_backup(
    database_path: &Path,
    backup_directory: &Path,
) -> Result<BackupReceipt, Box<dyn std::error::Error>> {
    let database = Database::connect(database_path).await?;
    create_backup_from_database(&database, backup_directory).await
}

async fn create_backup_from_database(
    database: &Database,
    backup_directory: &Path,
) -> Result<BackupReceipt, Box<dyn std::error::Error>> {
    fs::create_dir_all(backup_directory)?;
    let created = OffsetDateTime::now_utc();
    let created_at = created.format(&Rfc3339)?;
    let filename_stamp = created_at.replace(':', "-");
    let path = backup_directory.join(format!("THOTH-backup-{filename_stamp}.sqlite3"));
    database.backup_into(&path).await?;
    verify_database_file(&path).await?;
    let sha256 = digest_file(&path)?;
    let checksum_path = checksum_path(&path);
    let mut checksum = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&checksum_path)?;
    writeln!(
        checksum,
        "{sha256}  {}",
        path.file_name().unwrap_or_default().to_string_lossy()
    )?;
    checksum.sync_all()?;
    Ok(BackupReceipt {
        path,
        created_at,
        sha256,
    })
}

pub async fn verify_backup(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    verify_database_file(path).await?;
    let actual = digest_file(path)?;
    let sidecar = checksum_path(path);
    if sidecar.exists() {
        let expected = fs::read_to_string(sidecar)?
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if expected.len() != 64 || expected != actual {
            return Err(invalid("backup SHA-256 checksum does not match").into());
        }
    }
    Ok(actual)
}

pub async fn restore_backup(
    database_path: &Path,
    backup_path: &Path,
    backup_directory: &Path,
    confirmed: bool,
) -> Result<BackupReceipt, Box<dyn std::error::Error>> {
    if !confirmed {
        return Err(invalid("restore requires explicit --confirm-overwrite").into());
    }
    if same_existing_file(database_path, backup_path)? {
        return Err(invalid("restore source must not be the live database").into());
    }
    verify_backup(backup_path).await?;

    let current = Database::connect(database_path).await?;
    let rollback = create_backup_from_database(&current, backup_directory).await?;
    current.close().await;

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let filename = database_path
        .file_name()
        .ok_or_else(|| invalid("live database path must have a filename"))?;
    let stage = database_path.with_file_name(format!(
        "{}.restore-stage-{}-{now}",
        filename.to_string_lossy(),
        std::process::id()
    ));
    copy_new_file(backup_path, &stage)?;
    if let Err(error) = verify_backup(&stage).await {
        let _ = fs::remove_file(&stage);
        return Err(error);
    }

    let held = database_path.with_file_name(format!(
        "{}.restore-previous-{}-{now}",
        filename.to_string_lossy(),
        std::process::id()
    ));
    let moved = move_database_set(database_path, &held)?;
    if let Err(error) = fs::rename(&stage, database_path) {
        rollback_database_set(&moved);
        let _ = fs::remove_file(&stage);
        return Err(error.into());
    }

    match Database::connect(database_path).await {
        Ok(restored) => {
            restored.close().await;
            for (previous, _) in moved {
                let _ = fs::remove_file(previous);
            }
            Ok(rollback)
        }
        Err(error) => {
            remove_database_set(database_path);
            rollback_database_set(&moved);
            Err(error.into())
        }
    }
}

pub async fn backup_default_database(
    backup_directory: &Path,
) -> Result<BackupReceipt, Box<dyn std::error::Error>> {
    create_backup(&config::independent_database_path()?, backup_directory).await
}

pub async fn restore_default_database(
    backup_path: &Path,
    backup_directory: &Path,
    confirmed: bool,
) -> Result<BackupReceipt, Box<dyn std::error::Error>> {
    restore_backup(
        &config::independent_database_path()?,
        backup_path,
        backup_directory,
        confirmed,
    )
    .await
}

async fn verify_database_file(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if !path.is_file() {
        return Err(invalid("backup file does not exist").into());
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .foreign_keys(true);
    let mut connection = SqliteConnection::connect_with(&options).await?;
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&mut connection)
        .await?;
    if integrity != "ok" {
        return Err(invalid("SQLite integrity check failed").into());
    }
    let foreign_key_errors = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&mut connection)
        .await?;
    if !foreign_key_errors.is_empty() {
        return Err(invalid("SQLite foreign-key check failed").into());
    }
    let migrations: Vec<(i64, bool)> =
        sqlx::query_as("SELECT version, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&mut connection)
            .await?;
    let expected: Vec<i64> = crate::db::MIGRATOR
        .iter()
        .map(|migration| migration.version)
        .collect();
    let applied: Vec<i64> = migrations
        .iter()
        .filter_map(|(version, success)| success.then_some(*version))
        .collect();
    if migrations.iter().any(|(_, success)| !success)
        || applied.len() > expected.len()
        || applied != expected[..applied.len()]
    {
        return Err(invalid("backup migration history is incomplete or unsupported").into());
    }
    connection.close().await?;
    Ok(())
}

fn digest_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn checksum_path(database_path: &Path) -> PathBuf {
    let mut value = database_path.as_os_str().to_owned();
    value.push(".sha256");
    PathBuf::from(value)
}

fn copy_new_file(source: &Path, destination: &Path) -> io::Result<()> {
    let mut input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    io::copy(&mut input, &mut output)?;
    output.sync_all()
}

fn sidecars(path: &Path) -> [PathBuf; 2] {
    [with_suffix(path, "-wal"), with_suffix(path, "-shm")]
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_owned();
    value.push(suffix);
    PathBuf::from(value)
}

fn move_database_set(source: &Path, destination: &Path) -> io::Result<Vec<(PathBuf, PathBuf)>> {
    let mut moved = Vec::new();
    let files = std::iter::once(source.to_path_buf()).chain(sidecars(source));
    for (index, file) in files.enumerate() {
        if !file.exists() {
            continue;
        }
        let target = if index == 0 {
            destination.to_path_buf()
        } else {
            with_suffix(destination, if index == 1 { "-wal" } else { "-shm" })
        };
        if let Err(error) = fs::rename(&file, &target) {
            rollback_database_set(&moved);
            return Err(error);
        }
        moved.push((file, target));
    }
    Ok(moved)
}

fn rollback_database_set(moved: &[(PathBuf, PathBuf)]) {
    for (source, held) in moved.iter().rev() {
        let _ = fs::rename(held, source);
    }
}

fn remove_database_set(path: &Path) {
    let _ = fs::remove_file(path);
    for sidecar in sidecars(path) {
        let _ = fs::remove_file(sidecar);
    }
}

fn same_existing_file(left: &Path, right: &Path) -> io::Result<bool> {
    if !left.exists() || !right.exists() {
        return Ok(false);
    }
    Ok(left.canonicalize()? == right.canonicalize()?)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::{create_backup_from_database, restore_backup, verify_backup};
    use crate::db::Database;
    use std::{
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temporary_directory(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("thoth-{label}-{}-{unique}", std::process::id()))
    }

    fn cleanup_directory(path: &PathBuf) {
        for _ in 0..10 {
            match std::fs::remove_dir_all(path) {
                Ok(()) => return,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
        }
        // SQLite may keep a Windows WAL/SHM handle alive until the test process exits.
        // The backup and restore assertions happen before this best-effort temp cleanup.
        let _ = std::fs::remove_dir_all(path);
    }

    #[tokio::test]
    async fn backup_is_wal_consistent_checksummed_and_restorable_with_rollback_copy() {
        let directory = temporary_directory("backup-restore");
        std::fs::create_dir_all(&directory).unwrap();
        let database_path = directory.join("live.sqlite3");
        let backup_directory = directory.join("backups");
        let database = Database::connect(&database_path).await.unwrap();
        database
            .set_setting("restore_fixture", "before")
            .await
            .unwrap();
        let receipt = create_backup_from_database(&database, &backup_directory)
            .await
            .unwrap();
        assert_eq!(verify_backup(&receipt.path).await.unwrap(), receipt.sha256);
        database
            .set_setting("restore_fixture", "after")
            .await
            .unwrap();
        database.close().await;
        drop(database);

        let rollback = restore_backup(&database_path, &receipt.path, &backup_directory, true)
            .await
            .unwrap();
        assert_ne!(rollback.path, receipt.path);
        assert!(rollback.path.exists());
        let restored = Database::connect(&database_path).await.unwrap();
        assert_eq!(
            restored
                .setting("restore_fixture")
                .await
                .unwrap()
                .as_deref(),
            Some("before")
        );
        restored.close().await;
        drop(restored);
        cleanup_directory(&directory);
    }

    #[tokio::test]
    async fn restore_requires_confirmation_and_rejects_corrupted_backup() {
        let directory = temporary_directory("backup-reject");
        std::fs::create_dir_all(&directory).unwrap();
        let database_path = directory.join("live.sqlite3");
        let backup_directory = directory.join("backups");
        let database = Database::connect(&database_path).await.unwrap();
        database
            .set_setting("restore_fixture", "keep")
            .await
            .unwrap();
        let receipt = create_backup_from_database(&database, &backup_directory)
            .await
            .unwrap();
        database.close().await;
        drop(database);

        assert!(
            restore_backup(&database_path, &receipt.path, &backup_directory, false)
                .await
                .is_err()
        );
        let corrupt = directory.join("corrupt.sqlite3");
        std::fs::write(&corrupt, b"not sqlite").unwrap();
        assert!(verify_backup(&corrupt).await.is_err());
        let unchanged = Database::connect(&database_path).await.unwrap();
        assert_eq!(
            unchanged
                .setting("restore_fixture")
                .await
                .unwrap()
                .as_deref(),
            Some("keep")
        );
        unchanged.close().await;
        drop(unchanged);
        cleanup_directory(&directory);
    }
}
