# Build a portable archive from a verified Windows build. Do not archive an
# entire working directory: only the files explicitly listed below can ship.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$Project = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
Set-Location -LiteralPath $Project
$Target = 'x86_64-pc-windows-msvc'
$Dist = Join-Path $Project 'dist'
$Exe = Join-Path $Dist 'Keyfold.exe'
$Hash = (Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash.ToLowerInvariant()
$Metadata = & cargo metadata --locked --offline --filter-platform $Target --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$Version = ($Metadata.packages | Where-Object { $_.id -eq $Metadata.resolve.root }).version
$Manifest = Get-Content -LiteralPath "$Dist\extension\manifest.json" -Raw -Encoding UTF8 | ConvertFrom-Json
if (-not $Version -or (Get-Item -LiteralPath $Exe).VersionInfo.ProductVersion -ne $Version -or
    $Manifest.version -ne $Version -or (Get-Content -LiteralPath "$Exe.sha256" -Raw).Trim() -ne "$Hash  Keyfold.exe") {
    throw 'Check the release executable, extension and checksum before packaging.'
}

$Name = "Keyfold-v$Version-windows-x64"
$Build = Join-Path $Project ('target\package-' + [guid]::NewGuid().ToString('N'))
$Root = Join-Path $Build $Name
$Output = Join-Path $Project "output\releases\v$Version"
$Directories = @($Root, "$Root\extension\icons", "$Root\scripts", "$Root\notices", $Output)
New-Item -ItemType Directory -Path $Directories -Force | Out-Null
$Files = @(
    'Keyfold.exe', 'Keyfold.exe.sha256', 'app.keyfold.vault.json',
    'extension\manifest.json', 'extension\login.js', 'extension\popup.css',
    'extension\popup.html', 'extension\popup.js', 'extension\sites.js', 'extension\worker.js',
    'extension\icons\16.png', 'extension\icons\32.png', 'extension\icons\48.png', 'extension\icons\128.png'
)
foreach ($Relative in $Files) {
    $Source = Join-Path $Dist $Relative
    if ($Relative.StartsWith('extension\')) {
        $Original = Join-Path $Project "src\$Relative"
    } elseif ($Relative -eq 'app.keyfold.vault.json') {
        $Original = Join-Path $Project "src\platform\$Relative"
    } else {
        $Original = $Source
    }
    if ((Get-FileHash -LiteralPath $Source).Hash -ne (Get-FileHash -LiteralPath $Original).Hash) {
        throw "Unexpected file content in $Relative."
    }
    Copy-Item -LiteralPath $Source -Destination (Join-Path $Root $Relative)
}
Copy-Item -LiteralPath "$Project\LICENSE" -Destination $Root
Copy-Item -LiteralPath "$PSScriptRoot\browser.ps1" -Destination "$Root\scripts"
$Readme = [IO.File]::ReadAllLines("$Project\docs\windows.txt")
[IO.File]::WriteAllLines("$Root\README.txt", $Readme, [Text.UTF8Encoding]::new($true))

# Collect the exact license files of normal dependencies from Cargo's locked,
# local registry. No developer profiles or absolute paths enter the notice.
$Graph = & cargo tree --locked --offline --target $Target --edges normal --prefix none --format '{p}'
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$Packages = @{}
foreach ($Dependency in $Metadata.packages) {
    if ($Dependency.source) {
        $Packages["$($Dependency.name) v$($Dependency.version)"] = $Dependency
    }
}
$Names = $Graph | Where-Object { $_ -notmatch '^keyfold v' } |
    ForEach-Object { $_ -replace ' \(.*$', '' } | Sort-Object -Unique
if (-not $Names) { throw 'Missing dependency graph.' }
$Notices = [Text.StringBuilder]::new()
[void]$Notices.AppendLine('Keyfold - Rust dependency licenses and copyright notices')
foreach ($Id in $Names) {
    $Crate = $Packages[$Id]
    if (-not $Crate -or -not $Crate.license) { throw "Unrecognized dependency $Id." }
    $Directory = Split-Path -Parent $Crate.manifest_path
    $Texts = Get-ChildItem -LiteralPath $Directory -File | Where-Object {
        $_.Name -match '^(LICENSE|COPYING|COPYRIGHT|NOTICE|UNLICENSE)([-.].*)?$'
    } | Sort-Object Name
    if (-not $Texts) { throw "Missing license notice for $Id." }
    [void]$Notices.AppendLine().AppendLine("===== $Id ($($Crate.license)) =====")
    [void]$Notices.AppendLine("https://crates.io/crates/$($Crate.name)/$($Crate.version)")
    foreach ($Text in $Texts) {
        [void]$Notices.AppendLine().AppendLine($Text.Name)
        [void]$Notices.AppendLine([IO.File]::ReadAllText($Text.FullName).TrimEnd())
    }
}
[IO.File]::WriteAllText("$Root\notices\dependencies.txt", $Notices.ToString())
$Toolchain = & rustc --print sysroot
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$RustDocs = Join-Path $Toolchain 'share\doc\rust'
Copy-Item -LiteralPath "$RustDocs\COPYRIGHT-library.html" -Destination "$Root\notices"
foreach ($File in @('MIT.txt', 'Apache-2.0.txt')) {
    Copy-Item -LiteralPath "$RustDocs\licenses\$File" -Destination "$Root\notices\rust-$File"
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$Archive = Join-Path $Build "$Name.zip"
[IO.Compression.ZipFile]::CreateFromDirectory($Root, $Archive, [IO.Compression.CompressionLevel]::Optimal, $true)
$ZipHash = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
Copy-Item -LiteralPath $Archive -Destination $Output -Force
Set-Content -LiteralPath "$Output\$Name.zip.sha256" -Value "$ZipHash  $Name.zip" -Encoding Ascii
Write-Output "Packaged $Output\$Name.zip"
Write-Output "Notices for $($Names.Count) dependencies"
Write-Output "SHA-256 $ZipHash"
