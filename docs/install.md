# Run Tributary as a service

This guide takes one binary (`trib`) to a server that starts at boot, backs itself up every night, and can be restored and upgraded. Every command here is the real CLI: `trib --help` lists them and `trib <command> --help` explains one.

## Get the binary

There are no prebuilt downloads yet (they are planned). Build it from source with Rust 1.89 or newer:

```sh
git clone https://github.com/userid7/tributary
cd tributary
cargo build --release
```

The binary is `target/release/trib` (`trib.exe` on Windows). The web app is built into it, so this one file is all the server needs.

## Where the data lives

Tributary keeps everything in one folder, `TRIB_DATA_DIR`: the SQLite database (`tributary.db`) and the files folder (`files/`). Back up that folder with `trib backup`, never with a plain file copy while the server runs.

Put `TRIB_DATA_DIR` on a local disk. SQLite's file locking is not reliable on network shares (NFS, SMB, a mapped drive), and the database can be damaged there. Keep the backups on another disk or machine instead.

Settings are environment variables (SPEC section 13):

| Variable | What to set |
|---|---|
| `TRIB_DATA_DIR` | Where the data lives. Pick a folder only the service account can write. |
| `TRIB_BIND` | Listen address. Keep `127.0.0.1:8080` and put a reverse proxy in front. `trib serve -H [<address>]` and `-p <port>` win over it. |
| `TRIB_BASE_URL` | The public address people type, for example `https://wiki.example.com`. `https://` makes the login cookie Secure. |
| `TRIB_TRUST_PROXY` | `1` when a reverse proxy sits in front, so the audit log records real client addresses. |
| `TRIB_MAX_UPLOAD_MB` | Largest attachment. Default 25. |

Without a proxy or a domain, `trib serve -H` listens on every address, trusts this machine's own address and prints it at startup (`Network: http://...`). Only the primary network address counts; set `TRIB_BASE_URL` to use another one.

TLS is out of scope: terminate it in a reverse proxy. A Caddy site block is enough (Caddy passes `Host` and `Origin` through unchanged, which Tributary needs):

```
wiki.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

## Linux (systemd)

Create a user with no login and a data folder:

```sh
sudo useradd --system --home-dir /var/lib/tributary --create-home --shell /usr/sbin/nologin tributary
sudo install -m 0755 trib /usr/local/bin/trib
```

Put the settings in `/etc/tributary.env`:

```sh
TRIB_DATA_DIR=/var/lib/tributary
TRIB_BIND=127.0.0.1:8080
TRIB_BASE_URL=https://wiki.example.com
TRIB_TRUST_PROXY=1
```

Create `/etc/systemd/system/tributary.service`:

```ini
[Unit]
Description=Tributary wiki
After=network.target

[Service]
User=tributary
Group=tributary
EnvironmentFile=/etc/tributary.env
ExecStart=/usr/local/bin/trib serve
Restart=on-failure
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=/var/lib/tributary

[Install]
WantedBy=multi-user.target
```

Start it, then make the first site admin. `trib user create` reads the settings from the environment, so load the file first:

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now tributary
sudo -u tributary sh -c 'set -a; . /etc/tributary.env; exec trib user create --site-admin --display-name "Your Name" yourname'
```

Open `TRIB_BASE_URL` and sign in. Logs are in `journalctl -u tributary`.

### Nightly backup (cron)

`trib backup` is safe while the server runs. Save this as `/usr/local/bin/trib-nightly-backup` (mode 0755). It writes one folder per day and keeps the newest 7:

```sh
#!/bin/sh
set -eu
set -a; . /etc/tributary.env; set +a
dest=/var/backups/tributary
trib backup "$dest/$(date +%Y%m%d)"
# Keep 7: the folders are named by date, so the oldest sort first.
ls -1d "$dest"/[0-9]*/ | head -n -7 | xargs -r rm -rf
```

Make the backup folder and schedule it at 02:30 as the service user (`/etc/cron.d/tributary-backup`):

```sh
sudo install -d -o tributary -g tributary /var/backups/tributary
echo '30 2 * * * tributary /usr/local/bin/trib-nightly-backup' | sudo tee /etc/cron.d/tributary-backup
```

Files are hard-linked when the backup folder is on the same disk as the data, so each extra copy costs little space. A backup on the same disk does not survive that disk failing: point `dest` at another disk or a mounted share, or copy the newest folder off the machine (`rsync`, `rclone`). If the day's folder already exists, `trib backup` refuses (exit 2) and the script stops, which is what you want.

### Restore

```sh
sudo systemctl stop tributary
sudo -u tributary sh -c 'set -a; . /etc/tributary.env; exec trib restore /var/backups/tributary/20261225'
sudo systemctl start tributary
```

`trib restore` checks the backup first and refuses while the server runs ("Stop trib serve and trib mcp first, then run restore again."). Your current database and files are not deleted: they move to `before-restore-<date>-<time>/` inside the data folder. Delete that folder when you are sure the restored wiki is the one you want.

### Upgrade

```sh
sudo systemctl stop tributary
sudo -u tributary sh -c 'set -a; . /etc/tributary.env; exec trib backup "/var/backups/tributary/before-upgrade-$(date +%Y%m%d)"'
sudo install -m 0755 trib-new /usr/local/bin/trib
sudo systemctl start tributary
```

The new version updates the database when it starts. An older binary cannot read a newer database: to go back, install the old binary and `trib restore` the backup you took before the upgrade. Name the upgrade backup so the nightly clean-up (which only touches folders named with digits) leaves it alone.

