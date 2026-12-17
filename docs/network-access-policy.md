# Network access policy

The MCP global network mode is separate from scheduled collection settings:

- **Disabled:** no AI initiated external requests.
- **Ask:** requests queue for desktop approval and expire after five minutes.
- **Approved sources:** only a client with an explicit source/operation grant may request the supported operation.

The only initial source grant is `poe_ninja / market_refresh`. The only operation is the fixed Rust collection workflow for the existing poe.ninja Path of Exile 2 economy API. League and category IDs must match currently supported records; a URL or HTTP request cannot be supplied by a client.

The source adapter enforces HTTPS, exact hostname and endpoint paths, public DNS addresses pinned to the request, redirects disabled, configured timeout, and a 4 MiB response cap. The MCP HTTP transport binds only to `127.0.0.1:13306` by default and checks origin and bearer identity on each request. Global and per-client refresh limits and the collector's existing bounded concurrency apply.

Scheduled market collection continues under the existing local collection settings even when AI network mode is Disabled. This preserves the established collector behavior and keeps the policy scoped to AI initiated requests.

Public listeners, Tailscale, arbitrary URLs, additional sources and central/hybrid deployment are deferred.
