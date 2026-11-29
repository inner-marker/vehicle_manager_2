# Running the server on the internet

*Phase 6 milestone 4 (sub-plan 04 §5.2; decision #091). For a server that anyone on the internet can reach, such as a VPS.*

> **Tailscale is the recommended setup,** and the one this project runs (`docs/deploying-nas.md`). With it, only your own devices can reach the server at all, so there's nothing on the internet to attack. Use this guide only if the server must be reachable without Tailscale. You then look after a public machine: its firewall, its updates, and its logs.

What the server does for itself either way (sub-plan 04 §5.1):
- **Rate limits** on every API request: 300 a minute (bursts of 100) per account, or per address before signing in; signing in, setup, recovery, entering a mode, and the Admin-mode PIN 10 a minute per address. Over a limit: 429 with `Retry-After`.
- **Lockouts:** 5 wrong passwords, PINs, or codes in 15 minutes lock the username, and the address, for 15 minutes, then 30, 1 hour, … up to a day. They're kept in the database, so a restart doesn't clear them.
- **One fixed log line per failure** for fail2ban or CrowdSec (below).

What it needs from you: HTTPS in front of it, a firewall, banning at the network edge, protection from floods, and updates.

## 1. Caddy in front, with HTTPS

[Caddy](https://caddyserver.com) gets and renews the TLS certificate by itself. Point a DNS name (here `vehicles.example.com`) at the machine first.

The folder on the machine:

```
/srv/vehiclemanager/
├── compose.yaml      the file below
├── Caddyfile         the file below
├── .env              from deploy/.env.example
├── data/             the server's /data (owned by the user it runs as)
└── caddy/            Caddy's certificates and settings
```

`compose.yaml`:

```yaml
name: vehiclemanager

services:
  vehiclemanager:
    image: ghcr.io/inner-marker/vehicle_manager_2:${VEHICLEMANAGER_IMAGE_TAG:?set VEHICLEMANAGER_IMAGE_TAG in .env}
    container_name: vehiclemanager
    restart: unless-stopped
    user: "${VEHICLEMANAGER_UID:?set VEHICLEMANAGER_UID in .env}:${VEHICLEMANAGER_GID:?set VEHICLEMANAGER_GID in .env}"
    # No `ports:`: only Caddy reaches it, over the Compose network.
    environment:
      VEHICLEMANAGER_PROXY_HOPS: ${VEHICLEMANAGER_PROXY_HOPS:-}
      VEHICLEMANAGER_SNAPSHOT_DIR: ${VEHICLEMANAGER_SNAPSHOT_DIR:-}
      VEHICLEMANAGER_GEODATA_FILE: ${VEHICLEMANAGER_GEODATA_FILE:-}
    volumes:
      - ./data:/data
    read_only: true
    tmpfs:
      - /tmp:size=16m
    cap_drop:
      - ALL
    security_opt:
      - no-new-privileges:true

  caddy:
    image: caddy:2
    container_name: vehiclemanager-caddy
    restart: unless-stopped
    ports:
      - "443:443"
      - "443:443/udp"
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile:ro
      - ./caddy/data:/data
      - ./caddy/config:/config
```

`Caddyfile`:

```
vehicles.example.com {
	reverse_proxy vehiclemanager:8080
}
```

In `.env`:
- `VEHICLEMANAGER_IMAGE_TAG`: a release, e.g. `0.2.0` (never `dev` or a milestone image on a public server).
- `VEHICLEMANAGER_PROXY_HOPS`: **empty** (1 proxy: Caddy). Caddy replaces any `X-Forwarded-For` the visitor sends with the address it really heard from, so the server's limits see real addresses. Set **2** only with Cloudflare in front (section 4).
- Email (optional): as on the NAS (`docs/deploying-nas.md`, "Email"), with `VEHICLEMANAGER_BASE_URL=https://vehicles.example.com`: copy the `VEHICLEMANAGER_SMTP_*` and `VEHICLEMANAGER_BASE_URL` lines and the password file's mount from `deploy/compose.yaml` into the `vehiclemanager` service above.
- `VEHICLEMANAGER_PROJECT_NAME`, `VEHICLEMANAGER_INSTANCE`, `VEHICLEMANAGER_HOST_PORT`, and `VEHICLEMANAGER_TEST_MINUTES` aren't used here.

Then `sudo docker compose up -d`, and **create the first Admin at once** (`docs/deploying-nas.md`, step 6: the setup code is in the server's log). Check the log shows real addresses: a failed sign-in's `auth-failure client=…` should be your own public address, not `172.…` or `direct`.

Port 80 isn't needed: Caddy gets its certificate over 443 (the TLS-ALPN challenge). Open it only if you want `http://` addresses typed by hand to redirect (add `- "80:80"`).

## 2. A firewall: only HTTPS

Open **443** (TCP, and UDP for HTTP/3), plus SSH for yourself; close everything else.

- **Use the provider's firewall** (the VPS's "cloud firewall" or security group) if it has one: it sits outside the machine, and Docker can't get around it.
- **On the machine, Docker gets around `ufw`:** a published port is open whatever `ufw` says. That's why only Caddy publishes a port above, and the server publishes none.
- **SSH:** keys only (`PasswordAuthentication no`), and from your own addresses if you can. Better still, SSH over Tailscale, with port 22 closed to the internet.

## 3. Banning addresses: fail2ban

Each wrong password, PIN, setup code, or recovery code logs one line, at `warn`, always in this form:

```
auth-failure client=203.0.113.7 user=jordan
```

`user=-` when there's no username (a setup or recovery code); `client=direct` when the request didn't come through the expected proxies. In the server's log file, `data/logs/current.jsonl`, each line is JSON:

```
{"time_ms":1764351000123,"level":"warn","area":"auth","message":"auth-failure client=203.0.113.7 user=jordan"}
```

The server's own lockouts already slow guessing; fail2ban adds a ban on the whole address, before its requests reach the server at all. Install it (`sudo apt install fail2ban`), then:

`/etc/fail2ban/filter.d/vehiclemanager.conf`:

```ini
[Definition]
datepattern = ^\{"time_ms":{LEPOCH}
failregex = "message":"auth-failure client=<HOST> user=
ignoreregex =
```

`/etc/fail2ban/jail.d/vehiclemanager.local`:

```ini
[vehiclemanager]
enabled = true
filter = vehiclemanager
logpath = /srv/vehiclemanager/data/logs/current.jsonl
backend = polling
maxretry = 10
findtime = 10m
bantime = 1h
banaction = iptables-allports
chain = DOCKER-USER
```

- **`chain = DOCKER-USER`**: traffic to a Docker container doesn't pass the usual `INPUT` chain, so a ban there wouldn't stop it. `iptables-allports` bans the address on every port (TCP and UDP), which also covers HTTP/3.
- **10 failures in 10 minutes** leaves room for a person mistyping (the server locks them after 5 anyway) while stopping a guesser.
- **Check the filter** against the real log before relying on it: `sudo fail2ban-regex /srv/vehiclemanager/data/logs/current.jsonl /etc/fail2ban/filter.d/vehiclemanager.conf` should count each `auth-failure` line as matched, with its time found. Then `sudo systemctl restart fail2ban` and `sudo fail2ban-client status vehiclemanager`.
- **CrowdSec** instead: the same line, with a parser for `message` and a scenario counting `client` (the `fail2ban` numbers above are a good start).

## 4. Floods: protection upstream

Rate limits and bans don't stop a flood big enough to fill the machine's connection; that has to be stopped before it arrives.

- **Your VPS provider** usually filters the worst floods already; check what it offers.
- **Cloudflare** (the free plan, with the DNS name "proxied"): visitors reach Cloudflare, and Cloudflare reaches Caddy. Then:
  - Tell Caddy to trust Cloudflare's `X-Forwarded-For`, with Cloudflare's address ranges (from `https://www.cloudflare.com/ips/`) in the Caddyfile's global options: `{ servers { trusted_proxies static <the ranges> } }`.
  - Set `VEHICLEMANAGER_PROXY_HOPS=2` (Cloudflare and Caddy).
  - Open 443 to Cloudflare's ranges only, in the provider's firewall.
  - **Don't use the fail2ban jail above:** every request comes from a Cloudflare address, so a ban would shut out everyone using that one. Ban at Cloudflare instead (its WAF rules, or CrowdSec's Cloudflare bouncer); the server's own limits and lockouts still use the real addresses.

## 5. Updates

- **The machine:** security updates by themselves (`sudo apt install unattended-upgrades` on Debian or Ubuntu), and a reboot when one asks for it.
- **The server:** watch the project's releases on GitHub. To move to one, change `VEHICLEMANAGER_IMAGE_TAG` in `.env`, then `sudo docker compose pull && sudo docker compose up -d`. A database upgrade makes its own backup first (`data/backups/`).
- **Caddy:** the same `pull` and `up -d` updates it (`caddy:2` follows Caddy 2's newest).
- **Rolling back, backups, and snapshots** work as on the NAS (`docs/deploying-nas.md`). Keep a copy of the snapshots somewhere other than this machine.
