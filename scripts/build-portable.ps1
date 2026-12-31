# Windows x64, Rust 1.101.0/MSVC environment, Python 3 and .NET Framework.
# Produces source + portable ZIPs, verifies locally, never publishes.
$ErrorActionPreference='Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
$old=$env:CARGO_ENCODED_RUSTFLAGS
try {
  $cargoHome=if($env:CARGO_HOME){$env:CARGO_HOME}else{Join-Path $env:USERPROFILE '.cargo'}
  $env:CARGO_ENCODED_RUSTFLAGS=@("--remap-path-prefix=$env:USERPROFILE=/build/home","--remap-path-prefix=$pwd=/build/archive-intake","--remap-path-prefix=$cargoHome=/cargo","-C","link-arg=/PDBALTPATH:%_PDB%") -join [char]31
  cargo build --locked --release
  if($LASTEXITCODE){throw 'Rust build failed'}
  & ./scripts/build-gui.ps1
  New-Item -Force -ItemType Directory -Path '.local'|Out-Null
  $m=cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc
  if($LASTEXITCODE){throw 'Cannot resolve notices'}
  [IO.File]::WriteAllText((Join-Path $pwd '.local\metadata.json'),($m -join [Environment]::NewLine))
  python scripts/make_notices.py .local/metadata.json THIRD_PARTY_NOTICES.txt
  if($LASTEXITCODE){throw 'Notices failed'}
  if (Test-Path -LiteralPath '.git') { python scripts/package.py --assert-git-head } else { python scripts/package.py }
  if($LASTEXITCODE){throw 'Packaging failed'}
  python scripts/check_bundle.py
  if($LASTEXITCODE){throw 'Bundle verification failed'}
} finally {
  $env:CARGO_ENCODED_RUSTFLAGS=$old
  Pop-Location
}

