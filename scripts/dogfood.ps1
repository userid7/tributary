<#
Runs the Tributary instance we use to develop Tributary (tickets and a mirror of the docs).
The binary and data live in %LOCALAPPDATA%\Tributary, apart from the repo, so a dev build never locks or replaces it.

  powershell -ExecutionPolicy Bypass -File scripts/dogfood.ps1 start     # start in the background on 0.0.0.0:8080 (http://<LAN IP>:8080)
  powershell -ExecutionPolicy Bypass -File scripts/dogfood.ps1 stop
  powershell -ExecutionPolicy Bypass -File scripts/dogfood.ps1 backup    # stop, copy the data folder into %LOCALAPPDATA%\Tributary\backups\<time>, start again
  powershell -ExecutionPolicy Bypass -File scripts/dogfood.ps1 upgrade   # stop, backup, copy target\release\trib.exe in, start (migrations run on start)
#>
param([Parameter(Mandatory)][ValidateSet('start', 'stop', 'backup', 'upgrade')][string]$Command)

$ErrorActionPreference = 'Stop'
$Home_ = Join-Path $env:LOCALAPPDATA 'Tributary'
$Exe = Join-Path $Home_ 'trib.exe'
$env:TRIB_DATA_DIR = Join-Path $Home_ 'data'
# Reachable from the LAN (owner's choice, 2026-12-25). The base URL is this PC's LAN address, found at each start because
# DHCP can change it: browsers elsewhere send it as Origin. 127.0.0.1 keeps working (same-origin, and MCP allows loopback).
$env:TRIB_BIND = '0.0.0.0:8080'
$lan = (Get-NetIPConfiguration | Where-Object { $_.IPv4DefaultGateway -and $_.NetAdapter.Status -eq 'Up' } |
    Select-Object -First 1).IPv4Address.IPAddress
$env:TRIB_BASE_URL = if ($lan) { "http://${lan}:8080" } else { 'http://127.0.0.1:8080' }

function Get-Server { Get-Process trib -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe } }

function Start-Server {
    if (Get-Server) { Write-Output 'already running'; return }
    New-Item -ItemType Directory -Force $env:TRIB_DATA_DIR | Out-Null
    Start-Process -FilePath $Exe -ArgumentList 'serve' -WindowStyle Hidden `
        -RedirectStandardOutput (Join-Path $Home_ 'trib.log') -RedirectStandardError (Join-Path $Home_ 'trib.err.log')
    Start-Sleep -Seconds 2
    if (-not (Get-Server)) { throw "trib did not start; see $Home_\trib.err.log" }
    Write-Output "running on $env:TRIB_BASE_URL"
}

function Stop-Server { Get-Server | Stop-Process -Confirm:$false; Write-Output 'stopped' }

# shortcut: copies the data folder with the server stopped, because `trib backup` is an M5 item; switch to it once built.
function Backup-Data {
    $dir = Join-Path $Home_ ('backups\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    New-Item -ItemType Directory -Force $dir | Out-Null
    Copy-Item $env:TRIB_DATA_DIR $dir -Recurse
    Write-Output "backup in $dir"
}

switch ($Command) {
    'start' { Start-Server }
    'stop' { Stop-Server }
    'backup' { $was = Get-Server; if ($was) { Stop-Server }; Backup-Data; if ($was) { Start-Server } }
    'upgrade' {
        $new = Join-Path (Split-Path $PSScriptRoot) 'target\release\trib.exe'
        if (-not (Test-Path $new)) {
            $target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
            $new = Join-Path $target 'release\trib.exe'
        }
        if (Test-Path $Exe) { Stop-Server; Backup-Data }
        New-Item -ItemType Directory -Force $Home_ | Out-Null
        Copy-Item $new $Exe -Force
        Start-Server
    }
}
