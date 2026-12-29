# Packs a release: the launcher and the engine with everything it needs, as two files, and with
# -Publish puts them on GitHub, where every Vision looks for updates.
# The version is the one in Cargo.toml: raise it first.
param(
    [string]$Source = (Join-Path $PSScriptRoot '..\..\vision-horizon'),
    # The installed engine: what a build needs besides the client comes from it
    [string]$Engine = (Join-Path $env:APPDATA 'Vision\Launcher-dev\metadata\horizon\builds\vision'),
    [string]$Out = (Join-Path $PSScriptRoot '..\target\release-files'),
    [string]$Repo = 'saifothelegend/vision-launcher',
    [string]$Notes = '',
    [switch]$SkipBuild,
    [switch]$Publish
)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "([\d.]+)"').Matches[0].Groups[1].Value

if (-not $SkipBuild) {
    # Runs on processors from about 2013 on, tuned for newer ones
    $flags = $env:RUSTFLAGS
    try {
        $env:RUSTFLAGS = '-C target-cpu=x86-64-v3 -Z tune-cpu=skylake'
        Push-Location $Source
        try { cargo build --locked --release -p horizon-game } finally { Pop-Location }
        if ($LASTEXITCODE -ne 0) { throw 'The engine did not build.' }
        $env:RUSTFLAGS = $flags
        Push-Location $root
        try { cargo build --locked --release -p vision_app } finally { Pop-Location }
        if ($LASTEXITCODE -ne 0) { throw 'The launcher did not build.' }
    } finally { $env:RUSTFLAGS = $flags }
}
$client = Join-Path $Source 'target\release\horizon-client.exe'
$launcher = Join-Path $root 'target\release\vision.exe'
foreach ($file in $client, $launcher, $Engine) { if (-not (Test-Path $file)) { throw "No $file" } }

$pack = Join-Path $Out 'pack'
if (Test-Path $pack) { Remove-Item $pack -Recurse -Force }
$inside = (Get-ChildItem $Engine -Recurse -Filter 'horizon-client.exe' | Select-Object -First 1).Directory
$target = New-Item (Join-Path $pack $inside.Name) -ItemType Directory -Force
# .local holds what was made from the player's own copy of Minecraft: Mojang's files, never ours to give
Get-ChildItem $inside.FullName -Force | Where-Object Name -notin '.local', 'horizon-client.exe' |
    Copy-Item -Destination $target.FullName -Recurse -Force
Copy-Item $client $target.FullName
Copy-Item (Join-Path $Source 'LICENSE'), (Join-Path $Source 'THIRD_PARTY_NOTICES.md') $target.FullName -Force
Copy-Item (Join-Path $Source 'LICENSES') $target.FullName -Recurse -Force
$minecraft = Get-ChildItem $pack -Recurse -Force -File |
    Where-Object { $_.Extension -eq '.jar' -or $_.FullName -match '\\(\.local|assets\\minecraft)\\' }
if ($minecraft) { throw "Minecraft's own files would be in the release: $($minecraft[0].FullName)" }

$zip = Join-Path $Out 'vision-engine-windows-x64.zip'
$exe = Join-Path $Out 'vision-windows-x64.exe'
if (Test-Path $zip) { Remove-Item $zip }
& "$env:SystemRoot\System32\tar.exe" -a -cf $zip -C $pack $inside.Name
if ($LASTEXITCODE -ne 0) { throw 'The engine could not be packed.' }
Copy-Item $launcher $exe -Force
Remove-Item $pack -Recurse -Force
Get-Item $zip, $exe | Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } }

if ($Publish) {
    if (-not $Notes) { $Notes = "Vision $version. The engine's source is the ``engine`` branch." }
    gh release create "v$version" $exe $zip --repo $Repo --title "Vision $version" --notes $Notes
    if ($LASTEXITCODE -ne 0) { throw 'GitHub did not take the release.' }
}
