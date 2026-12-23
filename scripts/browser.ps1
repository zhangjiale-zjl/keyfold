[CmdletBinding()]
param(
    [ValidateSet('Install', 'Remove', 'Status')]
    [string]$Action = 'Status',
    [ValidateSet('Chrome', 'Edge', 'Both')]
    [string]$Browser = 'Both'
)
$ErrorActionPreference = 'Stop'
$Base = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$Package = Join-Path $Base 'dist'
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
    if ($Current -and $Current -ne $Manifest) {
        Write-Error "A different native host is registered for $($Item.Key). No existing value was overwritten."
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
    if ($Check) {
        $Ready = $Check.GetValue('') -eq $Manifest
        $Check.Close()
    }
    if (($Action -eq 'Install' -and -not $Ready) -or ($Action -eq 'Remove' -and $Ready)) {
        Write-Error "Native messaging registration check failed for $($Item.Key)."
    }
    [pscustomobject]@{ Browser = $Item.Key; Registered = $Ready; Extension = $Extension }
}
