# Builds the Windows installers (.msi, x64): en-US and es-ES.
#
#   powershell -ExecutionPolicy Bypass -File scripts/release-windows.ps1
#
# The installers are not code-signed yet, so SmartScreen may warn about them.
#
# Updates (optional; skipped when unset), as in release-mac.sh:
#   TAURI_SIGNING_PRIVATE_KEY (+ _PASSWORD)  updater signing key. Never in the repo.
#   RELEASE_BASE_URL  where the release assets will be downloadable, e.g.
#                     https://github.com/<owner>/rafaga/releases/download/v1.0.0
#
# Output in target/release/bundle/dist/:
#   Rafaga_<version>_x64_<language>.msi   installers (+ .sig)
#   latest.json                           update manifest, Windows only
#   SHA256SUMS
#
# Keep this file ASCII: Windows PowerShell 5.1 misreads UTF-8 without a BOM.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

$Languages = 'en-US', 'es-ES'
# An update replaces the app whatever its installer language, so one is enough.
$UpdateLanguage = 'en-US'

function Assert-ExitCode([string]$What) {
    if ($LASTEXITCODE -ne 0) { throw "$What failed (exit code $LASTEXITCODE)" }
}

if ($env:TAURI_SIGNING_PRIVATE_KEY -and -not $env:RELEASE_BASE_URL) {
    throw 'RELEASE_BASE_URL is required to write latest.json'
}

# The one desktop version: [workspace.package] in Cargo.toml (Tauri reads it too).
$cargo = [IO.File]::ReadAllText("$PWD/Cargo.toml")
if ($cargo -notmatch '(?ms)^\[workspace\.package\][^\[]*?^version = "([^"]+)"') {
    throw 'no version in [workspace.package] of Cargo.toml'
}
$version = $Matches[1]
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PWD/target" }
$msiDir = "$target/release/bundle/msi"
$out = "$PWD/target/release/bundle/dist"

# Leftovers of another build must not end up in a release.
foreach ($dir in $msiDir, $out) {
    if (Test-Path $dir) { Get-ChildItem $dir -File | Remove-Item }
}
New-Item -ItemType Directory -Force $out | Out-Null

Write-Host '==> build the installers'
& pnpm.cmd --dir apps/desktop app:build
Assert-ExitCode 'app:build'

# build.rs leaves an empty placeholder when the host was not built.
$hostExe = Get-Item "$target/release/rafaga-host.exe"
if ($hostExe.Length -eq 0) { throw 'rafaga-host.exe is an empty placeholder' }

$installers = @()
foreach ($language in $Languages) {
    $built = @(Get-ChildItem $msiDir -Filter "*_${version}_x64_$language.msi")
    if ($built.Count -ne 1) { throw "expected one $language installer, found $($built.Count)" }
    # GitHub drops accents from asset names, so the file has none.
    $file = "$out/Rafaga_${version}_x64_$language.msi"
    Copy-Item -LiteralPath $built[0].FullName $file
    $installers += Get-Item $file
}

if ($env:TAURI_SIGNING_PRIVATE_KEY) {
    Write-Host '==> update signature and manifest'
    $update = $installers | Where-Object Name -like "*_$UpdateLanguage.msi"
    & pnpm.cmd --dir apps/desktop tauri signer sign $update.FullName | Out-Null
    Assert-ExitCode 'signing the update'
    $manifest = [ordered]@{
        version   = $version
        notes     = "R$([char]0xE1)faga $version"
        pub_date  = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
        platforms = [ordered]@{
            'windows-x86_64' = [ordered]@{
                signature = [IO.File]::ReadAllText("$($update.FullName).sig").Trim()
                url       = "$($env:RELEASE_BASE_URL.TrimEnd('/'))/$($update.Name)"
            }
        }
    }
    # WriteAllText writes UTF-8 without a BOM, which JSON parsers need.
    [IO.File]::WriteAllText("$out/latest.json", ($manifest | ConvertTo-Json -Depth 5) + "`n")
}

$sums = $installers | ForEach-Object {
    "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)"
}
[IO.File]::WriteAllText("$out/SHA256SUMS", ($sums -join "`n") + "`n")
$sums
Write-Host "OK: $out"
