<#
.SYNOPSIS
    Build RustBar with the MSVC toolchain on PATH.

.DESCRIPTION
    A plain Git Bash / PowerShell window usually has no MSVC environment, and
    Git Bash's GNU `link` can shadow MSVC's `link.exe`. This script finds the
    Visual Studio C++ tools through vswhere, puts the x64 linker and the Windows
    SDK tools on PATH, and then runs cargo.

.PARAMETER Release
    Build with `--release` and stage the four binaries plus SHA-256 files into dist\.

.PARAMETER Check
    Run `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` first.
#>
param(
    [switch]$Release,
    [switch]$Check
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root

try {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($vsPath) {
            $msvcRoot = Join-Path $vsPath "VC\Tools\MSVC"
            $toolset = Get-ChildItem $msvcRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
            if ($toolset) {
                $msvcBin = Join-Path $toolset.FullName "bin\Hostx64\x64"
                if (Test-Path (Join-Path $msvcBin "link.exe")) {
                    $env:PATH = "$msvcBin;$env:PATH"
                    Write-Host "MSVC linker: $msvcBin" -ForegroundColor DarkGray
                }
            }
        }
    }

    $sdkLib = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\Lib" -Directory -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($sdkLib) {
        foreach ($part in @("um", "ucrt")) {
            $env:LIB = "$($sdkLib.FullName)\$part\x64;$env:LIB"
        }
    }

    if ($Check) {
        cargo fmt --all -- --check
        if ($LASTEXITCODE -ne 0) { throw "cargo fmt --check failed" }
        cargo clippy --workspace --all-targets -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed" }
        cargo test --workspace
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
    }

    if ($Release) {
        cargo build --release --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw "release build failed" }

        $dist = Join-Path $root "dist"
        New-Item -ItemType Directory -Force -Path $dist | Out-Null
        $targetDir = Join-Path $root "target\x86_64-pc-windows-msvc\release"
        foreach ($bin in @("RustBar.exe", "RustBar-bar.exe", "RustBar-settings.exe", "RustBar-notch.exe")) {
            $source = Join-Path $targetDir $bin
            if (-not (Test-Path $source)) { throw "missing $source" }
            Copy-Item $source $dist -Force
            $hash = (Get-FileHash (Join-Path $dist $bin) -Algorithm SHA256).Hash.ToLower()
            "$hash  $bin" | Out-File -Encoding ascii (Join-Path $dist "$bin.sha256")
            Write-Host "$bin  $hash"
        }
    } else {
        cargo build
        if ($LASTEXITCODE -ne 0) { throw "debug build failed" }
    }
} finally {
    Pop-Location
}
