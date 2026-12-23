[CmdletBinding()]
param(
    [ValidateSet('Install', 'Remove', 'Status')]
    [string]$Action = 'Status',
    [ValidateSet('Chrome', 'Edge', 'Both')]
    [string]$Browser = 'Both'
)
$ErrorActionPreference = 'Stop'
$Base = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$Package = if (Test-Path -LiteralPath (Join-Path $Base 'Cargo.toml') -PathType Leaf) {
    Join-Path $Base 'dist'
} else {
    $Base
}
$Name = 'app.keyfold.vault'
$Manifest = Join-Path $Package "$Name.json"
$Binary = Join-Path $Package 'Keyfold.exe'
$Extension = Join-Path $Package 'extension'
$Entries = [ordered]@{
    Chrome = "Software\Google\Chrome\NativeMessagingHosts\$Name"
    Edge = "Software\Microsoft\Edge\NativeMessagingHosts\$Name"
}

if ($Action -eq 'Install') {
    $Expected = (Get-Content -LiteralPath "$Binary.sha256" -Encoding Ascii -Raw).Split(' ')[0]
    if ((Get-FileHash -LiteralPath $Binary -Algorithm SHA256).Hash -ne $Expected) {
        Write-Error 'Keyfold release checksum mismatch.'
    }
    $Descriptor = Get-Content -LiteralPath $Manifest -Encoding UTF8 -Raw | ConvertFrom-Json
    $Origin = 'chrome-extension://dghbgahlgcmklleckcfclafjhefkmddd/'
    if ($Descriptor.name -ne $Name -or $Descriptor.path -ne 'Keyfold.exe' -or $Descriptor.type -ne 'stdio' -or
        $Descriptor.allowed_origins.Count -ne 1 -or $Descriptor.allowed_origins[0] -cne $Origin) {
        Write-Error 'Invalid native messaging descriptor.'
    }
    if (-not (Test-Path -LiteralPath (Join-Path $Extension 'manifest.json'))) {
        Write-Error 'Build the browser extension first.'
    }
}

$Hive = [Microsoft.Win32.Registry]::CurrentUser
foreach ($Item in $Entries.GetEnumerator()) {
    if ($Browser -ne 'Both' -and $Browser -ne $Item.Key) { continue }
    $Key = $Hive.OpenSubKey($Item.Value)
    $Current = $null
    if ($Key) {
        $Current = $Key.GetValue('')
        $Key.Close()
    }
    if ($Action -ne 'Status' -and $Current -and $Current -ne $Manifest) {
        Write-Error "Another Keyfold folder is registered for $($Item.Key). Run scripts\browser.ps1 -Action Remove in that folder first. No existing value was overwritten."
    }
}

foreach ($Item in $Entries.GetEnumerator()) {
    if ($Browser -ne 'Both' -and $Browser -ne $Item.Key) { continue }
    if ($Action -eq 'Install') {
        $Key = $Hive.CreateSubKey($Item.Value)
        $Key.SetValue('', $Manifest, [Microsoft.Win32.RegistryValueKind]::String)
        $Key.Close()
    } elseif ($Action -eq 'Remove') {
        $Key = $Hive.OpenSubKey($Item.Value, $true)
        if ($Key) {
            if ($Key.GetValue('') -eq $Manifest) { $Key.DeleteValue('') }
            $Empty = $Key.SubKeyCount -eq 0 -and $Key.ValueCount -eq 0
            $Key.Close()
            if ($Empty) { $Hive.DeleteSubKey($Item.Value, $false) }
        }
    }
    $Check = $Hive.OpenSubKey($Item.Value)
    $Ready = $false
    $OtherInstallation = $false
    if ($Check) {
        $Value = $Check.GetValue('')
        $Ready = $Value -eq $Manifest
        $OtherInstallation = [bool]$Value -and -not $Ready
        $Check.Close()
    }
    if (($Action -eq 'Install' -and -not $Ready) -or ($Action -eq 'Remove' -and $Ready)) {
        Write-Error "Native messaging registration check failed for $($Item.Key)."
    }
    [pscustomobject]@{
        Browser = $Item.Key
        Registered = $Ready
        OtherInstallation = $OtherInstallation
        Extension = $Extension
    }
}
