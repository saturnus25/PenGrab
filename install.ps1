#requires -Version 5.1
[CmdletBinding()]
param(
    [ValidateSet('Install','Update','Run','Check','Packages')][string] $Mode = 'Install',
    [string] $InstallPath,
    [switch] $ChoosePath,
    [string] $ReleaseDirectory,
    [string] $Version,
    [string] $PublicKeyPath,
    [string[]] $ToolId = @(),
    [string[]] $CategoryId = @(),
    [ValidateSet('Install','Upgrade')][string] $PackageAction = 'Install',
    [string] $ToolInstallPath,
    [switch] $NonInteractive,
    [switch] $DryRun,
    [switch] $Json,
    [switch] $NoLaunch,
    [switch] $Confirmed,
    [int] $WaitForProcessId,
    [string] $ResultPath
)
$ErrorActionPreference = 'Stop'
# Public verification key for the official release channel.
$embeddedKey = '<RSAKeyValue><Modulus>mrbXtPutmZGP6cjs1+uZHFsocGidEADFOgIAXrHH+h1gZ9/nya6mz5jTa0GFkL/B1FwLW23Y51RJLsUp4ZvqTkCumlQ5ch/b4NgGMNHBIU6VUlIT8213dTcPam5rGvISDIyHDChXrhYxi9nR6RjNaigAaHhO25r/HqIh51StkBtaieme/byrWQDNrBCOi3v3UcBf1YDin9kgMaEuLhQ6n04CGCP1QFO9B0+SY1aUWqKDeR7qVWEFcs8D1fc9fowJFkJH8ePAQimBZlT8UMovhruW08nF5+wk/3fD31j37FTSok1en6WKVYmVSghSAhAZiG3kaHziW1zFaVArsj82EMsfw9umkrnoLKPsCi3PWoXRUTei/RiHhjhOQn9u4wfA82FalAHQic7Ku0NmbUpOZmF5FiJIsSgahLzF8TO76CEjvOUmHrZ05pKfa/xfjUi32esjiIPdgqpRT0GHbS4WLwVdc4AfEvrAI9n2j21FSRh9Shf6HkFQU4oQPvcXhcrt</Modulus><Exponent>AQAB</Exponent></RSAKeyValue>'
$repository = 'https://github.com/saturnus25/PenGrab/releases'
$installerText = $MyInvocation.MyCommand.ScriptBlock.Ast.Extent.Text
$fromFile = $MyInvocation.MyCommand.CommandType -eq [Management.Automation.CommandTypes]::ExternalScript
$script:resultCode = 5
$verifiedResultPath = $null
$selection = @($ToolId).Count + @($CategoryId).Count -gt 0
$allowPrompts = -not ($NonInteractive -or $DryRun -or $Confirmed)
$report = [ordered]@{ schemaVersion = 1; mode = $Mode.ToLowerInvariant(); outcome = 'complete' }

function Stop-PenGrab {
    param([int] $Code, [string] $Message)
    $script:resultCode = $Code
    throw $Message
}

function Resolve-AbsolutePath {
    param([string] $Path, [string] $Parameter)
    if ($Path -notmatch '^(?:[A-Za-z]:[\\/]|\\\\[^\\/]+[\\/][^\\/]+[\\/])' -or $Path -match '[\x00-\x1f]') {
        Stop-PenGrab 2 "$Parameter requires an absolute Windows path."
    }
    return [IO.Path]::GetFullPath($Path)
}

