# Known limitations

- The user reports successful Tailscale transport and HTTPS gateway reachability from the gaming PC, HTTP 401 for unauthenticated requests, and successful client registration plus host/client model and capability grants. Authenticated app-side discovery and inference, tool execution, Whisper/Kokoro, separate-tailnet access, concurrency, rotation/revocation and restart recovery still require actual-device evidence.
- Before this correction, AI connection settings were only available inside generic Settings and were not exposed as a direct navigation destination. The exact previous gaming-PC build could not be identified because it did not show a source commit or release designation.
- No clean Windows 11 or Windows 10 installer installation, upgrade, uninstall, or full backup/restore cycle is claimed until recorded in the Phase 12 report.
- Windows 10 Home/Pro reached end of support on October 14, 2025. Windows 10 is conditional on an applicable maintained lifecycle and security updates.
- Windows ARM64, macOS, Linux, and Windows Server are not release targets.
- Local inference depends on Lemonade, downloaded models and their selected runtime/backend. AMD NPU/FastFlowLM behavior may vary by environment. Model listings/capability labels do not guarantee runtime success.
- CPU-only, AMD Vulkan, NPU and remote hardware paths have not all been exercised in this environment.
- WebView2 is a system prerequisite; an installer may need internet to acquire the supported bootstrapper runtime if it is absent.
- Code signing is currently unavailable in the build environment; test packages are unsigned and will show publisher/SmartScreen warnings. Do not treat them as publicly trusted production installers.
- Automatic updates are not provided. Upgrades are manual.
- The production Vite bundle is about 882 kB minified, above Vite's 500 kB advisory threshold; the build succeeds, and gzip output is about 252 kB.
- External market observations depend on poe.ninja availability and freshness. THOTH does not promise transaction prices or collection uptime.
- The host administrator configures Tailscale Serve and access policy. THOTH never configures Funnel, router forwarding, or public Lemonade listeners.
