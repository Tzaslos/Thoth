# Windows compatibility

## Support matrix

| Environment | Release position | Evidence required |
|---|---|---|
| Windows 11 x64 | Official initial target | Clean install, startup, audio, SQLite, Credential Manager, upgrade and uninstall on a clean Windows 11 x64 machine |
| Windows 10 x64, 22H2 | Conditional, security-support caveat | Same runtime checks on an updated installation; Windows 10 Home/Pro ended support October 14, 2025, so users need applicable ESU or another supported edition lifecycle |
| Windows ARM64 | Unsupported | No ARM64 build and end-to-end runtime test |
| macOS / Linux | Unsupported | No platform package or runtime test |
| Windows Server | Unsupported | No server compatibility test |

## Desktop prerequisites

Tauri 2 renders the Windows UI with Microsoft Edge WebView2. Windows 11 includes WebView2; the configured installer uses the Tauri WebView2 download bootstrapper when required. An offline machine without WebView2 may be unable to install or launch. The bootstrapper installs only this required rendering runtime. The app does not bundle a fixed WebView2 runtime.

The current Windows build uses the MSVC target. Tauri's build configuration defaults to static Visual C++ runtime linking; the final executable's runtime dependencies still need verification. Developers need Visual Studio C++ Build Tools with the Windows SDK and the Rust 1.88.0 MSVC toolchain. End users do not need those build tools.

## Hardware and model support

The desktop app does not require an NPU or dedicated GPU. It stores and analyzes collected data locally and may use an external inference backend. CPU-only, AMD GPU/Vulkan, AMD NPU/FastFlowLM, and MinisForum remote inference require separate runtime/device acceptance; THOTH does not depend on a specific inference backend. Model discovery and advertised labels are not proof of runtime success. Runtime test results and successful tool-calling probes are separate checks. Gemma must not be advertised as NPU-compatible solely because Lemonade lists it. The AMD NPU/FastFlowLM limitation is environment-specific.

## Independent subsystems

Assistant model selectors remain independent for reasoning, transcription, and speech generation. A failure in one provider must not be treated as evidence that the others work or fail. Remote clients need no local Lemonade process or downloaded model weights. A host uses a separate `thoth-host.exe` and local Lemonade service.

Audio capture/playback, Windows microphone permissions, WebView2 version, Credential Manager, SQLite locking, and Tailscale are release-gate checks. Results that have not been run on a clean test environment remain marked pending in the completion report.
