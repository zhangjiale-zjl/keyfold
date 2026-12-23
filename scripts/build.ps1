[CmdletBinding()]
param(
    [string]$MsvcRoot = $env:VCToolsInstallDir,
    [switch]$Fetch,
    [switch]$Check,
    [switch]$CheckBrowser,
    [ValidateRange(1, 40)]
    [int]$Runs = 1
)

$ErrorActionPreference = 'Stop'
$Project = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$Target = 'x86_64-pc-windows-msvc'
$ProgramFilesX86 = [Environment]::GetFolderPath('ProgramFilesX86')
$Sdk = Join-Path $ProgramFilesX86 'Windows Kits\10'
$Locator = Join-Path $ProgramFilesX86 'Microsoft Visual Studio\Installer\vswhere.exe'

function Stop-KeyfoldBuild {
    param([string]$Message)
    Write-Error -Message $Message -ErrorAction Continue
    exit 1
}

function Invoke-KeyfoldCargo {
    param([Parameter(Mandatory)][string[]]$Arguments)
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Stop-KeyfoldBuild 'Rust MSVC and Cargo are required.'
}

if (-not $MsvcRoot -and (Test-Path -LiteralPath $Locator)) {
    $Install = & $Locator -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($Install) {
        $Toolsets = Join-Path $Install 'VC\Tools\MSVC'
        $MsvcRoot = Get-ChildItem -LiteralPath $Toolsets -Directory |
            Sort-Object -Property { [version]$_.Name } -Descending |
            Select-Object -First 1 -ExpandProperty FullName
    }
}

if ($MsvcRoot) {
    $MsvcRoot = (Resolve-Path -LiteralPath $MsvcRoot).Path
    $Tools = Join-Path $MsvcRoot 'bin\Hostx64\x64'
    $Libraries = Join-Path $MsvcRoot 'lib\x64'
    if (-not (Test-Path -LiteralPath (Join-Path $Tools 'link.exe')) -or
        -not (Test-Path -LiteralPath (Join-Path $Libraries 'libcmt.lib'))) {
        Stop-KeyfoldBuild 'Pass the MSVC version directory that contains bin and lib to -MsvcRoot.'
    }
    $Kit = Get-ChildItem -LiteralPath (Join-Path $Sdk 'Lib') -Directory |
        Where-Object { Test-Path -LiteralPath (Join-Path $Sdk "bin\$($_.Name)\x64\rc.exe") } |
        Sort-Object -Property { [version]$_.Name } -Descending |
        Select-Object -First 1 -ExpandProperty Name
    if (-not $Kit) { Stop-KeyfoldBuild 'A Windows 10 or 11 SDK with the x64 resource compiler is required.' }
    $env:Path = "$Tools;$Sdk\bin\$Kit\x64;$env:Path"
    $env:LIB = "$Libraries;$Sdk\Lib\$Kit\um\x64;$Sdk\Lib\$Kit\ucrt\x64"
    $env:RC = "$Sdk\bin\$Kit\x64\rc.exe"
}

if (-not (Get-Command link.exe -ErrorAction SilentlyContinue) -or
    -not (Get-Command rc.exe -ErrorAction SilentlyContinue)) {
    Stop-KeyfoldBuild 'Run from the VS x64 Developer PowerShell or specify -MsvcRoot.'
}

Set-Location -LiteralPath $Project
$env:CARGO_INCREMENTAL = '0'
$env:CARGO_TARGET_DIR = Join-Path $Project 'target'
$CargoHome = $env:CARGO_HOME
if (-not $CargoHome) { $CargoHome = Join-Path $env:USERPROFILE '.cargo' }
$UnitSeparator = [char]31
# Cargo's encoded flags supersede target rustflags. Keep the static CRT and
# remap source locations, including paths inside dependency panic messages.
$RustFlags = @(
    '-Ctarget-feature=+crt-static',
    "--remap-path-prefix=$env:USERPROFILE=/profile",
    "--remap-path-prefix=$CargoHome=/cargo",
    "--remap-path-prefix=$Project=/keyfold"
)
$env:CARGO_ENCODED_RUSTFLAGS = $RustFlags -join $UnitSeparator
if ($Fetch) {
    $env:CARGO_NET_OFFLINE = 'false'
    Invoke-KeyfoldCargo -Arguments @('fetch', '--locked', '--target', $Target)
}
$env:CARGO_NET_OFFLINE = 'true'
if ($Check) {
    Invoke-KeyfoldCargo -Arguments @('fmt', '--all', '--', '--check')
    Invoke-KeyfoldCargo -Arguments @('clippy', '--offline', '--locked', '--all-targets', '--all-features', '--', '-D', 'warnings')
}

