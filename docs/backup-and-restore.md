# Backup and restore

A database backup is a SQLite database, not a copy of the main `.sqlite3` file while THOTH is running. The live database uses WAL mode; copying only its main file can omit committed data held in the write-ahead log. Backups must be made through SQLite's consistent backup operation, then pass `PRAGMA integrity_check` before they are accepted.

Backups include market observations and history, currency rates, watchlists, alerts, conversations, assistant settings, appearance settings, application preferences, and migration history. They do not include Windows Credential Manager secrets, Lemonade model weights, or Tailscale state. Credentials may need to be configured again if the Windows user profile or credential store changes.

## Create and verify backups

Use the `thoth-service.exe` maintenance commands. THOTH and any other processes using its database must be closed before running them. A backup command opens the database, creates a timestamped consistent backup, verifies SQLite integrity, foreign keys, and migration history, and writes a SHA-256 sidecar. Never write a backup over an existing file silently. Store backups on a user-selected local or removable destination with sufficient free space; protect them using the destination's Windows account and device security.

```powershell
.\thoth-service.exe --backup "E:\THOTH Backups"
.\thoth-service.exe --verify-backup "E:\THOTH Backups\THOTH-backup-<timestamp>.sqlite3"
```

The default THOTH database is under `%APPDATA%\com.thoth.market-intelligence`. The backup command uses the active application database path. The host registry database is separate and is not included in this backup.

To restore, close THOTH and every service or MCP process using its database. The service validates the backup before touching the live database, preserves a pre-restore rollback copy in the specified backup directory, stages the replacement in the database directory, and restores the previous database files if opening/migration fails. Restore requires the explicit `--confirm-overwrite` flag. The pre-restore rollback copy receives its own SHA-256 sidecar. Do not restore while any THOTH process is running. Do not copy credentials into the backup.

```powershell
.\thoth-service.exe --restore "E:\THOTH Backups\THOTH-backup-<timestamp>.sqlite3" `
  --confirm-overwrite --backup-directory "E:\THOTH Backups"
```

This feature currently has no in-app backup UI. Preserve the command output and verify the restored database by launching THOTH only after the operation finishes.

## Current implementation status

Command behavior and automated restore-cycle verification are tracked in `docs/phase-12-completion-report.md`. Clean-profile manual restore acceptance remains a release gate. Never use a raw file copy of an active WAL database as a backup.
