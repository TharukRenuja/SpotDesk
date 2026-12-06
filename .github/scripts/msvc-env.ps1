param(
    [Parameter(Mandatory)]
    [ValidateSet('x64', 'arm64', 'amd64_arm64')]
    [string] $Architecture
)
$ErrorActionPreference = 'Stop'
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$installation = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if ($LASTEXITCODE -ne 0 -or -not $installation) {
    throw 'Visual Studio C++ build tools were not found'
}
$devshell = Join-Path $installation 'Common7\Tools\Microsoft.VisualStudio.DevShell.dll'
$target = if ($Architecture -eq 'amd64_arm64') { 'arm64' } else { $Architecture }
$before = @{}
Get-ChildItem Env: | ForEach-Object { $before[$_.Name] = $_.Value }
Import-Module $devshell
Enter-VsDevShell -VsInstallPath $installation -SkipAutomaticLocation -DevCmdArguments "-arch=$target -host_arch=x64" | Out-Null
Get-ChildItem Env: | ForEach-Object {
    if ($before[$_.Name] -cne $_.Value) {
        "$($_.Name)=$($_.Value)" | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
    }
}
