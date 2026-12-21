<#
Runs the Tributary instance we use to develop Tributary (tickets and a mirror of the docs).
The binary and data live in %LOCALAPPDATA%\Tributary, apart from the repo, so a dev build never locks or replaces it.

  powershell -ExecutionPolicy Bypass -File scripts/dogfood.ps1 start     # start in the background on http://127.0.0.1:8080
  powershell -ExecutionPolicy Bypass -File scripts/dogfood.ps1 stop
  powershell -ExecutionPolicy Bypass -File scripts/dogfood.ps1 backup    # trib backup into %LOCALAPPDATA%\Tributary\backups\<time>
  powershell -ExecutionPolicy Bypass -File scripts/dogfood.ps1 upgrade   # backup, stop, copy target\release\trib.exe in, start (migrations run on start)
#>
param([Parameter(Mandatory)][ValidateSet('start', 'stop', 'backup', 'upgrade')][string]$Command)

$ErrorActionPreference = 'Stop'
$Home_ = Join-Path $env:LOCALAPPDATA 'Tributary'
$Exe = Join-Path $Home_ 'trib.exe'
$env:TRIB_DATA_DIR = Join-Path $Home_ 'data'
$env:TRIB_BIND = '127.0.0.1:8080'
$env:TRIB_BASE_URL = 'http://127.0.0.1:8080'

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

function Backup-Data {
    $dir = Join-Path $Home_ ('backups\' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    & $Exe backup $dir
    if ($LASTEXITCODE -ne 0) { throw 'backup failed' }
    Write-Output "backup in $dir"
}

switch ($Command) {
    'start' { Start-Server }
    'stop' { Stop-Server }
    'backup' { Backup-Data }
    'upgrade' {
        $new = Join-Path (Split-Path $PSScriptRoot) 'target\release\trib.exe'
        if (-not (Test-Path $new)) {
            $target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
            $new = Join-Path $target 'release\trib.exe'
        }
        if (Test-Path $Exe) { Backup-Data; Stop-Server }
        New-Item -ItemType Directory -Force $Home_ | Out-Null
        Copy-Item $new $Exe -Force
        Start-Server
    }
}
