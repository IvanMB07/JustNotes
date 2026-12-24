$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version,
    [string]$ReleaseDirectory = "$HOME\Documents\Ivan\Proyectos\JustNotes-Releases"
)

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$SourceExe = Join-Path $ProjectRoot "target\release\justnotes.exe"
$DestinationExe = Join-Path $ReleaseDirectory "JustNotes-$Version-windows-x64.exe"
Set-Location $ProjectRoot

Write-Host "`n=== JUSTNOTES RELEASE BUILDER ===" -ForegroundColor Cyan
if (Get-Process -Name "justnotes" -ErrorAction SilentlyContinue) {
    throw "Close JustNotes before preparing a release."
}

$GitStatus = git status --porcelain
if ($LASTEXITCODE -ne 0) { throw "Unable to inspect Git working tree." }
if ($GitStatus) { throw "Working tree is not clean. Commit or stash changes first." }

Write-Host "`n[1/3] Cleaning target..." -ForegroundColor Yellow
cargo clean
if ($LASTEXITCODE -ne 0) { throw "cargo clean failed. Check processes using target files." }

Write-Host "`n[2/3] Running validation..." -ForegroundColor Yellow
& (Join-Path $ProjectRoot "scripts\validate.ps1")
if ($LASTEXITCODE -ne 0) { throw "Validation failed. No release artifact was copied." }
if (-not (Test-Path $SourceExe -PathType Leaf)) { throw "Release executable was not produced." }

Write-Host "`n[3/3] Preparing artifact..." -ForegroundColor Yellow
New-Item -ItemType Directory -Force -Path $ReleaseDirectory | Out-Null
Copy-Item -LiteralPath $SourceExe -Destination $DestinationExe -Force
$Artifact = Get-Item -LiteralPath $DestinationExe
$Hash = (Get-FileHash -LiteralPath $DestinationExe -Algorithm SHA256).Hash

Write-Host "`n=== RELEASE ARTIFACT READY ===" -ForegroundColor Green
Write-Host "File:   $($Artifact.FullName)"
Write-Host "Size:   $($Artifact.Length) bytes"
Write-Host "SHA256: $Hash"
Write-Host "Create GitHub tag v$Version and attach this file."
