param(
    [string]$KeystorePath = (Join-Path $HOME ".velodesk\velodesk-release.jks"),
    [string]$Alias = "velodesk",
    [switch]$Force
)

$ErrorActionPreference = "Stop"

function Resolve-Keytool {
    $cmd = Get-Command keytool -ErrorAction SilentlyContinue
    if ($cmd) {
        return $cmd.Source
    }
    $candidates = @()
    if ($env:JAVA_HOME) {
        $candidates += (Join-Path $env:JAVA_HOME "bin\keytool.exe")
    }
    $candidates += "C:\Program Files\Java\jdk-21.0.10\bin\keytool.exe"
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path $candidate)) {
            return $candidate
        }
    }
    throw "keytool.exe not found in PATH, JAVA_HOME, or C:\Program Files\Java\jdk-21.0.10\bin"
}

function Convert-SecureStringToPlain([System.Security.SecureString]$Secure) {
    $bstr = [System.IntPtr]::Zero
    try {
        $bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($Secure)
        return [System.Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
    } finally {
        if ($bstr -ne [System.IntPtr]::Zero) {
            [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
        }
    }
}

$keytool = Resolve-Keytool
$repoRoot = Split-Path -Parent $PSScriptRoot
$propsPath = Join-Path $repoRoot "apps\android\keystore.properties"

if ((Test-Path $KeystorePath) -and (-not $Force)) {
    throw "Keystore already exists at $KeystorePath. Re-run with -Force to overwrite."
}

$pw1Secure = Read-Host -Prompt "Enter Android release keystore password (>= 6 chars)" -AsSecureString
$pw2Secure = Read-Host -Prompt "Confirm keystore password" -AsSecureString

$pw1 = $null
$pw2 = $null

try {
    $pw1 = Convert-SecureStringToPlain $pw1Secure
    $pw2 = Convert-SecureStringToPlain $pw2Secure

    if ($pw1 -ne $pw2) {
        throw "Passwords do not match."
    }
    if ($pw1.Length -lt 6) {
        throw "Password must be at least 6 characters for keytool PKCS12."
    }

    $parentDir = Split-Path -Parent $KeystorePath
    if ($parentDir -and (-not (Test-Path $parentDir))) {
        New-Item -ItemType Directory -Force -Path $parentDir | Out-Null
    }
    if ((Test-Path $KeystorePath) -and $Force) {
        Remove-Item -Force $KeystorePath
    }

    $env:VELODESK_TMP_PW = $pw1

    & $keytool -genkeypair `
        -v `
        -keystore $KeystorePath `
        -storetype PKCS12 `
        -alias $Alias `
        -keyalg RSA `
        -keysize 2048 `
        -validity 10000 `
        -dname "CN=VeloDesk, O=VeloDesk, C=CN" `
        -storepass:env VELODESK_TMP_PW `
        -keypass:env VELODESK_TMP_PW | Out-Null

    if ($LASTEXITCODE -ne 0) {
        throw "keytool -genkeypair failed with exit code $LASTEXITCODE"
    }

    $normalizedPath = ($KeystorePath -replace '\\', '/')
    $propsLines = @(
        "storeFile=$normalizedPath"
        "storePassword=$pw1"
        "keyAlias=$Alias"
        "keyPassword=$pw1"
    )
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllLines($propsPath, $propsLines, $utf8NoBom)

    $b64 = [Convert]::ToBase64String([System.IO.File]::ReadAllBytes($KeystorePath))
    Set-Clipboard -Value $b64

    Write-Host ""
    Write-Host "Keystore generated: $KeystorePath"
    Write-Host "Local signing config written: $propsPath (git-ignored)"
    Write-Host "ANDROID_KEYSTORE_BASE64 has been copied to your clipboard."
    Write-Host ""
    Write-Host "Public certificate fingerprint:"
    & $keytool -list -v -keystore $KeystorePath -alias $Alias -storepass:env VELODESK_TMP_PW |
        Select-String -Pattern "SHA256:" |
        ForEach-Object { Write-Host ("  " + $_.Line.Trim()) }
    Write-Host ""
    Write-Host "Add these 4 repository secrets at https://github.com/LilyCarry/VeloDesk/settings/secrets/actions :"
    Write-Host "  1. ANDROID_KEYSTORE_BASE64   (paste directly from clipboard)"
    Write-Host "  2. ANDROID_KEYSTORE_PASSWORD (the password you entered)"
    Write-Host "  3. ANDROID_KEY_ALIAS         $Alias"
    Write-Host "  4. ANDROID_KEY_PASSWORD      (the same password you entered)"
} finally {
    Remove-Item Env:\VELODESK_TMP_PW -ErrorAction SilentlyContinue
    $pw1 = $null
    $pw2 = $null
    $b64 = $null
    if ($pw1Secure) { $pw1Secure.Dispose() }
    if ($pw2Secure) { $pw2Secure.Dispose() }
}
