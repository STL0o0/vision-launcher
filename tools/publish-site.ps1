# Puts site\ online at https://stl0o0.github.io/vision/ : a repository of its own that
# holds only the page, so that the address stays short.
param([string]$Repo = 'STL0o0/vision')
$ErrorActionPreference = 'Stop'
$work = Join-Path $PSScriptRoot '..\target\site-repo'
if (-not (Test-Path (Join-Path $work '.git'))) { gh repo clone $Repo $work; if ($LASTEXITCODE -ne 0) { throw "No $Repo" } }
Get-ChildItem $work -Force | Where-Object Name -ne '.git' | Remove-Item -Recurse -Force
Copy-Item (Join-Path $PSScriptRoot '..\site\*') $work -Recurse
New-Item (Join-Path $work '.nojekyll') -ItemType File -Force | Out-Null
git -C $work add -A
git -C $work diff --cached --quiet
if ($LASTEXITCODE -eq 0) { 'Nothing new.'; return }
git -C $work -c user.name=STL0o0 -c user.email=165874179+STL0o0@users.noreply.github.com commit -qm "Update the page"
git -C $work push -q origin HEAD:main
if ($LASTEXITCODE -ne 0) { throw 'GitHub did not take the page.' }
