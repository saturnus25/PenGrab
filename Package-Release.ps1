#requires -Version 5.1
[CmdletBinding()]
param(
    [string] $OutputDirectory,
    [string] $KeyPath,
    [switch] $InitializeKey
)
$ErrorActionPreference = 'Stop'
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $PSScriptRoot 'dist' }
if (-not $KeyPath) { $KeyPath = Join-Path $PSScriptRoot 'LocalDocs\ReleaseSigningKey.dpapi' }
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
$KeyPath = [IO.Path]::GetFullPath($KeyPath)
[IO.Directory]::CreateDirectory($OutputDirectory) | Out-Null
$utf8 = New-Object Text.UTF8Encoding($false)
if ($PSVersionTable.PSEdition -eq 'Desktop') {
    Add-Type -AssemblyName System.Security
} else {
    Add-Type -AssemblyName System.Security.Cryptography.ProtectedData
}
$scope = [Security.Cryptography.DataProtectionScope]::CurrentUser
function Set-SigningKey {
    param([Security.Cryptography.RSACryptoServiceProvider] $Signer)
    if (Test-Path -LiteralPath $KeyPath -PathType Leaf) {
        $hex = [IO.File]::ReadAllText($KeyPath).Trim()
        if ($hex -notmatch '^(?:[A-Fa-f0-9]{2})+$') { throw 'Invalid DPAPI signing key file.' }
        $protected = New-Object byte[] ($hex.Length / 2)
        for ($i = 0; $i -lt $protected.Length; $i++) {
            $protected[$i] = [Convert]::ToByte($hex.Substring($i * 2, 2), 16)
        }
        $clear = [Security.Cryptography.ProtectedData]::Unprotect($protected, $null, $scope)
        try { $Signer.FromXmlString([Text.Encoding]::Unicode.GetString($clear)) }
        finally { [Array]::Clear($clear, 0, $clear.Length) }
    } elseif ($InitializeKey) {
        [IO.Directory]::CreateDirectory((Split-Path -Parent $KeyPath)) | Out-Null
        $clear = [Text.Encoding]::Unicode.GetBytes($Signer.ToXmlString($true))
        try { $protected = [Security.Cryptography.ProtectedData]::Protect($clear, $null, $scope) }
        finally { [Array]::Clear($clear, 0, $clear.Length) }
        $stream = [IO.File]::Open($KeyPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        try {
            $keyBytes = $utf8.GetBytes([BitConverter]::ToString($protected).Replace('-',''))
            $stream.Write($keyBytes, 0, $keyBytes.Length)
        } finally { $stream.Dispose() }
    } else {
        throw 'Signing key missing. Initialize the key explicitly, then retain it for future releases.'
    }
}

function Write-ReleaseScripts {
    param([string] $PublicKey)
    $source = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'install.ps1'))
    $keySlots = [regex]::Matches($source, '(?m)^\$embeddedKey = ''(<RSAKeyValue><Modulus>[A-Za-z0-9+/=]+</Modulus><Exponent>[A-Za-z0-9+/=]+</Exponent></RSAKeyValue>)''\r?$')
    if ($keySlots.Count -ne 1) {
        throw 'The installer must have exactly one embedded public release key.'
    }
    $keySlot = $keySlots[0].Groups[1]
    $install = Join-Path $OutputDirectory 'install.ps1'
    $signedInstaller = $source.Remove($keySlot.Index, $keySlot.Length).Insert($keySlot.Index, $publicKey)
    $installDefault = '[string] $Mode = ''Install'''
    if ([regex]::Matches($signedInstaller, [regex]::Escape($installDefault)).Count -ne 1) {
        throw 'The installer must have exactly one default Install mode.'
    }
    $bootstrap = $signedInstaller.Replace($installDefault, '[string] $Mode = ''Run''')
    [IO.File]::WriteAllText($install, $signedInstaller, $utf8)
    [IO.File]::WriteAllText((Join-Path $OutputDirectory 'bootstrap.ps1'), $bootstrap, $utf8)
    [IO.File]::WriteAllText((Join-Path $OutputDirectory 'PenGrab.release-public.xml'), $publicKey, $utf8)
    return $install
}

function Write-SignedManifest {
    param([Security.Cryptography.RSACryptoServiceProvider] $Signer, [IO.FileInfo] $Bundle, [string] $Version)
    $checksum = (Get-FileHash -LiteralPath $Bundle.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $manifest = [ordered]@{
        schemaVersion = 1
        version = $version
        archive = $bundle.Name
        bytes = $bundle.Length
        sha256 = $checksum
    } | ConvertTo-Json -Compress
    $bytes = $utf8.GetBytes($manifest)
    [IO.File]::WriteAllBytes((Join-Path $OutputDirectory 'PenGrab.release.json'), $bytes)
    $signature = $Signer.SignData($bytes, 'SHA256')
    [IO.File]::WriteAllText((Join-Path $OutputDirectory 'PenGrab.release.sig'), [Convert]::ToBase64String($signature), $utf8)
}

$rsa = New-Object Security.Cryptography.RSACryptoServiceProvider 3072
try {
    $rsa.PersistKeyInCsp = $false
    Set-SigningKey $rsa
    $install = Write-ReleaseScripts ($rsa.ToXmlString($false))

    $cargo = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Cargo.toml'))
    $versionMatch = [regex]::Match($cargo, '(?m)^version = "(\d+\.\d+\.\d+)"\r?$')
    if (-not $versionMatch.Success) { throw 'Could not read the PenGrab release version.' }
    $version = $versionMatch.Groups[1].Value
    & (Join-Path $PSScriptRoot 'Package-Portable.ps1') -OutputDirectory $OutputDirectory -InstallerScript $install | Out-Host
    $bundle = Get-Item -LiteralPath (Join-Path $OutputDirectory "PenGrab-$version-windows-x64.zip")
    Write-SignedManifest $rsa $bundle $version
} finally { $rsa.Dispose() }