function Select-InstallPath {
    param([string] $DefaultPath, [switch] $BrowseFirst)
    $chooser = @'
$ErrorActionPreference = 'Stop'
if (-not [Environment]::UserInteractive) { exit 1 }
Add-Type -AssemblyName System.Windows.Forms
[Windows.Forms.Application]::EnableVisualStyles()

@@DESTINATION_CHECKS@@

$form = New-Object Windows.Forms.Form -Property @{
    Text = 'Install PenGrab'
    ClientSize = [Drawing.Size]::new(560, 176)
    AutoScaleMode = 'Dpi'
    AutoScaleDimensions = [Drawing.SizeF]::new(96, 96)
    StartPosition = 'CenterScreen'
    FormBorderStyle = 'FixedDialog'
    MaximizeBox = $false
    MinimizeBox = $false
    ShowIcon = $false
}
$label = New-Object Windows.Forms.Label -Property @{
    Text = 'Choose where to install PenGrab.'
    Location = [Drawing.Point]::new(18, 18)
    AutoSize = $true
}
$folder = New-Object Windows.Forms.TextBox -Property @{
    AccessibleName = 'Installation folder'
    Text = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('@@DEFAULT_PATH@@'))
    Location = [Drawing.Point]::new(18, 50)
    Size = [Drawing.Size]::new(418, 24)
    ReadOnly = $true
    TabIndex = 0
}
$browse = New-Object Windows.Forms.Button -Property @{
    Text = '&Browse...'
    Location = [Drawing.Point]::new(446, 47)
    Size = [Drawing.Size]::new(96, 28)
    TabIndex = 1
}
$install = New-Object Windows.Forms.Button -Property @{
    Text = '&Install'
    Location = [Drawing.Point]::new(344, 133)
    Size = [Drawing.Size]::new(96, 28)
    TabIndex = 2
}
$cancel = New-Object Windows.Forms.Button -Property @{
    Text = 'Cancel'
    Location = [Drawing.Point]::new(446, 133)
    Size = [Drawing.Size]::new(96, 28)
    DialogResult = 'Cancel'
    TabIndex = 3
}
$status = New-Object Windows.Forms.Label -Property @{
    Location = [Drawing.Point]::new(18, 85)
    Size = [Drawing.Size]::new(524, 36)
}
$form.Controls.AddRange(@($label, $folder, $browse, $status, $install, $cancel))
$form.AcceptButton = $install
$form.CancelButton = $cancel

function Update-DestinationStatus {
    param([switch] $ShowError)
    $folder.Tag = $null
    $install.Text = '&Install'
    try {
        $destination = Get-InstallDestination -Destination $folder.Text -Preflight
        $install.Enabled = $destination.Code -eq 0
        if ($destination.Version) {
            $install.Text = '&Continue'
            $status.Text = if ($destination.Version -eq '0.0.0') {
                'An existing portable PenGrab copy was found. Your preferences will be kept.'
            } else {
                "PenGrab $($destination.Version) is installed here. Your preferences will be kept."
            }
        } elseif ($destination.Occupied) {
            $nested = Join-Path $folder.Text 'PenGrab'
            if ((Get-InstallDestination -Destination $nested -Preflight).Version) {
                $folder.Tag = $nested
                $status.Text = 'PenGrab is in the PenGrab subfolder. Use Browse to select it.'
            } else {
                $status.Text = 'This folder contains other files. Use Browse to choose or create an empty folder.'
            }
        } elseif ($destination.Message) {
            $status.Text = $destination.Message
        } elseif ($destination.NeedsAccess) {
            $status.Text = 'Windows may require administrator permission to inspect this folder.'
        } else {
            $status.Text = 'Ready to install in this folder.'
        }
    } catch {
        $install.Enabled = $false
        $status.Text = 'This folder could not be checked. Use Browse to choose another folder.'
    }
    if ($ShowError -and -not $install.Enabled) {
        $detail = $folder.Text + [Environment]::NewLine + [Environment]::NewLine + $status.Text
        [void][Windows.Forms.MessageBox]::Show($form, $detail, 'Invalid installation folder', 'OK', 'Error')
    }
}

