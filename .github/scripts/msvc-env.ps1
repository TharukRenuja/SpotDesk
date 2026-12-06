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
$devcmd = Join-Path $installation 'Common7\Tools\VsDevCmd.bat'
$target = if ($Architecture -eq 'amd64_arm64') { 'arm64' } else { $Architecture }
$before = @{}
Get-ChildItem Env: | ForEach-Object { $before[$_.Name] = $_.Value }
$environment = & $env:COMSPEC /d /s /c "`"`"$devcmd`" -no_logo -arch=$target -host_arch=x64 >nul && set`""
if ($LASTEXITCODE -ne 0) {
    throw "Visual Studio environment setup failed ($LASTEXITCODE)"
}
foreach ($line in $environment) {
    if ($line -match '^([^=]+)=(.*)$') {
        $name, $value = $Matches[1], $Matches[2]
        if ($before[$name] -cne $value) {
            "$name=$value" | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
        }
    }
}
