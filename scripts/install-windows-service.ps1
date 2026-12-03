#Requires -RunAsAdministrator
param(
    [string]$ConfigDir = (Join-Path $env:ProgramData "VeloDesk"),
    [string]$InstallDir = (Join-Path $env:ProgramFiles "VeloDesk"),
    [int]$Port = 19770,
    [string]$ExePath = "",
    [switch]$Rebuild,
    [switch]$SyncConfig
)

$ErrorActionPreference = "Stop"

$serviceName = "VeloDeskHost"
$repoRoot = Split-Path -Parent $PSScriptRoot
$manifestPath = Join-Path $repoRoot "Cargo.toml"

if (-not [string]::IsNullOrWhiteSpace($ExePath)) {
    if (-not (Test-Path $ExePath)) {
        throw "Provided -ExePath not found: $ExePath"
    }
    $sourceExe = (Resolve-Path $ExePath).Path
} else {
    $releaseExe = Join-Path $repoRoot "target\release\velodesk-host.exe"
    if ($Rebuild -or (-not (Test-Path $releaseExe))) {
        Write-Host "[install-service] Building velodesk-host (release)..."
        & cargo build --manifest-path $manifestPath --release -p velodesk-host
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release -p velodesk-host failed with exit code $LASTEXITCODE"
        }
    }
    if (-not (Test-Path $releaseExe)) {
        throw "Expected binary not found at $releaseExe"
    }
    $sourceExe = $releaseExe
}

if (-not (Test-Path $ConfigDir)) {
    New-Item -ItemType Directory -Force -Path $ConfigDir | Out-Null
}

# Seed or sync shared config from current user's %APPDATA%\velodesk so Device ID & password carry over.
$userCfgDir = Join-Path $env:APPDATA "velodesk"
$targetHostCfg = Join-Path $ConfigDir "host_config.json"
$userHostCfg = Join-Path $userCfgDir "host_config.json"
if ((Test-Path $userHostCfg) -and ($SyncConfig -or (-not (Test-Path $targetHostCfg)))) {
    Write-Host "[install-service] Syncing host_config.json -> $targetHostCfg"
    Copy-Item -Path $userHostCfg -Destination $targetHostCfg -Force
}

$existing = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($null -ne $existing) {
    Write-Host "[install-service] Stopping and removing existing $serviceName service..."
    if ($existing.Status -ne [System.ServiceProcess.ServiceControllerStatus]::Stopped) {
        Stop-Service -Name $serviceName -Force -ErrorAction SilentlyContinue
        $existing.WaitForStatus([System.ServiceProcess.ServiceControllerStatus]::Stopped, [TimeSpan]::FromSeconds(15))
    }
    & sc.exe delete $serviceName | Out-Null
    Start-Sleep -Seconds 1
}

# Stop any interactive VeloDesk host/native processes holding binaries or port $Port.
$staleProcs = Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $_.ProcessName -like "velodesk-native*" -or $_.ProcessName -like "velodesk-host*"
}
foreach ($proc in $staleProcs) {
    Write-Host "[install-service] Stopping existing process $($proc.ProcessName) (PID $($proc.Id))..."
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
}
if ($staleProcs) {
    Start-Sleep -Milliseconds 600
}

if (-not (Test-Path $InstallDir)) {
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
}
$installedExe = Join-Path $InstallDir "velodesk-host.exe"
Copy-Item -Path $sourceExe -Destination $installedExe -Force
Write-Host "[install-service] Copied binary -> $installedExe"

# Copy ffmpeg.exe beside velodesk-host.exe so LocalSystem always has hardware/software video encoders.
$ffmpegCmd = Get-Command ffmpeg -ErrorAction SilentlyContinue
if ($null -ne $ffmpegCmd -and (Test-Path $ffmpegCmd.Source)) {
    $installedFfmpeg = Join-Path $InstallDir "ffmpeg.exe"
    Copy-Item -Path $ffmpegCmd.Source -Destination $installedFfmpeg -Force
    Write-Host "[install-service] Copied ffmpeg -> $installedFfmpeg"
} else {
    Write-Warning "[install-service] ffmpeg.exe not found in PATH; service will fall back to MJPEG unless ffmpeg.exe is placed in $InstallDir."
}

$binPath = "`"$installedExe`" --service --config-dir `"$ConfigDir`" --port $Port"
Write-Host "[install-service] Creating LocalSystem Session-0/1 service $serviceName..."
& sc.exe create $serviceName binPath= $binPath start= auto obj= LocalSystem DisplayName= "VeloDesk Remote Host Service"
if ($LASTEXITCODE -ne 0) {
    throw "sc.exe create failed with exit code $LASTEXITCODE"
}

& sc.exe description $serviceName "VeloDesk remote control host service (Session-0 watchdog spawns Session-1 SYSTEM worker for UAC/Admin/Winlogon capture & input)" | Out-Null
& sc.exe failure $serviceName reset= 86400 actions= restart/3000/restart/5000/restart/10000 | Out-Null

$fwRuleName = "VeloDesk Host TCP $Port"
$existingRule = Get-NetFirewallRule -DisplayName $fwRuleName -ErrorAction SilentlyContinue
if ($null -ne $existingRule) {
    Remove-NetFirewallRule -DisplayName $fwRuleName -ErrorAction SilentlyContinue
}
New-NetFirewallRule `
    -DisplayName $fwRuleName `
    -Direction Inbound `
    -Action Allow `
    -Protocol TCP `
    -LocalPort $Port `
    -Profile Any | Out-Null

$progRuleName = "VeloDesk Host Program"
$existingProgRule = Get-NetFirewallRule -DisplayName $progRuleName -ErrorAction SilentlyContinue
if ($null -ne $existingProgRule) {
    Remove-NetFirewallRule -DisplayName $progRuleName -ErrorAction SilentlyContinue
}
New-NetFirewallRule `
    -DisplayName $progRuleName `
    -Direction Inbound `
    -Action Allow `
    -Program $installedExe `
    -Profile Any | Out-Null
Write-Host "[install-service] Firewall rules configured for TCP $Port and $installedExe"

Write-Host "[install-service] Starting $serviceName..."
Start-Service -Name $serviceName
$svc = Get-Service -Name $serviceName
$svc.WaitForStatus([System.ServiceProcess.ServiceControllerStatus]::Running, [TimeSpan]::FromSeconds(15))
Write-Host "[install-service] $serviceName SCM status: $($svc.Status)"

$healthUrl = "http://127.0.0.1:$Port/health"
$health = $null
for ($i = 1; $i -le 20; $i++) {
    try {
        $resp = Invoke-WebRequest -Uri $healthUrl -TimeoutSec 2 -UseBasicParsing
        if ($resp.StatusCode -eq 200) {
            $health = $resp.Content | ConvertFrom-Json
            break
        }
    } catch {
        Start-Sleep -Milliseconds 500
    }
}

if ($null -eq $health) {
    throw "Service started, but Session-1 worker did not respond at $healthUrl within 10s."
}

$encList = ($health.encoders -join ", ")
Write-Host "[install-service] Session-1 SYSTEM worker healthy!"
Write-Host "  Device ID : $($health.device_id)"
Write-Host "  Host Name : $($health.host_name)"
Write-Host "  Monitors  : $($health.monitors.Count)"
Write-Host "  Encoders  : $encList"
Write-Host "  ConfigDir : $ConfigDir"
