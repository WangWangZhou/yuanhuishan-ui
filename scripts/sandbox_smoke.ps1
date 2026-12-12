# Windows Sandbox clean-environment smoke test (D28).
# Runs inside the sandbox via LogonCommand; repo is mapped to C:\yuanhuishan.
# Installs a minimal Rust GNU toolchain on first run, then runs `cargo test`.

$ErrorActionPreference = "Continue"
$repo = Split-Path -Parent $PSScriptRoot
$log = Join-Path $repo "target\sandbox-smoke.log"
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $log) | Out-Null

function Log([string]$message) {
    $line = "$(Get-Date -Format o) $message"
    Write-Host $line
    Add-Content -Path $log -Value $line -Encoding UTF8
}

Log "[sandbox] repo=$repo"
Log "[sandbox] OS=$([System.Environment]::OSVersion.VersionString)"

$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
if (-not (Test-Path $cargo)) {
    Log "[sandbox] cargo not found; installing minimal Rust GNU toolchain"
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $init = Join-Path $env:TEMP "rustup-init.exe"
    try {
        Invoke-WebRequest -Uri "https://win.rustup.rs/x86_64" -OutFile $init -UseBasicParsing
    } catch {
        Log "[sandbox] FAIL: download rustup-init: $_"
        exit 1
    }
    & $init -y --profile minimal --default-toolchain stable --default-host x86_64-pc-windows-gnu
    if ($LASTEXITCODE -ne 0) {
        Log "[sandbox] FAIL: rustup-init exit $LASTEXITCODE"
        exit 1
    }
}

if (-not (Test-Path $cargo)) {
    Log "[sandbox] FAIL: cargo still missing after install"
    exit 1
}

$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
# Keep GNU artifacts out of the host-mounted target/ directory.
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP "yhs-target"
$env:RUST_BACKTRACE = "1"

Set-Location $repo
Log "[sandbox] cargo --version: $(& $cargo --version)"
Log "[sandbox] rustc --version: $(& (Join-Path $env:USERPROFILE '.cargo\bin\rustc.exe') --version)"

Log "[sandbox] running cargo test (default members)"
& $cargo test 2>&1 | Tee-Object -FilePath $log -Append
$code = $LASTEXITCODE

if ($code -eq 0) {
    Log "[sandbox] PASS: cargo test"
} else {
    Log "[sandbox] FAIL: cargo test exit $code"
}
exit $code
