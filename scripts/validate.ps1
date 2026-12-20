
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot

$Steps = @(
    @{
        Name = "Validar documentación"
        Run  = {
            $Required = @(
                "README.md",
                "AGENTS.md",
                "CONTRIBUTING.md",
                "docs/PLAN.md",
                "docs/ARCHITECTURE.md",
                "docs/REQUIREMENTS.md",
                "docs/decisions/ADR-0001-native-win32-edit-control.md",
                "docs/decisions/ADR-0002-multi-document-state.md"
            )

            foreach ($File in $Required) {
                if (-not (Test-Path $File)) {
                    throw "Falta el archivo: $File"
                }
            }
        }
    },
    @{
        Name = "Rustfmt"
        Run  = { cargo fmt --all -- --check }
    },
    @{
        Name = "Clippy"
        Run  = { cargo clippy --all-targets -- -D warnings }
    },
    @{
        Name = "Tests"
        Run  = { cargo test --all-targets }
    },
    @{
        Name = "Cargo Check"
        Run  = { cargo check }
    },
    @{
        Name = "Release Build"
        Run  = { cargo build --release }
    }
)

$Start = Get-Date
$Failed = $false

Write-Host "`n=== JUSTNOTES VALIDATION ===" -ForegroundColor Cyan

foreach ($Step in $Steps) {
    Write-Host "`n>>> $($Step.Name)" -ForegroundColor Yellow

    try {
        & $Step.Run

        if ($LASTEXITCODE -ne 0) {
            throw "Proceso terminado con código $LASTEXITCODE"
        }

        Write-Host "[PASS] $($Step.Name)" -ForegroundColor Green
    }
    catch {
        Write-Host "[FAIL] $($Step.Name)" -ForegroundColor Red
        Write-Host $_ -ForegroundColor Red
        $Failed = $true
        break
    }
}

$Elapsed = (Get-Date) - $Start

Write-Host "`n============================" -ForegroundColor Cyan

if ($Failed) {
    Write-Host "VALIDATION FAILED" -ForegroundColor Red
    Write-Host "Tiempo: $($Elapsed.ToString('mm\:ss'))"
    exit 1
}

Write-Host "ALL CHECKS PASSED" -ForegroundColor Green
Write-Host "Tiempo: $($Elapsed.ToString('mm\:ss'))"
Write-Host "Release: target\release\justnotes.exe" -ForegroundColor Cyan

exit 0
