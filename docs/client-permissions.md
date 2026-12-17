# MCP client permissions

## Register and connect

Open **MCP Management**, register a display name and select `stdio` or `Streamable HTTP`. The new client is enabled with no permissions. Grant only the data groups it needs.

For stdio, copy the stable client ID into the trusted local MCP launch configuration as `THOTH_MCP_CLIENT_ID`. Configure the registered `thoth-mcp.exe --stdio` executable. The identity relies on the local Windows user and its trusted application configuration, not the MCP client's reported name.

For HTTP, create a bearer credential from the client card and copy it immediately. The token cannot be read back from the desktop after dismissal. Configure the client to send `Authorization: Bearer <token>` to `http://127.0.0.1:13306/mcp`. Rotate or revoke credentials if the secret is lost or exposed. HTTP remains loopback-only.

## Permission groups

| Permission | Provides |
| --- | --- |
| `market.read` | Current prices, valuations, currencies, league and market overview, safe configuration resource |
| `market.history.read` | Price history, currency history and historical valuation conversion |
| `market.analytics.read` | Market trend and volatility calculations |
| `market.refresh` | Permission to request a refresh, subject to the global network mode and source grant |
| `sources.read` | Data source health |
| `collection.status.read` | Safe collection status and job summaries |

Permissions are independent. A missing or disabled permission denies the operation. Disabling a client immediately blocks its tools and HTTP tokens.

## Credential lifecycle

SQLite stores a SHA-256 hash and lifecycle metadata. The secret is generated with 256 bits of randomness and stored in Windows Credential Manager. It is displayed only at creation/rotation. Choose 30, 90 or 365 days, or no expiration, when creating or rotating a credential. Rotation invalidates existing credentials; revocation removes the OS credential and invalidates its hash. Expiry is enforced on every HTTP authentication request.
