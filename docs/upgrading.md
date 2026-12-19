# Upgrading THOTH

THOTH uses a stable application identifier and stores its database in the current Windows user's application-data directory. Ordinary upgrades must retain that directory and the user's Windows Credential Manager entries. SQLx applies pending migrations in order when the application starts; it records completed versions and checksums in `_sqlx_migrations`.

## Before upgrading

1. Close THOTH and any `thoth-service` process using the same database.
2. Create and verify a database backup using [the backup and restore procedure](backup-and-restore.md).
3. Keep the backup outside the installation directory. It contains market history, watchlists, conversations, settings, and other local records, but not Windows Credential Manager secrets.
4. Download the installer and verify its SHA-256 checksum.

## Install the upgrade

Run the same installer type used for the existing installation where possible. Do not uninstall first unless troubleshooting requires it. Installing to a different Windows user creates a separate app-data directory and credential store; it does not migrate another profile's credentials.

## First launch after upgrade

Start THOTH and allow SQLx migrations to finish. For the Phase 12 remote AI physical acceptance candidate, confirm **Help & About → Build information** shows `v0.1.1-beta.1`. Do not delete, replace, or rename the existing database to work around a migration error. Confirm that market observations, historical prices, currency rates, watchlists, alerts, conversation history, assistant preferences, appearance settings and remote-client settings remain present. Credentials are held in Windows Credential Manager and are not in the database backup. If credentials are absent after a profile change, configure them again under **AI Settings**.

## Rollback

If the new build cannot start or data is missing, close every THOTH process and use a verified pre-upgrade backup. Restore instructions are in [backup and restore](backup-and-restore.md). Keep the pre-upgrade copy until the upgraded installation has been checked.

Automatic updates are not enabled. Install updates manually from a verified release package.
