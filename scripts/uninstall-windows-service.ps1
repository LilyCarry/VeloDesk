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

$fwRuleName = "VeloDesk Host TCP $Port"
$existingRule = Get-NetFirewallRule -DisplayName $fwRuleName -ErrorAction SilentlyContinue
if ($null -ne $existingRule) {
    Remove-NetFirewallRule -DisplayName $fwRuleName -ErrorAction SilentlyContinue
    Write-Host "[uninstall-service] Removed firewall rule '$fwRuleName'."
}

if ($RemoveFiles -and (Test-Path $InstallDir)) {
    Remove-Item -Recurse -Force $InstallDir
    Write-Host "[uninstall-service] Removed $InstallDir."
}
