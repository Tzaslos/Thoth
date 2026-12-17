# Security and network audit logging

The Rust permission service records registration, enable/disable, permission and source-grant changes; authentication outcomes; protected tool permission decisions; approval transitions; and AI refresh decisions and queue results.

Records include client ID when known, transport, operation, source, league and categories where applicable, decision, approval ID, duration and safe failure classification. Authentication secrets, bearer tokens, request headers, API credentials, passwords and full private configuration are never written to audit rows.

The desktop displays the latest 200 events and approval history. `security_audit_retention_days` defaults to 90 and accepts 7 through 3650 days. Expired audit events are pruned on database startup; recent security events are retained. Database migration 0005 adds indexes for time, source, operation, approval expiry and client lookup.
