# Collection engine

The shared Rust collection service powers manual and scheduled collection from both Tauri and the `thoth-service` executable. It can run while the desktop is closed and uses the same local database path. The service executable supports scheduled operation until Ctrl+C, one configured cycle (`--once`), and a controlled live integration check (`--live-check`).

Each cycle discovers leagues, preserves known leagues if discovery returns an empty list, applies selected league settings (empty means the first API-returned league), and processes enabled categories. Category requests are bounded by the configured concurrency, capped at two. A league job is protected against duplicate concurrent runs. Each category's database writes are transactional and repeated collection upserts current rows.

The source can be disabled; automatic scheduling can independently be disabled while manual runs remain available. Default interval is 60 minutes. Interval range is 60 to 1440 minutes, request timeout 3 to 120 seconds, concurrency one or two, and retry limit one to five. Contact information is optional. Timeout, retry, and contact values are applied when the source client is initialized at process startup; restart the desktop/service after changing them. Schedule and enablement changes are loaded at the next scheduler cycle, after its current wait finishes.

Job status records completed, partial, failed, or cancelled outcomes. Category 404 is logged as unavailable. Other category failures do not discard successful categories; they produce partial health when a cycle also succeeded. Source health and recent job/log records are available via typed Tauri commands. Application exit cancels active collection work. Startup marks jobs left running for more than five minutes as failed, preserving diagnostic history.

HTTP cache validators and bodies persist locally. The client returns fresh cached responses before making a request, and uses conditional requests after expiry. See [market data sources](market-data-sources.md). No request is made from TypeScript.

Known operational constraint: when the desktop and independent service are both open against the same database, SQLite serializes writes and the per-league active-job guard prevents duplicate jobs. Avoid running multiple service instances for predictable scheduling.
