# Packs a release: Vision-Setup.exe, which is what people download, and the launcher and the engine
# as two files, which installed Visions update from. -Publish puts them on GitHub.
# Needs Inno Setup for the installer.
# The version is the one in Cargo.toml: raise it first.
param(
    [string]$Source = (Join-Path $PSScriptRoot '..\..\vision-horizon'),
    # The installed engine: what a build needs besides the client comes from it
    [string]$Engine = (Join-Path $env:APPDATA 'Vision\Launcher-dev\metadata\horizon\builds\vision'),
    [string]$Out = (Join-Path $PSScriptRoot '..\target\release-files'),
    [string]$Repo = 'STL0o0/vision-launcher',
    [string]$Notes = '',
    [switch]$SkipBuild,
    # What tools/release-linux.sh made; without it the release is for Windows only
    [string]$Linux = '',
    # The engine is the one of the last release: packs that same file again, so that nobody downloads it twice
    [string]$SameEngine = '',
    [switch]$Publish
)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "([\d.]+)"').Matches[0].Groups[1].Value

# Builds one program for others: nothing in it says whose computer it was made on
function Build([string]$Folder, [string]$Package, [string[]]$Flags) {
    $Flags += "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$(Resolve-Path $Folder)=vision"
    $before = $env:CARGO_ENCODED_RUSTFLAGS
    $env:CARGO_ENCODED_RUSTFLAGS = $Flags -join [char]0x1F
    Push-Location $Folder
    try { cargo build --locked --release -p $Package } finally { Pop-Location; $env:CARGO_ENCODED_RUSTFLAGS = $before }
    if ($LASTEXITCODE -ne 0) { throw "$Package did not build." }
}
if (-not $SkipBuild) {
    # The launcher's stack, as .cargo\config.toml has it
    Build $root 'vision_app' '-C', 'link-arg=/STACK:8388608'
    # Runs on processors from about 2013 on, tuned for newer ones
    Build $Source 'horizon-game' '-C', 'target-cpu=x86-64-v3', '-Z', 'tune-cpu=skylake'
}
$client = Join-Path $Source 'target\release\horizon-client.exe'
$launcher = Join-Path $root 'target\release\vision.exe'
foreach ($file in $client, $launcher, $Engine) { if (-not (Test-Path $file)) { throw "No $file" } }
# C code keeps its file names, which the flags above don't change: the user name in those paths
# becomes a word of the same length
$latin = [Text.Encoding]::GetEncoding(28591)
$user = Split-Path $env:USERPROFILE -Leaf
$word = 'builder'.PadRight($user.Length, '_').Substring(0, $user.Length)
foreach ($file in $client, $launcher) {
    $text = $latin.GetString([IO.File]::ReadAllBytes($file))
    $clean = $text
    foreach ($slash in '\', '/') { $clean = $clean.Replace("${slash}Users${slash}$user$slash", "${slash}Users${slash}$word$slash") }
    if ($clean.Length -ne $text.Length) { throw "$file would change its size" }
    # A new file: cargo's own copy is another name of the same one
    if ($clean -cne $text) { Remove-Item $file; [IO.File]::WriteAllBytes($file, $latin.GetBytes($clean)) }
    if ($clean.IndexOf("Users\$user", [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$file has this computer's user name in it." }
}

$Out = (New-Item $Out -ItemType Directory -Force).FullName
$pack = Join-Path $Out 'pack'
if (Test-Path $pack) { Remove-Item $pack -Recurse -Force }
$inside = (Get-ChildItem $Engine -Recurse -Filter 'horizon-client.exe' | Select-Object -First 1).Directory
$target = New-Item (Join-Path $pack $inside.Name) -ItemType Directory -Force
# tools, the server and horizon-ctl are for developing Horizon: neither the launcher nor the game uses them.
# .local holds what was made from the player's own copy of Minecraft: Mojang's files, never ours to give
Get-ChildItem $inside.FullName -Force | Where-Object Name -notin '.local', 'horizon-client.exe', 'tools', 'horizon-server.exe', 'horizon-ctl.exe' |
    Copy-Item -Destination $target.FullName -Recurse -Force
Copy-Item $client $target.FullName
Copy-Item (Join-Path $Source 'LICENSE'), (Join-Path $Source 'THIRD_PARTY_NOTICES.md') $target.FullName -Force
Copy-Item (Join-Path $Source 'LICENSES') $target.FullName -Recurse -Force
$minecraft = Get-ChildItem $pack -Recurse -Force -File |
    Where-Object { $_.Extension -eq '.jar' -or $_.FullName -match '\\(\.local|assets\\minecraft)\\' }
if ($minecraft) { throw "Minecraft's own files would be in the release: $($minecraft[0].FullName)" }

$zip = Join-Path $Out 'vision-engine-windows-x64.zip'
$exe = Join-Path $Out 'vision-windows-x64.exe'
if ($SameEngine) {
    if ((Resolve-Path $SameEngine).Path -ne $zip) { Copy-Item $SameEngine $zip -Force }
    # Its files, not the ones from above, so that the installer has the same engine
    Remove-Item $pack -Recurse -Force
    New-Item $pack -ItemType Directory | Out-Null
    & "$env:SystemRoot\System32\tar.exe" -xf $zip -C $pack
    if ($LASTEXITCODE -ne 0) { throw 'The engine could not be unpacked.' }
} else {
    if (Test-Path $zip) { Remove-Item $zip }
    & "$env:SystemRoot\System32\tar.exe" -a -cf $zip -C $pack $inside.Name
    if ($LASTEXITCODE -ne 0) { throw 'The engine could not be packed.' }
}
Copy-Item $launcher $exe -Force

$record = Join-Path $Out 'vision-release.json'
$sha256 = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText($record, "{`"version`":`"$version`",`"sha256`":`"$sha256`"}")
$inno = Get-ChildItem "$env:ProgramFiles\Inno Setup *\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup *\ISCC.exe" -ErrorAction SilentlyContinue |
    Sort-Object { [int]($_.Directory.Name -replace '\D') } | Select-Object -Last 1
if (-not $inno) { throw 'Inno Setup is missing: https://jrsoftware.org/isdl.php' }
$art = Join-Path $PSScriptRoot 'installer-art'
& $inno.FullName /Qp "/DVersion=$version" "/DLauncher=$exe" "/DPack=$pack" "/DRecord=$record" "/DArt=$art" "/DOut=$Out" (Join-Path $PSScriptRoot 'installer.iss')
if ($LASTEXITCODE -ne 0) { throw 'The installer could not be made.' }
$setup = Join-Path $Out 'Vision-Setup.exe'
Remove-Item $pack -Recurse -Force
Remove-Item $record
Get-FileHash $setup -Algorithm SHA256 | Select-Object Hash
Get-Item $setup, $zip, $exe | Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } }

if ($Publish) {
    if (-not $Notes) { $Notes = "Vision $version. The engine's source is the ``engine`` branch." }
    $files = @($setup, $exe, $zip)
    if ($Linux) {
        foreach ($name in 'Vision-Linux.tar.gz', 'vision-linux-x86_64', 'vision-engine-linux-x86_64.tar.gz') {
            $files += (Get-Item (Join-Path $Linux $name) -ErrorAction Stop).FullName
        }
    }
    gh release create "v$version" $files --repo $Repo --title "Vision $version" --notes $Notes
    if ($LASTEXITCODE -ne 0) { throw 'GitHub did not take the release.' }
}
