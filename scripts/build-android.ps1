param(
    [switch]$Release
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$distDir = Join-Path $repoRoot "apps\desktop\dist"
$androidDir = Join-Path $repoRoot "apps\android"
$wwwDir = Join-Path $androidDir "app\src\main\assets\www"

if (-not (Test-Path (Join-Path $distDir "index.html"))) {
    throw "Frontend bundle not found at $distDir. Build apps/desktop first."
}

if (-not $env:JAVA_HOME -or -not (Test-Path $env:JAVA_HOME)) {
    $defaultJdk = "C:\Program Files\Java\jdk-21.0.10"
    if (Test-Path $defaultJdk) {
        $env:JAVA_HOME = $defaultJdk
    }
}

if (-not $env:ANDROID_HOME -or -not (Test-Path $env:ANDROID_HOME)) {
    $defaultSdk = Join-Path $env:LOCALAPPDATA "Android\Sdk"
    if (Test-Path $defaultSdk) {
        $env:ANDROID_HOME = $defaultSdk
    }
}

Write-Host "[build-android] Syncing frontend bundle from $distDir -> $wwwDir"
if (Test-Path $wwwDir) {
    Remove-Item -Recurse -Force $wwwDir
}
New-Item -ItemType Directory -Force -Path $wwwDir | Out-Null
Copy-Item -Recurse -Force -Path (Join-Path $distDir "*") -Destination $wwwDir

$gradleTask = if ($Release) { "assembleRelease" } else { "assembleDebug" }
$gradlew = Join-Path $androidDir "gradlew.bat"
if (-not (Test-Path $gradlew)) {
    throw "Gradle wrapper not found at $gradlew"
}

Write-Host "[build-android] Running gradlew.bat $gradleTask"
Push-Location $androidDir
try {
    & $gradlew $gradleTask --no-daemon
    if ($LASTEXITCODE -ne 0) {
        throw "Gradle $gradleTask failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}

if ($Release) {
    $signedApk = Join-Path $androidDir "app\build\outputs\apk\release\app-release.apk"
    $unsignedApk = Join-Path $androidDir "app\build\outputs\apk\release\app-release-unsigned.apk"
    if (Test-Path $signedApk) {
        $apkPath = $signedApk
        $signStatus = "signed release"
    } elseif (Test-Path $unsignedApk) {
        $apkPath = $unsignedApk
        $signStatus = "unsigned release"
    } else {
        throw "Expected release APK not found at $signedApk or $unsignedApk"
    }
} else {
    $apkPath = Join-Path $androidDir "app\build\outputs\apk\debug\app-debug.apk"
    if (-not (Test-Path $apkPath)) {
        throw "Expected APK not found at $apkPath"
    }
    $signStatus = "debug"
}

$size = (Get-Item $apkPath).Length
Write-Host "[build-android] Built $signStatus APK: $apkPath ($size bytes)"
