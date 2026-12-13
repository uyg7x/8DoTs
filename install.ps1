
$ErrorActionPreference = "Stop"
$Repo = "uyg7x/8DoTs"

function Say($msg) { Write-Host ""; Write-Host $msg }

# --- 1. Detect arch -----------------------------------------------------------
switch ($env:PROCESSOR_ARCHITECTURE) {
    "AMD64" { $archName = "amd64" }
    default {
        throw "install.ps1: unsupported architecture '$($env:PROCESSOR_ARCHITECTURE)'. Only windows-amd64 binaries are released."
    }
}
$asset = "dol8-windows-amd64.exe"

# --- 2. Latest release tag (prereleases included) ------------------------------
Say "Fetching latest dol8 release from github.com/$Repo ..."
$releases = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases?per_page=1"
if (-not $releases -or $releases.Count -lt 1) { throw "install.ps1: no releases found" }
$tag = $releases[0].tag_name
Say "Latest release: $tag"

# --- 3. Download + verify checksum BEFORE executing ----------------------------
$tmp = New-Item -ItemType Directory -Path (Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid().ToString()))
try {
    $baseUrl = "https://github.com/$Repo/releases/download/$tag"
    Say "Downloading $asset and checksums.txt ..."
    $binPath = Join-Path $tmp $asset
    $sumsPath = Join-Path $tmp "checksums.txt"
    Invoke-WebRequest -Uri "$baseUrl/$asset" -OutFile $binPath
    Invoke-WebRequest -Uri "$baseUrl/checksums.txt" -OutFile $sumsPath

    $expected = (Get-Content $sumsPath | Where-Object { $_ -match [regex]::Escape($asset) }) -split '\s+' | Select-Object -First 1
    if (-not $expected) { throw "install.ps1: $asset not listed in checksums.txt" }
    $actual = (Get-FileHash -Path $binPath -Algorithm SHA256).Hash.ToLower()
    if ($actual -ne $expected.ToLower()) {
        throw "install.ps1: checksum mismatch for $asset (expected $expected, got $actual)"
    }
    Say "sha256 verified: $asset matches checksums.txt"

    # --- 4. Install to %LOCALAPPDATA%\Programs\dol8 ----------------------------
    $installDir = Join-Path $env:LOCALAPPDATA "Programs\dol8"
    New-Item -ItemType Directory -Path $installDir -Force | Out-Null
    $dest = Join-Path $installDir "dol8.exe"
    Copy-Item $binPath $dest -Force

    # Add to the user PATH (no admin needed)
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($userPath -notlike "*$installDir*") {
        [Environment]::SetEnvironmentVariable("Path", "$userPath;$installDir", "User")
        Say "Added $installDir to your user PATH (new terminals only)."
    }

    # --- 5. Doctor: show what this machine can measure -------------------------
    Say "Installed dol8 ($tag) at $dest"
    Say "Running dol8 doctor to show what this machine can measure:"
    & $dest doctor
    if ($LASTEXITCODE -ne 0) { Say "doctor exited with code $LASTEXITCODE (see above for the reason)." }
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