$browse.Add_Click({
    $picker = New-Object Windows.Forms.FolderBrowserDialog
    try {
        $picker.Description = 'Choose or create the folder for PenGrab.'
        $start = if ($folder.Tag) { [string]$folder.Tag } else { $folder.Text }
        while ($start -and -not [IO.Directory]::Exists($start)) {
            $start = [IO.Path]::GetDirectoryName($start)
        }
        if ($start) { $picker.SelectedPath = $start }
        if ($picker.ShowDialog($form) -eq [Windows.Forms.DialogResult]::OK) {
            $folder.Text = $picker.SelectedPath
            Update-DestinationStatus -ShowError
        }
    } finally { $picker.Dispose() }
})
$install.Add_Click({
    Update-DestinationStatus -ShowError
    if ($install.Enabled) { $form.DialogResult = 'OK' }
})
$form.Add_Shown({
    $form.Activate()
    if (@@BROWSE_FIRST@@) { $browse.PerformClick() }
    else { Update-DestinationStatus -ShowError }
})
try {
    Update-DestinationStatus
    if ($form.ShowDialog() -ne [Windows.Forms.DialogResult]::OK) { exit 7 }
    [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($folder.Text))
} finally { $form.Dispose() }
'@
    $checks = @(
        "function Read-InstalledVersion { ${function:Read-InstalledVersion} }"
        "function Get-InstallDestination { ${function:Get-InstallDestination} }"
    ) -join "`n"
    $defaultBytes = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($DefaultPath))
    $chooser = $chooser.Replace('@@DESTINATION_CHECKS@@', $checks)
    $chooser = $chooser.Replace('@@DEFAULT_PATH@@', $defaultBytes).Replace('@@BROWSE_FIRST@@', [string][int][bool]$BrowseFirst)
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($chooser))
    $shell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $dialogExit = 1
    try {
        $chosen = & $shell -NoLogo -NoProfile -NonInteractive -Sta -EncodedCommand $encoded 2>$null
        $dialogExit = $LASTEXITCODE
    } catch {}
    if ($dialogExit -eq 7) { Stop-PenGrab 7 'Installation cancelled.' }
    if ($dialogExit -eq 0 -and $chosen) {
        return [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($chosen))
    }
    Write-Warning 'The installation window could not open. Choose a folder in this terminal.'
}

