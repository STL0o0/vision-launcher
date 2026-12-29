# Builds the engine from our copy of Horizon's source and gives it to the launcher.
# A build needs files our source doesn't produce quickly (the DirectX compiler, exporters), so it
# starts as a copy of a Horizon nightly made from the same source commit: one the launcher
# installed, or the one its end-to-end test left in target\e2e-data.
# A launcher run with `cargo run` keeps its data apart from a release's: -Release picks that one.
param(
    [string]$Source = (Join-Path $PSScriptRoot '..\..\vision-horizon'),
    [switch]$Release,
    [string]$Data = (Join-Path $env:APPDATA $(if ($Release) { 'Vision\Launcher' } else { 'Vision\Launcher-dev' })),
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'
$builds = Join-Path $Data 'metadata\horizon\builds'
$nightlies = $builds, (Join-Path $PSScriptRoot '..\target\e2e-data\metadata\horizon\builds')
$base = Get-ChildItem $nightlies -Directory -Filter 'nightly-*' -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -notlike '*.partial' } |
    # The nightly of our source commit (0ee5716) when it is there, else the newest.
    Sort-Object { $_.Name -eq 'nightly-956288867' }, LastWriteTime | Select-Object -Last 1
if (-not $base) { throw "No Horizon build in $builds. Press Play once in the launcher first." }
if (-not $SkipBuild) {
    Push-Location $Source
    # The whole-program build, the same as a release's: slow to make, the fastest to play.
    $flags = $env:RUSTFLAGS
    $env:RUSTFLAGS = '-C target-cpu=x86-64-v3 -Z tune-cpu=skylake'
    try { cargo build --locked --release -p horizon-game } finally { $env:RUSTFLAGS = $flags; Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw 'The engine did not build.' }
}
$client = Join-Path $Source 'target\release\horizon-client.exe'
if (-not (Test-Path $client)) { throw "No $client" }
$ours = Join-Path $builds 'vision'
Copy-Item (Join-Path $base.FullName '*') (New-Item $ours -ItemType Directory -Force) -Recurse -Force
$target = Get-ChildItem $ours -Recurse -Filter 'horizon-client.exe' | Select-Object -First 1
Copy-Item $client $target.FullName -Force
# So that the launcher knows which release this is and only takes a newer one
$version = (Select-String -Path (Join-Path $PSScriptRoot '..\Cargo.toml') -Pattern '^version = "([\d.]+)"').Matches[0].Groups[1].Value
[IO.File]::WriteAllText((Join-Path (Resolve-Path $ours) 'vision-release.json'), "{`"version`":`"$version`"}")
Write-Output "Installed Vision's engine in $ours"
