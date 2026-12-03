#Requires -RunAsAdministrator
param(
    [string]$InstallDir = (Join-Path $env:ProgramFiles "VeloDesk"),
    [int]$Port = 19770,
    [switch]$RemoveFiles
)

$ErrorActionPreference = "Stop"

$serviceName = "VeloDeskHost"
$svc = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($null -ne $svc) {
    if ($svc.Status -ne [System.ServiceProcess.ServiceControllerStatus]::Stopped) {
        Write-Host "[uninstall-service] Stopping $serviceName..."
        Stop-Service -Name $serviceName -Force
        $svc.WaitForStatus([System.ServiceProcess.ServiceControllerStatus]::Stopped, [TimeSpan]::FromSeconds(15))
    }
    Write-Host "[uninstall-service] Deleting $serviceName..."
    & sc.exe delete $serviceName
    if ($LASTEXITCODE -ne 0) {
        throw "sc.exe delete failed with exit code $LASTEXITCODE"
    }
    Write-Host "[uninstall-service] Service $serviceName removed."
} else {
    Write-Host "[uninstall-service] Service $serviceName is not installed."
}

# Ensure any Session-1 SYSTEM worker spawned from $InstallDir is also stopped.
$installedExe = Join-Path $InstallDir "velodesk-host.exe"
$leftovers = Get-Process -Name "velodesk-host" -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -eq $installedExe
}
foreach ($proc in $leftovers) {
    Write-Host "[uninstall-service] Stopping leftover worker PID $($proc.Id)..."
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
}

foreach ($ruleName in @("VeloDesk Host TCP $Port", "VeloDesk Host Program")) {
    $existingRule = Get-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue
    if ($null -ne $existingRule) {
        Remove-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue
        Write-Host "[uninstall-service] Removed firewall rule '$ruleName'."
    }
}

if ($RemoveFiles -and (Test-Path $InstallDir)) {
    Remove-Item -Recurse -Force $InstallDir
    Write-Host "[uninstall-service] Removed $InstallDir."
}
