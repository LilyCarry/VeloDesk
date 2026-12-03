#Requires -RunAsAdministrator
param(
    [string]$ConfigDir = (Join-Path $env:ProgramData "VeloDesk"),
    [string]$InstallDir = (Join-Path $env:ProgramFiles "VeloDesk"),
    [int]$Port = 19770
)

$ErrorActionPreference = "Stop"

$serviceName = "VeloDeskHost"
$repoRoot = Split-Path -Parent $PSScriptRoot
$releaseExe = Join-Path $repoRoot "target\release\velodesk-host.exe"
$manifestPath = Join-Path $repoRoot "Cargo.toml"

if (-not (Test-Path $releaseExe)) {
    Write-Host "[install-service] Building velodesk-host (release)..."
    & cargo build --manifest-path $manifestPath --release -p velodesk-host
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release -p velodesk-host failed with exit code $LASTEXITCODE"
    }
}

if (-not (Test-Path $releaseExe)) {
    throw "Expected binary not found at $releaseExe"
}

if (-not (Test-Path $ConfigDir)) {
    New-Item -ItemType Directory -Force -Path $ConfigDir | Out-Null
}

# Seed shared config from current user's %APPDATA%\velodesk if target does not exist yet.
$userCfgDir = Join-Path $env:APPDATA "velodesk"
$targetHostCfg = Join-Path $ConfigDir "host_config.json"
$userHostCfg = Join-Path $userCfgDir "host_config.json"
if (-not (Test-Path $targetHostCfg) -and (Test-Path $userHostCfg)) {
    Write-Host "[install-service] Copying existing host_config.json -> $targetHostCfg"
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

if (-not (Test-Path $InstallDir)) {
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
}
$installedExe = Join-Path $InstallDir "velodesk-host.exe"
Copy-Item -Path $releaseExe -Destination $installedExe -Force
Write-Host "[install-service] Copied binary -> $installedExe"

$binPath = "`"$installedExe`" --service --config-dir `"$ConfigDir`" --port $Port"
Write-Host "[install-service] Creating LocalSystem service $serviceName..."
& sc.exe create $serviceName binPath= $binPath start= auto obj= LocalSystem DisplayName= "VeloDesk Remote Host Service"
if ($LASTEXITCODE -ne 0) {
    throw "sc.exe create failed with exit code $LASTEXITCODE"
}

& sc.exe description $serviceName "VeloDesk remote control host service (supports Winlogon and UAC secure desktop capture/input)" | Out-Null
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
Write-Host "[install-service] Firewall rule '$fwRuleName' configured for TCP $Port"

Write-Host "[install-service] Starting $serviceName..."
Start-Service -Name $serviceName
$svc = Get-Service -Name $serviceName
$svc.WaitForStatus([System.ServiceProcess.ServiceControllerStatus]::Running, [TimeSpan]::FromSeconds(15))
Write-Host "[install-service] $serviceName is $($svc.Status) (ConfigDir=$ConfigDir, Port=$Port)"
