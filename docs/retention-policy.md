# Historical snapshot retention

Retention defaults to unlimited. Users may configure a number of days, months, or years (1–3650) in Settings. Month/year cutoffs use SQLite calendar modifiers.

The preview displays separate counts for price and currency snapshots older than the current cutoff. It does not delete data. The user must choose cleanup and accept a confirmation dialog. A confirmed cleanup recalculates the cutoff and deletes only `market_price_snapshots` and `currency_rate_snapshots` in one transaction, then writes an auditable `retention_cleanup` collection log. Current valuations, jobs, settings, source configuration, and other tables are untouched.

Changing policy only changes future cleanup scope; there is no automatic background deletion. Unlimited retention has no cleanup cutoff and disables cleanup.
