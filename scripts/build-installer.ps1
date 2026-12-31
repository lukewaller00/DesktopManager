param(
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

# Parse version from Cargo.toml
$CargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw "Failed to parse version from Cargo.toml"
}
Write-Host "=== Packaging Desktop Manager v$Version ==="

function Has-MsvcLinker {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $found = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
        if ($found) { return $true }
    }
    return [bool](Get-Command link.exe -ErrorAction SilentlyContinue)
}

if (-not $SkipBuild) {
    if (Has-MsvcLinker) {
        Write-Host "Building release binary with default MSVC toolchain..."
        cargo build --release
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }
    } else {
        Write-Host "MSVC linker not found; building release binary with self-contained GNU toolchain..."
        $clean = ($env:PATH -split ';' | Where-Object { $_ -and ($_ -notmatch 'mingw') }) -join ';'
        if (Test-Path "C:\ProgramData\mingw64\mingw64\bin") {
            $env:PATH = "$clean;C:\ProgramData\mingw64\mingw64\bin"
        } else {
            $env:PATH = $clean
        }
        $env:RUSTFLAGS = "-C link-self-contained=yes"
        cargo +stable-x86_64-pc-windows-gnu build --release
        if ($LASTEXITCODE -ne 0) { throw "GNU cargo build --release failed" }
    }
}

$ReleaseExe = Join-Path $RepoRoot "target\release\desktop-manager.exe"
if (-not (Test-Path $ReleaseExe)) {
    throw "Release binary not found at $ReleaseExe"
}

# Locate Inno Setup 6 compiler (ISCC.exe)
$IsccCandidates = @(
    (Get-Command iscc.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "${env:LOCALAPPDATA}\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles}\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) }

$Iscc = $IsccCandidates | Select-Object -First 1
if (-not $Iscc) {
    throw "Inno Setup 6 (ISCC.exe) not found. Install via: winget install --id JRSoftware.InnoSetup -e"
}
Write-Host "Using ISCC: $Iscc"

$DistDir = Join-Path $RepoRoot "dist"
if (Test-Path $DistDir) {
    Remove-Item -Recurse -Force $DistDir
}
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

# 1. Build Inno Setup installer
& $Iscc "/DMyAppVersion=$Version" (Join-Path $RepoRoot "installer\DesktopManager.iss")
if ($LASTEXITCODE -ne 0) { throw "ISCC installer build failed" }

# 2. Copy standalone portable EXE
$PortableExe = Join-Path $DistDir "desktop-manager.exe"
Copy-Item -Path $ReleaseExe -Destination $PortableExe -Force

# 3. Create portable ZIP
$ZipStage = Join-Path $env:TEMP "dm-zip-stage-$Version"
if (Test-Path $ZipStage) { Remove-Item -Recurse -Force $ZipStage }
New-Item -ItemType Directory -Force -Path $ZipStage | Out-Null
Copy-Item -Path $ReleaseExe -Destination (Join-Path $ZipStage "desktop-manager.exe") -Force
Copy-Item -Path (Join-Path $RepoRoot "README.md") -Destination (Join-Path $ZipStage "README.md") -Force
$ZipPath = Join-Path $DistDir "DesktopManager-$Version-windows-x64.zip"
Compress-Archive -Path (Join-Path $ZipStage "*") -DestinationPath $ZipPath -CompressionLevel Optimal
Remove-Item -Recurse -Force $ZipStage

# 4. Generate SHA256SUMS.txt using .NET SHA256 (works across all PowerShell versions)
$Sha256 = [System.Security.Cryptography.SHA256]::Create()
$Lines = New-Object System.Collections.Generic.List[string]
$Artifacts = Get-ChildItem $DistDir -File | Sort-Object Name
foreach ($f in $Artifacts) {
    $stream = [System.IO.File]::OpenRead($f.FullName)
    try {
        $hashBytes = $Sha256.ComputeHash($stream)
    } finally {
        $stream.Dispose()
    }
    $hex = -join ($hashBytes | ForEach-Object { $_.ToString("x2") })
    $Lines.Add("$hex  $($f.Name)")
}
$Sha256.Dispose()

$SumsPath = Join-Path $DistDir "SHA256SUMS.txt"
[System.IO.File]::WriteAllLines($SumsPath, $Lines, (New-Object System.Text.UTF8Encoding($false)))

Write-Host ""
Write-Host "=== Artifacts in $DistDir ==="
Get-ChildItem $DistDir -File | Select-Object Name, @{Name="SizeMB";Expression={[math]::Round($_.Length/1MB,2)}}, Length | Format-Table -AutoSize
Write-Host "=== SHA256SUMS.txt ==="
Get-Content $SumsPath
