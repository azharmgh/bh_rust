# Development Environment Setup

This guide covers setting up the containerized development environment and optional hardware lab for the Black Hat Rust learning project.

## Prerequisites

- macOS with Docker Desktop (or OrbStack as a lighter alternative)
- VS Code with the Dev Containers extension (optional but recommended)

## Container Lab Environment

The `.devcontainer` setup provides a full isolated network with four containers:

| Container | IP Address | Role |
|-----------|-----------|------|
| `dev` | 172.28.0.10 | Rust development environment |
| `dns` | 172.28.0.53 | CoreDNS server (resolves `*.lab.test`) |
| `webserver` | 172.28.0.80 | Nginx web server (scan/crawl target) |
| `vulnerable` | 172.28.0.90 | DVWA (intentionally vulnerable web app) |

All containers run on an isolated bridge network (`172.28.0.0/24`).

### Starting the Lab

**Option A: VS Code Dev Container**

1. Open this repo in VS Code
2. Press `Cmd+Shift+P` → "Dev Containers: Reopen in Container"
3. VS Code rebuilds and connects — you're inside the `dev` container

**Option B: Command Line**

```bash
cd .devcontainer
docker compose up -d
docker compose exec dev bash
```

### Verifying the Lab

From inside the dev container:

```bash
# Test DNS resolution
dig @172.28.0.53 www.lab.test

# Test web server
curl http://www.lab.test

# Scan the web server
nmap 172.28.0.80

# Access DVWA
curl http://172.28.0.90
```

### DNS Records

The DNS server resolves the following hostnames within the lab network:

| Hostname | Resolves To |
|----------|-------------|
| `www.lab.test` | 172.28.0.80 (webserver) |
| `target.lab.test` | 172.28.0.90 (vulnerable) |
| `dev.lab.test` | 172.28.0.10 (dev container) |
| `ns.lab.test` | 172.28.0.53 (DNS server) |

All other DNS queries are forwarded to `8.8.8.8`.

### How CoreDNS Works

CoreDNS is a lightweight, plugin-based DNS server. It runs in the `dns` container and is configured by two files in `test-targets/dns/`.

#### Corefile (`test-targets/dns/Corefile`)

The Corefile is CoreDNS's main configuration file. It defines **server blocks** — each block handles DNS queries for a specific domain on a specific port.

```
lab.test:53 {
    file /etc/coredns/lab.test.db
    log
}

.:53 {
    forward . 8.8.8.8
    log
}
```

| Block | What it does |
|-------|-------------|
| `lab.test:53 { ... }` | Handles all queries for `*.lab.test` on port 53 |
| `file /etc/coredns/lab.test.db` | Serves DNS records from the zone file `lab.test.db` |
| `log` | Logs every query to stdout (visible in `docker compose logs dns`) |
| `.:53 { ... }` | Catch-all block — handles queries for everything **not** matching `lab.test` |
| `forward . 8.8.8.8` | Forwards those queries upstream to Google's public DNS (`8.8.8.8`) |

The order matters: CoreDNS checks the most specific block first (`lab.test`), then falls through to the catch-all (`.`). This means `dig www.lab.test` is resolved locally, while `dig google.com` is forwarded to `8.8.8.8`.

#### Zone File (`test-targets/dns/lab.test.db`)

The zone file defines the actual DNS records for the `lab.test` domain. It uses standard DNS zone file format (RFC 1035).

```
$ORIGIN lab.test.
@       IN SOA  ns.lab.test. admin.lab.test. 2024010100 3600 600 86400 60
        IN NS   ns.lab.test.
ns      IN A    172.28.0.53
www     IN A    172.28.0.80
target  IN A    172.28.0.90
dev     IN A    172.28.0.10
```

Line-by-line breakdown:

| Line | Type | Meaning |
|------|------|---------|
| `$ORIGIN lab.test.` | Directive | Sets the base domain. All unqualified names get `.lab.test.` appended. The trailing dot means it's a fully qualified domain name (FQDN). |
| `@ IN SOA ns.lab.test. admin.lab.test. 2024010100 3600 600 86400 60` | SOA record | **Start of Authority** — required for every zone. Defines the primary nameserver (`ns.lab.test.`), admin contact (`admin.lab.test.` = `admin@lab.test`), and timing parameters. |
| `IN NS ns.lab.test.` | NS record | **Nameserver** — declares `ns.lab.test.` as the authoritative nameserver for this zone. |
| `ns IN A 172.28.0.53` | A record | Maps `ns.lab.test` → `172.28.0.53` (the DNS container itself). |
| `www IN A 172.28.0.80` | A record | Maps `www.lab.test` → `172.28.0.80` (the Nginx webserver). |
| `target IN A 172.28.0.90` | A record | Maps `target.lab.test` → `172.28.0.90` (the DVWA vulnerable app). |
| `dev IN A 172.28.0.10` | A record | Maps `dev.lab.test` → `172.28.0.10` (your Rust dev container). |

**SOA timing parameters explained:**

| Value | Parameter | Meaning |
|-------|-----------|---------|
| `2024010100` | Serial | Version number — increment when you change the zone file |
| `3600` | Refresh | Secondary DNS servers check for updates every 3600s (1 hour) |
| `600` | Retry | If refresh fails, retry after 600s (10 minutes) |
| `86400` | Expire | Secondary stops answering after 86400s (1 day) without a refresh |
| `60` | Minimum TTL | Cache negative responses (NXDOMAIN) for 60 seconds |

#### Adding New Records

To add a new host to the lab, add an A record to `lab.test.db`:

```
myservice IN A    172.28.0.100
```

Then restart the DNS container:

```bash
docker compose restart dns
```

Verify with:

