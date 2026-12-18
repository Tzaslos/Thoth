# Tailscale connectivity

## Connection path

`THOTH client → HTTPS MagicDNS endpoint → Tailscale Serve → 127.0.0.1:13307 THOTH gateway → 127.0.0.1:13305 Lemonade`

Serve is tailnet-private HTTPS with a Tailscale-provisioned certificate. Funnel is the separate public-internet exposure feature; THOTH must use Serve, not Funnel. Do not forward router ports or bind the gateway/Lemonade listener to a LAN or public interface.

With the current Tailscale CLI, start Serve against the running loopback service with:

```powershell
tailscale serve --bg 13307
tailscale serve status
```

Confirm the hostname is reachable as `https://<host>.<tailnet>.ts.net`, and that certificate validation succeeds. Configure that exact HTTPS origin in THOTH Assistant Settings. THOTH rejects plain HTTP for remote endpoints and does not disable TLS validation.

## Same-tailnet devices

Keep the existing tailnet membership. Use the tailnet access policy's grants to allow the intended client devices/users to reach only the host service port. Do not grant access to unrelated host ports. Review [Tailscale access-control policy](https://tailscale.com/docs/features/access-control) and its [grant examples](https://tailscale.com/docs/reference/examples/grants).

## Cross-tailnet shared devices

For a client on a separate tailnet, use Tailscale's device-sharing flow to share the host node with the named Tailscale user. The recipient must accept the invitation. They do not need to join the owner's entire tailnet. Apply and respect the sharing model's quarantine and access-control policy; separately register that THOTH installation with its own gateway credential. Review [Tailscale sharing](https://tailscale.com/docs/features/sharing).

Serve protects network transport and tailnet reachability; THOTH client credentials and capability/model grants provide a second, independent authorization layer. Revoking either layer blocks that path. THOTH does not configure Serve, sharing invitations, grants, Funnel or firewall rules automatically.
