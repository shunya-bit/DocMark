# Minimal DocMark CLI & LSP installer for Windows PowerShell.
#
# Usage:
#   irm https://github.com/shunya-bit/DocMark/releases/latest/download/install.ps1 | iex
#
# Optional environment variables:
#   $env:DOCMARK_VERSION      Pin a specific release tag, e.g. v0.1.0 (default: latest)
#   $env:DOCMARK_INSTALL_DIR  Destination folder (default: %LOCALAPPDATA%\docmark\bin)

$ErrorActionPreference = "Stop"

$Repo = "shunya-bit/DocMark"
$InstallDir = if ($env:DOCMARK_INSTALL_DIR) {
  $env:DOCMARK_INSTALL_DIR
} else {
  Join-Path $env:LOCALAPPDATA "docmark\bin"
}

function Write-Header($tag) {
  Write-Host "docmark $tag installer" -ForegroundColor White
}

function Write-Step($num, $label, $value) {
  Write-Host ("  [{0}] " -f $num) -ForegroundColor DarkGray -NoNewline
  Write-Host ("{0,-10} " -f $label) -NoNewline
  Write-Host $value
}

function Write-StepOk($num, $label, $value) {
  Write-Host ("  [{0}] " -f $num) -ForegroundColor DarkGray -NoNewline
  Write-Host ("{0,-10} " -f $label) -NoNewline
  Write-Host $value -ForegroundColor Green
}

function Write-Fail($message) {
  Write-Host "  [err] " -ForegroundColor Red -NoNewline
  Write-Host ("{0,-10} " -f "failed") -NoNewline
  Write-Host $message -ForegroundColor Red
  throw $message
}

if ($env:DOCMARK_VERSION) {
  $Tag = $env:DOCMARK_VERSION
} else {
  $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest"
  $Tag = $release.tag_name
}

if (-not $Tag) {
  Write-Fail "could not determine latest release (set `$env:DOCMARK_VERSION='v0.1.0')"
}

$Version = $Tag.TrimStart("v")
$Target = "x86_64-pc-windows-msvc"
$Archive = "docmark-$Version-$Target.zip"
$BaseUrl = "https://github.com/$Repo/releases/download/$Tag"
$Bar = "━━━━━━━━━━━━━━━━━━━━━━━━━━"

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("docmark-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
  Write-Header $Tag
  Write-Step "1/4" "platform" $Target

  $ArchivePath = Join-Path $TmpDir $Archive
  $ChecksumsPath = Join-Path $TmpDir "checksums.txt"

  Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ArchivePath
  Invoke-WebRequest -Uri "$BaseUrl/checksums.txt" -OutFile $ChecksumsPath
  Write-Host "  [2/4] " -ForegroundColor DarkGray -NoNewline
  Write-Host ("{0,-10} " -f "download") -NoNewline
  Write-Host $Bar -ForegroundColor Blue -NoNewline
  Write-Host " 100%"

  $line = Get-Content $ChecksumsPath | Where-Object { $_ -match "\s$([regex]::Escape($Archive))$" } | Select-Object -First 1
  if (-not $line) {
    Write-Fail "checksum entry not found for $Archive"
  }
  $Expected = ($line -split '\s+')[0].ToLower()
  $Actual = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLower()

  if ($Actual -ne $Expected) {
    Write-Fail "SHA-256 checksum mismatch for $Archive"
  }
  Write-StepOk "3/4" "verify" "sha256 ok"

  Expand-Archive -Path $ArchivePath -DestinationPath $TmpDir -Force
  New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
  Copy-Item (Join-Path $TmpDir "docmark.exe") (Join-Path $InstallDir "docmark.exe") -Force
  $LspPath = Join-Path $TmpDir "docmark-lsp.exe"
  if (Test-Path $LspPath) {
    Copy-Item $LspPath (Join-Path $InstallDir "docmark-lsp.exe") -Force
    Write-Step "4/4" "install" "$InstallDir\{docmark.exe,docmark-lsp.exe}"
  } else {
    Write-Step "4/4" "install" (Join-Path $InstallDir "docmark.exe")
  }

  Write-Host ""
  Write-Host "done" -ForegroundColor White -NoNewline
  Write-Host " · run ``docmark --version``"

  $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
  if ($UserPath -notlike "*$InstallDir*") {
    Write-Host ""
    Write-Host "note: add $InstallDir to your PATH to run 'docmark' anywhere." -ForegroundColor DarkGray
  }
} finally {
  Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
}