function Remove-OwnDirectory {
    param([string] $Path, [string] $Parent, [string] $Prefix)
    if (-not $Path -or -not (Test-Path -LiteralPath $Path -PathType Container)) { return }
    $actual = (Resolve-Path -LiteralPath $Path).ProviderPath
    $separators = [char[]]@('\', '/')
    $actualParent = (Split-Path -Parent $actual).TrimEnd($separators)
    if ($actual -eq $Path -and $actualParent -eq $Parent.TrimEnd($separators) -and
        (Split-Path -Leaf $actual).StartsWith($Prefix, [StringComparison]::Ordinal) -and
        -not ((Get-Item -LiteralPath $actual).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        Remove-Item -LiteralPath $actual -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Get-ReleaseFile {
    param([string] $Name, [string] $Destination, [string] $Tag)
    if ($ReleaseDirectory) {
        Copy-Item -LiteralPath (Join-Path $ReleaseDirectory $Name) -Destination $Destination
    } else {
        $route = if ($Tag) { "download/v$Tag" } else { 'latest/download' }
        try {
            Invoke-WebRequest -Uri "$repository/$route/$Name" -UseBasicParsing -TimeoutSec 20 -OutFile $Destination
        } catch {
            try {
                $retry = $_.Exception.Response.Headers['Retry-After']
                if ($retry -match '^\d{1,8}$') { $report.retryAfterSeconds = [int]$retry }
            } catch {}
            throw
        }
    }
}

function Read-Release {
    param([string] $Folder)
    $key = if ($PublicKeyPath) { [IO.File]::ReadAllText($PublicKeyPath) } else { $embeddedKey }
    if ($key -notmatch '^<RSAKeyValue><Modulus>') { Stop-PenGrab 3 'A trusted release public key is required.' }
    $manifest = Join-Path $Folder 'PenGrab.release.json'
    $signature = Join-Path $Folder 'PenGrab.release.sig'
    Get-ReleaseFile 'PenGrab.release.json' $manifest $Version
    Get-ReleaseFile 'PenGrab.release.sig' $signature $Version
    $bytes = [IO.File]::ReadAllBytes($manifest)
    $signed = [Convert]::FromBase64String([IO.File]::ReadAllText($signature).Trim())
    $rsa = New-Object Security.Cryptography.RSACryptoServiceProvider
    try {
        $rsa.PersistKeyInCsp = $false
        $rsa.FromXmlString($key)
        if (-not $rsa.VerifyData($bytes, 'SHA256', $signed)) { Stop-PenGrab 3 'Invalid PenGrab release signature.' }
    } finally { $rsa.Dispose() }
    $release = [Text.Encoding]::UTF8.GetString($bytes).TrimStart([char]0xFEFF) | ConvertFrom-Json
    if ($release.schemaVersion -ne 1 -or $release.version -notmatch '^\d+\.\d+\.\d+$' -or
        ($Version -and $release.version -ne $Version) -or
        $release.archive -cne "PenGrab-$($release.version)-windows-x64.zip" -or
        $release.sha256 -notmatch '^[A-Fa-f0-9]{64}$' -or [long]$release.bytes -le 0) {
        Stop-PenGrab 3 'Invalid signed PenGrab release metadata.'
    }
    return $release
}

function Read-VerifiedArchive {
    param($Release, [string] $Folder)
    $archive = Join-Path $Folder $Release.archive
    Get-ReleaseFile $Release.archive $archive $Release.version
    if ((Get-Item -LiteralPath $archive).Length -ne [long]$Release.bytes -or $Release.bytes -gt 268435456) {
        Stop-PenGrab 3 'PenGrab archive length did not match.'
    }
    $bytes = [IO.File]::ReadAllBytes($archive)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $hex = [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-','') }
    finally { $sha.Dispose() }
    if ($bytes.Length -ne [long]$Release.bytes -or $hex -ine $Release.sha256) {
        Stop-PenGrab 3 'PenGrab archive SHA-256 did not match.'
    }
    return ,$bytes
}

function Expand-VerifiedRelease {
    param([byte[]] $Bytes, [string] $Folder)
    Add-Type -AssemblyName System.IO.Compression
    $buffer = New-Object IO.MemoryStream(,$Bytes)
    $zip = New-Object IO.Compression.ZipArchive($buffer, [IO.Compression.ZipArchiveMode]::Read)
    $entries = @{}
    try {
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName.Replace('\','/')
            if ($name -notmatch '^PenGrab/(?:[A-Za-z0-9._-]+/)*[A-Za-z0-9._-]+/?$' -or
                ($name -split '/') -contains '..' -or ($name -split '/') -contains '.' -or
                $entries.ContainsKey($name.TrimEnd('/'))) {
                Stop-PenGrab 3 'Unexpected path in the signed archive.'
            }
            $entries.Add($name.TrimEnd('/'), $true)
            $destination = Join-Path $Folder ($name.Replace('/','\'))
            if ($name.EndsWith('/')) {
                [IO.Directory]::CreateDirectory($destination) | Out-Null
            } else {
                [IO.Directory]::CreateDirectory((Split-Path -Parent $destination)) | Out-Null
                $inputStream = $entry.Open()
                try {
                    $outputStream = [IO.File]::Open($destination, [IO.FileMode]::CreateNew)
                    try { $inputStream.CopyTo($outputStream) }
                    finally { $outputStream.Dispose() }
                } finally { $inputStream.Dispose() }
            }
        }
    } finally { $zip.Dispose(); $buffer.Dispose() }
    foreach ($required in 'PenGrab.exe','PenGrab.bat','data/tools.json','data/categories.json','install.ps1','config/release-version') {
        if (-not $entries.ContainsKey("PenGrab/$required")) { Stop-PenGrab 3 "Incomplete archive. Missing $required." }
    }
    return (Join-Path $Folder 'PenGrab')
}

function Read-InstalledVersion {
    param([string] $Folder)
    $exe = Join-Path $Folder 'PenGrab.exe'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { return $null }
    $versionPath = Join-Path $Folder 'config\release-version'
    if (Test-Path -LiteralPath $versionPath -PathType Leaf) {
        $value = [IO.File]::ReadAllText($versionPath).Trim()
        if ($value -match '^\d+\.\d+\.\d+$') { return $value }
    }
    if ((Test-Path -LiteralPath (Join-Path $Folder 'config\portable') -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $Folder 'data\tools.json') -PathType Leaf)) {
        return '0.0.0'
    }
    return $null
}

function Get-InstallDestination {
    param([string] $Destination, [switch] $Preflight)
    if ($Destination -eq [IO.Path]::GetPathRoot($Destination) -or -not (Split-Path -Parent $Destination)) {
        return @{ Code = 2; Message = 'Choose a PenGrab subdirectory.' }
    }
    try {
        if (-not (Test-Path -LiteralPath $Destination -ErrorAction Stop)) { return @{ Code = 0 } }
        $record = Get-Item -LiteralPath $Destination -Force -ErrorAction Stop
        if (-not $record.PSIsContainer -or ($record.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            return @{ Code = 4; Message = 'The destination must be a regular directory.' }
        }
        $installed = Read-InstalledVersion $Destination
        if ($installed) { return @{ Code = 0; Version = $installed } }
        if (Get-ChildItem -LiteralPath $Destination -Force -ErrorAction Stop | Select-Object -First 1) {
            return @{ Code = 4; Occupied = $true; Message = 'Choose an empty directory or an existing PenGrab directory.' }
        }
        return @{ Code = 0 }
    } catch [UnauthorizedAccessException] {
        if (-not $Preflight) { throw }
        return @{ Code = 0; NeedsAccess = $true }
    }
}

function Invoke-PackageSelection {
    param([string] $Folder, [switch] $Plan)
    $exe = Join-Path $Folder 'PenGrab.exe'
    $cli = @('--apply', $PackageAction.ToLowerInvariant(), '--non-interactive', '--json')
    foreach ($id in $ToolId) { $cli += @('--tool', $id) }
    foreach ($id in $CategoryId) { $cli += @('--category', $id) }
    if ($ToolInstallPath) { $cli += @('--location', $ToolInstallPath) }
    if ($Plan) { $cli += '--dry-run' }
    $lines = & $exe @cli
    $code = $LASTEXITCODE
    $report.packages = ($lines -join "`n") | ConvertFrom-Json
    if ($code -ne 0) {
        $report.outcome = 'incomplete'
        $script:resultCode = $code
    }
}

function Install-FromStage {
    param([byte[]] $Bytes, [string] $Destination, [string] $ExpectedVersion)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $id = [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($Destination.ToLowerInvariant()))).Replace('-','') }
    finally { $sha.Dispose() }
    $mutex = New-Object Threading.Mutex($false, "Local\PenGrab-install-$id")
    $held = $false
    try {
        try { $held = $mutex.WaitOne(0) }
        catch [Threading.AbandonedMutexException] { $held = $true }
        if (-not $held) { Stop-PenGrab 4 'Another PenGrab installer is using this destination.' }
        Set-InstalledFolder $Bytes $Destination $ExpectedVersion
    } finally {
        if ($held) { $mutex.ReleaseMutex() }
        $mutex.Dispose()
    }
}

function Set-InstalledFolder {
    param([byte[]] $Bytes, [string] $Destination, [string] $ExpectedVersion)
    $target = Get-InstallDestination $Destination
    if ($target.Code) { Stop-PenGrab $target.Code $target.Message }
    $parent = Split-Path -Parent $Destination
    $token = [Guid]::NewGuid().ToString('N')
    $replacement = Join-Path $parent ".pengrab-stage-$token"
    $staged = Join-Path $replacement 'PenGrab'
    $backup = Join-Path $parent ".pengrab-previous-$token"
    $moved = $false
    $committed = $false
    [IO.Directory]::CreateDirectory($parent) | Out-Null
    try {
        [IO.Directory]::CreateDirectory($replacement) | Out-Null
        $staged = Expand-VerifiedRelease $Bytes $replacement
        $preferences = Join-Path $Destination 'config\preferences.json'
        if (Test-Path -LiteralPath $preferences -PathType Leaf) {
            Copy-Item -LiteralPath $preferences -Destination (Join-Path $staged 'config\preferences.json') -Force
        }
        if (Test-Path -LiteralPath $Destination -PathType Container) {
            [IO.Directory]::Move($Destination, $backup)
            $moved = $true
        }
        [IO.Directory]::Move($staged, $Destination)
        $committed = $true
        if ((Read-InstalledVersion $Destination) -ne $ExpectedVersion) {
            throw 'The installed executable failed its version check.'
        }
        if ($moved) { $report.previousPath = $backup }
    } catch {
        if ($committed) { [IO.Directory]::Move($Destination, $staged) }
        if ($moved) { [IO.Directory]::Move($backup, $Destination) }
        throw
    } finally { Remove-OwnDirectory $replacement $parent '.pengrab-stage-' }
}

function Invoke-ElevatedInstall {
    if ($PublicKeyPath) { Stop-PenGrab 4 'Elevation requires the release installer with its embedded public key.' }
    # The elevated run is unattended. Omit the setup UI to stay within the Windows command-line limit.
    $sourceAst = [ScriptBlock]::Create($installerText).Ast
    $setup = $sourceAst.Find({
        param($node)
        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Select-InstallPath'
    }, $false).Extent
    $unattendedSource = $installerText.Remove($setup.StartOffset, $setup.EndOffset - $setup.StartOffset)
    $payload = @{
        Script = $unattendedSource
        Parameters = @{
            InstallPath = $InstallPath; Mode = $Mode; Version = $Version; ReleaseDirectory = $ReleaseDirectory
            NonInteractive = $true; NoLaunch = $true
        }
    } | ConvertTo-Json -Compress
    $sourceBytes = [Text.Encoding]::UTF8.GetBytes($payload)
    $memory = New-Object IO.MemoryStream
    $compressor = New-Object IO.Compression.GZipStream($memory, [IO.Compression.CompressionMode]::Compress, $true)
    try { $compressor.Write($sourceBytes, 0, $sourceBytes.Length) }
    finally { $compressor.Dispose() }
    $source = [Convert]::ToBase64String($memory.ToArray())
    $memory.Dispose()
    $command = @'
$m=New-Object IO.MemoryStream(,[Convert]::FromBase64String('__SOURCE__'))
$z=New-Object IO.Compression.GZipStream($m,[IO.Compression.CompressionMode]::Decompress)
$r=New-Object IO.StreamReader($z)
$p=ConvertFrom-Json ($r.ReadToEnd())
$r.Dispose()
$a=@{}
$p.Parameters.PSObject.Properties | ForEach-Object { if ($_.Value) { $a[$_.Name]=$_.Value } }
& ([ScriptBlock]::Create($p.Script)) @a
exit $LASTEXITCODE
'@
    $command = $command.Replace('__SOURCE__', $source)
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command))
    $powershell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    try {
        $process = Start-Process -FilePath $powershell -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile','-EncodedCommand',$encoded
        return $process.ExitCode
    } catch { Stop-PenGrab 4 'Elevation was declined or unavailable.' }
}

function Assert-InstallerArguments {
    if ($Version -and $Version -notmatch '^\d+\.\d+\.\d+$') { Stop-PenGrab 2 'Version requires major.minor.patch.' }
    if ($NonInteractive -and $Mode -eq 'Run' -and -not $selection -and -not $DryRun) {
        Stop-PenGrab 2 'Non-interactive Run requires ToolId or CategoryId.'
    }
    if ($Mode -eq 'Packages' -and -not $selection) { Stop-PenGrab 2 'Select ToolId or CategoryId.' }
    if ($ToolInstallPath -and -not $selection) { Stop-PenGrab 2 'ToolInstallPath requires a package selection.' }
    if ($Mode -eq 'Check' -and $selection) { Stop-PenGrab 2 'Check cannot execute a package selection.' }
    if ($Mode -eq 'Run' -and $InstallPath) { Stop-PenGrab 2 'Run stages PenGrab in a temporary directory.' }
    if ($ChoosePath -and ($Mode -ne 'Install' -or -not $allowPrompts -or $InstallPath)) {
        Stop-PenGrab 2 'ChoosePath requires interactive Install without InstallPath, DryRun or Confirmed.'
    }
}

function Resolve-InstallTarget {
    if ($InstallPath) {
        return @{ Path = Resolve-AbsolutePath $InstallPath 'InstallPath'; Confirmed = $false }
    }

    $path = Join-Path $env:LOCALAPPDATA 'Programs\PenGrab'
    if ($Mode -eq 'Install' -and $allowPrompts) {
        $chosen = Select-InstallPath -DefaultPath $path -BrowseFirst:$ChoosePath
        if ($chosen) {
            return @{ Path = Resolve-AbsolutePath $chosen 'InstallPath'; Confirmed = $true }
        }
        $entered = (Read-Host "Install folder (absolute path, Enter for $path)").Trim()
        if ($entered) { $path = $entered.Trim('"') }
    }
    return @{ Path = Resolve-AbsolutePath $path 'InstallPath'; Confirmed = $false }
}

function Assert-InstallTarget {
    $target = Get-InstallDestination -Destination $InstallPath -Preflight
    if ($target.Code) { Stop-PenGrab $target.Code $target.Message }
    if ($NonInteractive -and $target.NeedsAccess) { Stop-PenGrab 4 'The chosen path requires elevation.' }
    if ($Mode -eq 'Update' -and -not $target.Version) {
        Stop-PenGrab 2 'Point InstallPath to an existing PenGrab installation.'
    }
    return $target
}

function Invoke-InstalledPackages {
    if (-not (Read-InstalledVersion $InstallPath)) { Stop-PenGrab 2 'Point InstallPath to a PenGrab folder.' }
    if ($allowPrompts -and
        (Read-Host 'Apply the selected user-scope portable packages? [y/N]') -notmatch '^(y|yes|s|si)$') {
        Stop-PenGrab 7 'Cancelled.'
    }
    $script:resultCode = 0
    Invoke-PackageSelection $InstallPath -Plan:$DryRun
}

function Install-RequestedRelease {
    param([byte[]] $Bytes, [string] $ReleaseVersion)
    try {
        Install-FromStage $Bytes $InstallPath $ReleaseVersion
    } catch [UnauthorizedAccessException] {
        if ($NonInteractive) { Stop-PenGrab 4 'The chosen path requires elevation.' }
        if ((Read-Host 'The destination needs administrator permission. Continue with UAC? [y/N]') -notmatch '^(y|yes|s|si)$') {
            Stop-PenGrab 4 'Elevation declined.'
        }
        $elevated = Invoke-ElevatedInstall
        if ($elevated -ne 0) { Stop-PenGrab 4 "Elevated install returned $elevated." }
    }
}

function Invoke-ReleaseOperation {
    param([switch] $DestinationConfirmed, [switch] $InspectionDeferred)
    $tempParent = (Resolve-Path -LiteralPath ([IO.Path]::GetTempPath())).ProviderPath
    $work = Join-Path $tempParent ('PenGrab-release-' + [Guid]::NewGuid().ToString('N'))
    $oldTls = [Net.ServicePointManager]::SecurityProtocol
    try {
        [IO.Directory]::CreateDirectory($work) | Out-Null
        [Net.ServicePointManager]::SecurityProtocol = $oldTls -bor [Net.SecurityProtocolType]::Tls12
        $script:resultCode = 3
        $release = Read-Release $work
        $report.version = $release.version
        $report.installedVersion = if (-not $InspectionDeferred) { Read-InstalledVersion $InstallPath }
        $update = $report.installedVersion -and ([version]$release.version -gt [version]$report.installedVersion)
        $report.updateAvailable = [bool]$update

        if ($Mode -eq 'Check') {
            $script:resultCode = 0
            return
        }
        if ($Mode -eq 'Update') {
            if (-not $report.installedVersion) { Stop-PenGrab 2 'Point InstallPath to an existing PenGrab installation.' }
            if (-not $update -and -not $selection) {
                $report.outcome = 'up_to_date'
                $script:resultCode = 0
                return
            }
        }

        $bytes = Read-VerifiedArchive $release $work
        $script:resultCode = 5
        if ($allowPrompts -and -not $DestinationConfirmed -and $Mode -ne 'Run' -and
            (Read-Host "Install PenGrab $($release.version) in $InstallPath? [y/N]") -notmatch '^(y|yes|s|si)$') {
            Stop-PenGrab 7 'Cancelled.'
        }

        $bundle = $null
        if ($selection -or $Mode -eq 'Run') {
            $bundle = Expand-VerifiedRelease $bytes (Join-Path $work 'extract')
        }
        if ($selection) {
            Invoke-PackageSelection $bundle -Plan
            if ($report.packages.outcome -ne 'planned') { Stop-PenGrab 2 'The package selection is invalid.' }
        }
        if ($DryRun) {
            $report.outcome = 'planned'
            $report.installPath = if ($Mode -ne 'Run') { $InstallPath }
            $script:resultCode = 0
            return
        }

        if ($WaitForProcessId) {
            $existing = Get-Process -Id $WaitForProcessId -ErrorAction SilentlyContinue
            if ($existing -and -not $existing.WaitForExit(15000)) { Stop-PenGrab 5 'PenGrab is still running.' }
        }
        $location = $bundle
        if ($Mode -ne 'Run') {
            if ($Mode -ne 'Update' -or $update) {
                Install-RequestedRelease $bytes $release.version
            }
            $location = $InstallPath
            $report.installPath = $location
        }

        $script:resultCode = 0
        if ($selection) { Invoke-PackageSelection $location }
        if ($NonInteractive -or $Json -or $NoLaunch) { return }
        if ($Mode -eq 'Run') {
            [IO.File]::WriteAllText((Join-Path $location 'config\temporary'), '')
        }
        $exe = Join-Path $location 'PenGrab.exe'
        & $exe
        if ($LASTEXITCODE -ne 0) { Stop-PenGrab 5 "PenGrab exited with status $LASTEXITCODE." }
    } finally {
        [Net.ServicePointManager]::SecurityProtocol = $oldTls
        Remove-OwnDirectory $work $tempParent 'PenGrab-release-'
    }
}

try {
    Assert-InstallerArguments
    if ($ResultPath) { $verifiedResultPath = Resolve-AbsolutePath $ResultPath 'ResultPath' }
    if ($ReleaseDirectory) { $ReleaseDirectory = Resolve-AbsolutePath $ReleaseDirectory 'ReleaseDirectory' }
    if ($PublicKeyPath) { $PublicKeyPath = Resolve-AbsolutePath $PublicKeyPath 'PublicKeyPath' }
    if ($ToolInstallPath) { $ToolInstallPath = Resolve-AbsolutePath $ToolInstallPath 'ToolInstallPath' }
    $destination = Resolve-InstallTarget
    $InstallPath = $destination.Path

    if ($Mode -eq 'Packages') {
        Invoke-InstalledPackages
    } else {
        $target = if ($Mode -in 'Install','Update') { Assert-InstallTarget }
        Invoke-ReleaseOperation -DestinationConfirmed:$destination.Confirmed -InspectionDeferred:([bool]$target.NeedsAccess)
    }
} catch {
    $report.outcome = 'error'
    $report.message = $_.Exception.Message
}
$report.exitCode = $script:resultCode
$resultJson = $report | ConvertTo-Json -Depth 10 -Compress
if ($verifiedResultPath) {
    try { [IO.File]::WriteAllText($verifiedResultPath, $resultJson) }
    catch {
        if ($script:resultCode -eq 0) { $script:resultCode = 5 }
        $report.reportError = $_.Exception.Message
        $report.exitCode = $script:resultCode
        $resultJson = $report | ConvertTo-Json -Depth 10 -Compress
    }
}
if ($Json) { $resultJson }
elseif ($report.message) { [Console]::Error.WriteLine($report.message) }
else { Write-Output "PenGrab $($report.outcome)" }
if ($fromFile) { exit $script:resultCode }
$global:LASTEXITCODE = $script:resultCode
