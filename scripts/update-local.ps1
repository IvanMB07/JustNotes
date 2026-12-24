param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string]$Version,
    [string]$ReleaseDirectory = "$HOME\Documents\Ivan\Proyectos\JustNotes-Releases",
    [string]$InstallDirectory = "$env:LOCALAPPDATA\Programs\JustNotes"
)

$ErrorActionPreference = "Stop"
$SourceExe = Join-Path $ReleaseDirectory "JustNotes-$Version-windows-x64.exe"
$InstalledExe = Join-Path $InstallDirectory "JustNotes.exe"

Write-Host "`n=== JUSTNOTES LOCAL UPDATER ===" -ForegroundColor Cyan
if (-not (Test-Path $SourceExe -PathType Leaf)) { throw "Release executable not found: $SourceExe" }
if (-not (Test-Path $InstalledExe -PathType Leaf)) { throw "Existing installation not found: $InstalledExe" }
if (Get-Process -Name "justnotes" -ErrorAction SilentlyContinue) { throw "Close JustNotes before updating." }

$SourceHash = (Get-FileHash -LiteralPath $SourceExe -Algorithm SHA256).Hash
$BackupExe = Join-Path $InstallDirectory ("JustNotes-backup-" + (Get-Date -Format "yyyyMMdd-HHmmss") + ".exe")
New-Item -ItemType Directory -Force -Path $InstallDirectory | Out-Null
Copy-Item -LiteralPath $InstalledExe -Destination $BackupExe

try {
    Copy-Item -LiteralPath $SourceExe -Destination $InstalledExe -Force
    $InstalledHash = (Get-FileHash -LiteralPath $InstalledExe -Algorithm SHA256).Hash
    if ($InstalledHash -ne $SourceHash) { throw "SHA-256 verification failed." }
}
catch {
    Copy-Item -LiteralPath $BackupExe -Destination $InstalledExe -Force
    throw "Update failed; previous executable restored. $($_.Exception.Message)"
}

Write-Host "`n=== UPDATE COMPLETED ===" -ForegroundColor Green
Write-Host "Version: $Version"
Write-Host "Installed: $InstalledExe"
Write-Host "Backup: $BackupExe"
Write-Host "SHA256: $InstalledHash"
$OpenApplication = Read-Host "`nOpen JustNotes now? (Y/N)"
if ($OpenApplication -match '^(Y|S)$') { Start-Process -FilePath $InstalledExe }
