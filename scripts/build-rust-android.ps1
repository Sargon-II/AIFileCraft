$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$RustDir = Join-Path $Root "rust-core"
$JniLibs = Join-Path $Root "android\app\src\main\jniLibs"
$KotlinOut = Join-Path $Root "android\app\src\main\java"

$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_HTTP_CAINFO = $env:SSL_CERT_FILE
$env:CARGO_HTTP_CHECK_REVOKE = "false"

if (-not $env:ANDROID_HOME) {
    $env:ANDROID_HOME = "C:\Users\M\AppData\Local\Android\Sdk"
}
if (-not $env:ANDROID_NDK_HOME) {
    $ndkRoot = Join-Path $env:ANDROID_HOME "ndk"
    $latestNdk = Get-ChildItem $ndkRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
    if (-not $latestNdk) {
        throw "Android NDK not found under $ndkRoot"
    }
    $env:ANDROID_NDK_HOME = $latestNdk.FullName
}

Write-Host "Using ANDROID_NDK_HOME = $env:ANDROID_NDK_HOME"
New-Item -ItemType Directory -Force -Path $JniLibs | Out-Null

Push-Location $RustDir
try {
    Write-Host "Building native Android .so libraries via cargo-ndk..."
    cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 --platform 26 -o $JniLibs build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo ndk build failed" }

    Write-Host "Building host library for UniFFI bindgen..."
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build host failed" }

    $hostLib = Join-Path $RustDir "target\release\stargate_reader_core.dll"
    if (-not (Test-Path $hostLib)) {
        $hostLib = Join-Path $RustDir "target\release\libstargate_reader_core.dll"
    }
    if (-not (Test-Path $hostLib)) {
        throw "Host cdylib not found in target\release"
    }

    Write-Host "Generating UniFFI Kotlin bindings from $hostLib..."
    cargo run --release --bin uniffi-bindgen -- generate --library $hostLib --language kotlin --out-dir $KotlinOut
    if ($LASTEXITCODE -ne 0) { throw "uniffi-bindgen failed" }

    Write-Host "Done! Native libraries and Kotlin bindings generated."
}
finally {
    Pop-Location
}