Invoke-KeyfoldCargo -Arguments @('build', '--offline', '--locked', '--release', '--bin', 'Keyfold')
$Dist = Join-Path $Project 'dist'
$Source = Join-Path $env:CARGO_TARGET_DIR 'release\Keyfold.exe'
$Exe = Join-Path $Dist 'Keyfold.exe'
$Bytes = [System.IO.File]::ReadAllBytes($Source)
$Ascii = [Text.Encoding]::UTF8.GetString($Bytes)
$Wide = [Text.Encoding]::Unicode.GetString($Bytes)
foreach ($Marker in @($Project, $env:USERPROFILE, $CargoHome, 'test-only/', 'fixture-only')) {
    if ($Ascii.Contains($Marker) -or $Wide.Contains($Marker)) {
        Stop-KeyfoldBuild 'Release binary contains a developer path or a test fixture.'
    }
}
$Imports = & link.exe /dump /dependents $Source
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if ($Imports -match '(?i)\b(ws2_32|wsock32|wininet|winhttp|urlmon|dnsapi|webview2loader)\.dll\b') {
    Stop-KeyfoldBuild 'Unexpected network or browser dependency in the release binary.'
}
New-Item -ItemType Directory -Path $Dist -Force | Out-Null
$BuildHash = (Get-FileHash -LiteralPath $Source -Algorithm SHA256).Hash
if (-not (Test-Path -LiteralPath $Exe) -or (Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash -ne $BuildHash) {
    Copy-Item -LiteralPath $Source -Destination $Exe -Force
}
$Digest = (Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Digest -ne $BuildHash.ToLowerInvariant()) {
    Stop-KeyfoldBuild 'Release copy does not match the compiled binary.'
}
Set-Content -LiteralPath "$Exe.sha256" -Encoding Ascii -Value "$Digest  Keyfold.exe"
Write-Output "Built $Exe"
Write-Output "SHA-256 $Digest"

$ExtensionSource = Join-Path $Project 'src\extension'
$Extension = Join-Path $Dist 'extension'
$Icons = Join-Path $Extension 'icons'
New-Item -Path $Icons -ItemType Directory -Force | Out-Null
$Descriptor = Get-Content -LiteralPath (Join-Path $ExtensionSource 'manifest.json') -Encoding UTF8 -Raw | ConvertFrom-Json
$Metadata = & cargo metadata --offline --locked --format-version 1 --no-deps | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$Version = ($Metadata.packages | Where-Object { $_.name -eq 'keyfold' }).version
$Manifest = [xml](Get-Content -LiteralPath (Join-Path $Project 'src\platform\keyfold.manifest') -Raw -Encoding UTF8)
$VersionInfo = (Get-Item -LiteralPath $Exe).VersionInfo
if (-not $Version -or $Descriptor.version -ne $Version -or $VersionInfo.ProductVersion -ne $Version -or
    $VersionInfo.FileVersion -ne $Version -or $Manifest.assembly.assemblyIdentity.version -ne "$Version.0") {
    Stop-KeyfoldBuild 'Cargo, Windows and extension versions must match.'
}
if ($Descriptor.host_permissions -or $Descriptor.content_scripts) {
    Stop-KeyfoldBuild 'The extension must require opt-in site access.'
}
$Files = @('manifest.json', 'worker.js', 'sites.js', 'login.js', 'popup.html', 'popup.css', 'popup.js')
foreach ($File in $Files) {
    $InputFile = Join-Path $ExtensionSource $File
    if (($Check -or $CheckBrowser) -and $File.EndsWith('.js')) {
        & node --check $InputFile
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    Copy-Item -LiteralPath $InputFile -Destination (Join-Path $Extension $File) -Force
}
foreach ($Size in @('16', '32', '48', '128')) {
    Copy-Item -LiteralPath (Join-Path $ExtensionSource "icons\$Size.png") -Destination $Icons -Force
}
Copy-Item -LiteralPath (Join-Path $Project 'src\platform\app.keyfold.vault.json') -Destination $Dist -Force
Write-Output "Extension folder $Extension"

if ($Check) {
    $PreviousPackage = $env:KEYFOLD_TEST_PACKAGE
    $env:KEYFOLD_BENCH_RUNS = [string]$Runs
    $env:KEYFOLD_TEST_PACKAGE = '1'
    Invoke-KeyfoldCargo -Arguments @('test', '--locked', '--offline', '--release', '--', '--test-threads=1', '--nocapture')
    $env:KEYFOLD_TEST_PACKAGE = $PreviousPackage
}

if ($CheckBrowser) {
    $Registrations = & (Join-Path $PSScriptRoot 'browser.ps1') -Action Status -Browser Both
    if ($Registrations.Count -ne 2 -or $Registrations.Registered -contains $false) {
        Stop-KeyfoldBuild 'The Chrome and Edge native hosts must be registered with scripts\browser.ps1 first.'
    }
    $env:KEYFOLD_TEST_NODE = Get-Command node.exe -CommandType Application |
        Select-Object -First 1 -ExpandProperty Source
    & $env:KEYFOLD_TEST_NODE --check (Join-Path $Project 'tests\integration\browser.cjs')
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & $env:KEYFOLD_TEST_NODE -e "console.log('Playwright '+require('playwright/package.json').version)"
    if ($LASTEXITCODE -ne 0) { Stop-KeyfoldBuild 'Set NODE_PATH to a directory containing Playwright.' }
    foreach ($Channel in @('chromium', 'msedge')) {
        $env:KEYFOLD_TEST_BROWSER = $Channel
        Write-Output "Verifying the release on an isolated desktop with $Channel"
        Invoke-KeyfoldCargo -Arguments @('test', '--offline', '--locked', '--release', '--features', 'browser-e2e', '--test', 'window', 'browser_sign_in', '--', '--nocapture', '--test-threads=1')
    }
}

if ((Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash -ne $BuildHash) {
    Stop-KeyfoldBuild 'The packaged executable changed during testing.'
}

foreach ($File in Get-ChildItem -LiteralPath $ExtensionSource -File -Recurse) {
    $Relative = $File.FullName.Substring($ExtensionSource.Length + 1)
    $TargetFile = Join-Path $Extension $Relative
    if ((Get-FileHash -LiteralPath $File.FullName).Hash -ne (Get-FileHash -LiteralPath $TargetFile).Hash) {
        Stop-KeyfoldBuild "Extension package mismatch in $Relative."
    }
}
Write-Output "Verified distribution $Digest"
