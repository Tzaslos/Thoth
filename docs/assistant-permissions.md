# Assistant permissions

The assistant identity is inserted by migration 0007 and constructed only by trusted Rust code: `thoth-desktop-assistant` with `desktop` transport. The database primary key and CHECK constraints prevent registering alternate desktop identities. The model never supplies an identity, permission, or client registration.

Every tool call is passed to `PermissionService::authorize`. Initial assistant permissions are limited to `market.read`, `market.history.read`, `market.analytics.read`, `sources.read`, and `collection.status.read`. The executor maps each exposed tool to the appropriate permission and uses existing THOTH Analytics, Conversion, Dashboard, Database, and collection-status services.

The assistant tool registry does not expose market refresh, arbitrary HTTP, filesystem or shell access, code execution, permission changes, credential reads, or MCP client administration. Collection status diagnostics are redacted. Assistant authorization decisions are recorded in `network_audit` under the fixed identity. Existing MCP client permissions and network refresh approval behavior remain unchanged.