## Windows (Scheduled Task)

Run these in an administrator PowerShell. Put `trib.exe` in `C:\Program Files\Tributary` and keep the data in `C:\ProgramData\Tributary\data`:

```powershell
New-Item -ItemType Directory -Force 'C:\Program Files\Tributary', 'C:\ProgramData\Tributary\data' | Out-Null
Copy-Item .\trib.exe 'C:\Program Files\Tributary\trib.exe'

# Machine-wide settings: the task (running as SYSTEM) and your own PowerShell both read them.
[Environment]::SetEnvironmentVariable('TRIB_DATA_DIR', 'C:\ProgramData\Tributary\data', 'Machine')
[Environment]::SetEnvironmentVariable('TRIB_BIND', '127.0.0.1:8080', 'Machine')
[Environment]::SetEnvironmentVariable('TRIB_BASE_URL', 'https://wiki.example.com', 'Machine')
[Environment]::SetEnvironmentVariable('TRIB_TRUST_PROXY', '1', 'Machine')
```

Open a new PowerShell so it sees the variables (if the task later does not see a changed setting, restart the machine once), then create the task that starts the server at boot and restarts it if it stops:

```powershell
$trib = 'C:\Program Files\Tributary\trib.exe'
$action = New-ScheduledTaskAction -Execute $trib -Argument 'serve'
$trigger = New-ScheduledTaskTrigger -AtStartup
$settings = New-ScheduledTaskSettingsSet -RestartCount 5 -RestartInterval (New-TimeSpan -Minutes 1) -ExecutionTimeLimit ([TimeSpan]::Zero) -StartWhenAvailable
$principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
Register-ScheduledTask -TaskName 'Tributary' -Action $action -Trigger $trigger -Settings $settings -Principal $principal
Start-ScheduledTask -TaskName 'Tributary'

& $trib user create --site-admin --display-name 'Your Name' yourname
```

Open `TRIB_BASE_URL` and sign in. If the machine has Caddy or IIS in front, use the same proxy rules as above. Without a proxy, set `TRIB_BIND` to the machine's address and `TRIB_BASE_URL` to `http://<that address>:8080`; Tributary then warns that passwords travel unencrypted.

### Nightly backup (Scheduled Task)

Save as `C:\Program Files\Tributary\backup.ps1`. It writes one folder per day and keeps the newest 7. Change `$dest` to another disk if you can:

```powershell
$dest = 'D:\TributaryBackups'
$trib = 'C:\Program Files\Tributary\trib.exe'
& $trib backup (Join-Path $dest (Get-Date -Format 'yyyyMMdd'))
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Get-ChildItem $dest -Directory |
    Where-Object Name -Match '^\d{8}$' |
    Sort-Object Name -Descending |
    Select-Object -Skip 7 |
    Remove-Item -Recurse -Force
```

Schedule it at 02:30:

```powershell
$action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument '-NoProfile -ExecutionPolicy Bypass -File "C:\Program Files\Tributary\backup.ps1"'
$trigger = New-ScheduledTaskTrigger -Daily -At 2:30am
$principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
Register-ScheduledTask -TaskName 'Tributary backup' -Action $action -Trigger $trigger -Principal $principal
```

Files are hard-linked when `$dest` is on the same NTFS volume as the data, and copied otherwise.

### Restore

```powershell
Stop-ScheduledTask -TaskName 'Tributary'
Get-Process trib -ErrorAction SilentlyContinue | Stop-Process   # make sure it is really gone
& 'C:\Program Files\Tributary\trib.exe' restore 'D:\TributaryBackups\20261225'
Start-ScheduledTask -TaskName 'Tributary'
```

Your current data moves to `before-restore-<date>-<time>` inside the data folder; nothing is deleted.

### Upgrade

```powershell
Stop-ScheduledTask -TaskName 'Tributary'
Get-Process trib -ErrorAction SilentlyContinue | Stop-Process
& 'C:\Program Files\Tributary\trib.exe' backup "D:\TributaryBackups\before-upgrade-$(Get-Date -Format yyyyMMdd)"
Copy-Item .\trib-new.exe 'C:\Program Files\Tributary\trib.exe' -Force
Start-ScheduledTask -TaskName 'Tributary'
```

As on Linux, an older binary cannot read a newer database: to go back, put the old binary in place and restore the backup you took before the upgrade.

## Agent only

One person who works through an agent needs no service: the agent starts `trib mcp`, which speaks MCP over standard input and output on the data folder, with no server, port or key.

```json
{
  "mcpServers": {
    "trib": { "command": "trib", "args": ["mcp"], "env": { "TRIB_DATA_DIR": "/path/to/data" } }
  }
}
```

It acts as the oldest active site admin and makes `owner` on an empty folder (`--user <username>` picks another). Web addresses appear in its answers only when `TRIB_BASE_URL` is set. For the web app without sign-in, run `trib serve --no-login` on the same folder; `--headless` serves agents and scripts over HTTP with no web app. To turn a no-login folder into a team one, drop the flag and run `trib user reset-password owner --link`.

## Take your content with you

Any space admin can download a space from **Space settings, Export space**: a zip of every page and ticket as Markdown, with attachments, that opens as an Obsidian vault. On the server, `trib export obsidian <space-key> <dir>` writes the same vault into a new folder. The export carries each note's ticket links and comments, but not history, users, roles or the trash: it is a way out, not a backup. Use `trib backup` for a full copy.