```bash
dig @172.28.0.53 myservice.lab.test
```

#### Viewing DNS Logs

CoreDNS logs every query. To watch them in real time:

```bash
docker compose logs -f dns
```

This is useful for verifying that your Rust scanner or crawler is making the DNS queries you expect.

### Container Capabilities

The dev container is configured with capabilities needed for later chapters:

- `SYS_PTRACE` — debugging, exploit development (ch07-08)
- `NET_RAW` — raw socket scanning (ch02-04)
- `NET_ADMIN` — network configuration
- `seccomp: unconfined` — low-level system calls (ch08)

### Installed Tooling

The `postCreateCommand` installs:

- `dnsutils` — `dig`, `nslookup` for DNS queries
- `nmap` — port scanning
- `iputils-ping` — `ping`
- `net-tools` — `ifconfig`, `netstat`
- `clippy` and `rustfmt` — Rust linting and formatting
- `wasm32-unknown-unknown` target — WebAssembly compilation (ch09)
- `cargo-fuzz` — fuzzing (ch06)
- `wasm-pack` — WebAssembly packaging (ch09)

### Stopping the Lab

```bash
cd .devcontainer
docker compose down
```

---

## Optional: WiFi Testing Lab (Hardware)

For WiFi-specific exercises, a Raspberry Pi provides a physical wireless test network that containers cannot emulate.

### Hardware

| Item | Recommendation | Approximate Cost (CAD) |
|------|---------------|----------------------|
| Raspberry Pi | **Pi 4 Model B, 4GB RAM** | ~$55 |
| MicroSD card | 32GB or 64GB | ~$8 |
| USB WiFi adapter | **Alfa AWUS036ACS** (RTL8811AU chipset) | ~$40-50 |
| USB-C cable | For power + network tethering to Mac | (likely already owned) |

**Why Pi 4 over Pi 5:** The Pi 4 supports USB gadget mode, which allows it to appear as a network device when plugged into your Mac via USB-C. The Pi 5 uses a different USB controller that does not support this. The Pi 4 also draws less power and can be powered directly from a Mac USB port.

**Why 4GB RAM:** Running `hostapd`, `dnsmasq`, and lightweight test services uses under 500MB. 4GB provides comfortable headroom. 8GB is unnecessary for this use case.

**Why the AWUS036ACS:** Uses the Realtek RTL8811AU chipset which supports both monitor mode and packet injection on Linux. Compact form factor. The larger AWUS036ACH (RTL8812AU, dual external antennas) offers better range but is not needed for a home lab where the Pi and test devices are nearby.

### Network Topology (USB Tethered — Option 3)

```
┌─────────────────────────────────────┐
│           Your Mac                  │
│                                     │
│  Docker containers (dev, DNS, web)  │
│  SSH into Pi for management         │
│  Code editor + Claude Code          │
└──────────────┬──────────────────────┘
               │ USB-C (power + network)
               │
┌──────────────┴──────────────────────┐
│          Raspberry Pi 4             │
│                                     │
│  Built-in WiFi ── AP mode           │  ← test devices connect here
│  USB WiFi (ACS) ── monitor mode     │  ← packet capture / injection
│  USB-C ── power + internet from Mac │
└─────────────────────────────────────┘
```

Your Mac shares its internet connection to the Pi over USB. The Pi's built-in WiFi broadcasts a test AP, and the Alfa USB adapter runs in monitor mode for packet capture and injection. Both WiFi interfaces are free for security testing.

### Alternative Topologies

**Wired (if Pi is near your router):**

```
Pi [ethernet] ──── Router ──── Internet
Pi [built-in wifi] ──── AP mode
Pi [USB adapter] ──── monitor mode
```

Cleanest setup — all three interfaces doing separate jobs.

**Fully wireless (no cable to router or Mac):**

```
Pi [built-in wifi] ──── connects to home WiFi (internet)
Pi [USB adapter] ──── AP mode OR monitor mode (not both)
```

Works but you lose a WiFi interface. Can only do AP or monitor mode, not both simultaneously.

### Raspberry Pi Setup

1. **Flash Raspberry Pi OS Lite (64-bit)** onto the MicroSD card using [Raspberry Pi Imager](https://www.raspberrypi.com/software/)
   - Enable SSH during flashing
   - Set a username and password

2. **Install the Alfa USB adapter driver:**
   ```bash
   sudo apt update && sudo apt install -y dkms bc git
   git clone https://github.com/aircrack-ng/rtl8812au
   cd rtl8812au
   sudo make dkms_install
   ```

3. **Set up the AP** using `hostapd` and `dnsmasq` (built-in WiFi):
   ```bash
   sudo apt install -y hostapd dnsmasq
   ```

4. **Enable USB gadget mode** for network tethering to your Mac — add to `/boot/config.txt`:
   ```
   dtoverlay=dwc2
   ```
   And add to `/boot/cmdline.txt` after `rootwait`:
   ```
   modules-load=dwc2,g_ether
   ```

5. **Verify the USB adapter supports monitor mode:**
   ```bash
   sudo airmon-ng
   sudo iw dev wlan1 set monitor control
   ```

### Compatible WiFi Chipsets

If sourcing a different adapter, these chipsets support monitor mode and packet injection on Linux:

| Chipset | Monitor Mode | Packet Injection | Bands |
|---------|-------------|-------------------|-------|
| Realtek RTL8812AU | Yes | Yes | Dual-band |
| Realtek RTL8811AU | Yes | Yes | Dual-band |
| MediaTek MT7921AU | Yes | Yes | Dual-band |
| Ralink RT5370 | Yes | Yes | 2.4GHz only |
| Intel / Broadcom | No | No | Avoid |
