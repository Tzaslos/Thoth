# Remote AI client registration

First add each selected model to the host-wide allowlist, then grant it per client. On the host, create one identity per THOTH installation:

```powershell
thoth-host.exe register "Ruben Main PC"
```

The CLI displays a client ID and a high-entropy credential once. Copy both to the intended machine using a private channel. Do not commit or log the credential. Host storage contains only its SHA-256 hash. The client stores the credential in Windows Credential Manager; the HTTPS endpoint and client ID are stored in that client's THOTH SQLite settings.

In **Assistant Settings → AI connection mode**, choose **Remote THOTH AI Host**, enter the host's HTTPS MagicDNS origin, client ID and credential, then use **Test remote connection**. Refresh models after the connection test. Only downloaded models that the host administrator has explicitly allowed and that match their effective recipe/deployment are returned.

Use `thoth-host.exe clients` to inspect registry metadata. Use `thoth-host.exe client-model <client-id> <model-id> on` to grant a model; use `... off` to remove it. New clients start with no model grants and only `model.read` and `inference.chat`; separately enable `inference.transcription` and `inference.tts` if that client needs speech. Set per-client capabilities with `thoth-host.exe capability <client-id> <model.read|inference.chat|inference.transcription|inference.tts> <on|off>`. Use `thoth-host.exe rotate <client-id>` to replace a credential; the old credential stops working immediately. Use `thoth-host.exe revoke <client-id>` to disable one client without affecting the others. Remove the old credential from that client in Assistant Settings and store the replacement there. Each client retains its own conversations and local tool permissions.

Supported capability names are `model.read`, `inference.chat`, `inference.transcription` and `inference.tts`. Never grant shell, filesystem, database or host-administration access to a remote client.
