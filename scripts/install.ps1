# Installs the prebuilt `margincode` CLI and its alias `av` for Windows from a GitHub release:
#
#   irm https://open.margincode.dev/install.ps1 | iex
#
# MARGINCODE_VERSION      a release tag (`release/0.0.20`, `v0.1.0`); default: the newest release,
#                         pre-releases included
# MARGINCODE_INSTALL_DIR  where the binaries go; default: %LOCALAPPDATA%\margincode\bin
# MARGINCODE_NO_MODIFY_PATH=1  leave the user PATH as it is
#
# Windows gets the CLI only: the daemon runs in Docker Desktop or WSL, or is Margincode Cloud
# (`av login`). Works in Windows PowerShell 5.1 and PowerShell 7.

function Install-Margincode {
    $ErrorActionPreference = 'Stop'
    # Windows PowerShell 5.1's progress bar makes Invoke-WebRequest many times slower.
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'margincode-dev/open-margincode'
    function Say([string]$msg) { Write-Host "margincode install: $msg" }

    # One PATH entry as it compares: no quotes or spaces around it, %VAR% expanded, backslashes,
    # no trailing backslash except on a drive root (C:\).
    function Get-PathEntry([string]$entry) {
        $e = [Environment]::ExpandEnvironmentVariables($entry.Trim().Trim('"')).Replace('/', '\')
        if ($e.Length -gt 3) { $e = $e.TrimEnd('\') }
        $e
    }

    # A download from GitHub can stall with no bytes; without a timeout Invoke-WebRequest waits
    # forever. PowerShell 7.4+ can also time out a stalled read (OperationTimeoutSeconds).
    function Get-Web([string]$url, [string]$out) {
        $p = @{ UseBasicParsing = $true; Uri = $url; TimeoutSec = 60 }
        if ((Get-Command Invoke-WebRequest).Parameters.ContainsKey('OperationTimeoutSeconds')) { $p.OperationTimeoutSeconds = 60 }
        if ($out) { $p.OutFile = $out }
        for ($try = 1; ; $try++) {
            try { return Invoke-WebRequest @p }
            catch {
                # A 4xx answer (404 for a missing release) will not change on a retry; 408, 429,
                # 5xx and network errors may. PSObject.Properties keeps this safe under StrictMode.
                $status = 0
                $resp = $_.Exception.PSObject.Properties['Response']
                if ($resp -and $resp.Value) { $status = [int]$resp.Value.StatusCode }
                $permanent = $status -ge 400 -and $status -lt 500 -and $status -ne 408 -and $status -ne 429
                if ($try -ge 3 -or $permanent) { throw }
                Say "retrying $url ($($_.Exception.Message))"
            }
        }
    }

    # The one Windows target .github/workflows/release.yml builds; Windows on Arm runs it emulated.
    $arch = $env:PROCESSOR_ARCHITEW6432
    if (-not $arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
    if ($arch -ne 'AMD64' -and $arch -ne 'ARM64') {
        throw "margincode install: no prebuilt binary for Windows $arch"
    }
    $target = 'x86_64-pc-windows-msvc'

    # `/releases/latest` skips pre-releases, so take the first (newest) entry of the list instead.
    $tag = $env:MARGINCODE_VERSION
    if (-not $tag) {
        # GitHub answers this 60 times an hour for one address, which an office or a VPN shares.
        try {
            $releases = (Get-Web "https://api.github.com/repos/$repo/releases?per_page=1").Content | ConvertFrom-Json
            $tag = @($releases)[0].tag_name
        } catch { }
        if (-not $tag) { $tag = 'release/0.0.20' }
    }

    # As release.yml names archives: release/0.1.0 -> v0.1.0
    $ver = 'v' + (($tag -replace '^release/', '') -replace '^v', '')
    $name = "margincode-$ver-$target"
    $base = "https://github.com/$repo/releases/download/$tag"

    $dir = $env:MARGINCODE_INSTALL_DIR
    if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA 'margincode\bin' }
    # Resolved against PowerShell's location, which `cd` changes and [IO.Path]::GetFullPath ignores.
    $dir = Get-PathEntry $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath((Get-PathEntry $dir))

    $blocked = 'If av is running, close it and paste the line again. If not, security software such as Microsoft Defender or Bitdefender may have stopped it: av is not signed yet. Leave the protection on and use WSL (Linux inside Windows), with your agent there too. In a WSL terminal: curl -fsSL https://open.margincode.dev/install.sh | sh'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("margincode-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $zip = Join-Path $tmp "$name.zip"
        Say "downloading $name ($tag)"
        try {
            Get-Web "$base/$name.zip" $zip | Out-Null
        } catch {
            throw "margincode install: download failed: $base/$name.zip ($($_.Exception.Message))"
        }
        $sums = (Get-Web "$base/$name.zip.sha256").Content
        if ($sums -is [byte[]]) { $sums = [Text.Encoding]::ASCII.GetString($sums) }
        $expected = ($sums.Trim() -split '\s+')[0].ToLowerInvariant()
        $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
        if ($expected -ne $actual) { throw "margincode install: checksum mismatch for $name.zip" }

        Expand-Archive -Path $zip -DestinationPath $tmp
        foreach ($bin in 'margincode.exe', 'av.exe') {
            if (-not (Test-Path (Join-Path $tmp "$name\$bin"))) { throw "margincode install: $bin is missing from the unpacked $name.zip. $blocked" }
        }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        foreach ($bin in 'margincode.exe', 'av.exe') {
            try {
                Copy-Item -Force (Join-Path $tmp "$name\$bin") (Join-Path $dir $bin)
            } catch {
                throw "margincode install: Windows did not let $bin be put in $dir ($($_.Exception.Message)) $blocked"
            }
        }
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
    # Without Microsoft's runtime a program ends before its first line, and says nothing.
    & (Join-Path $dir 'av.exe') --version | Out-Null
    if ($LASTEXITCODE -eq -1073741515) {
        throw "margincode install: av needs a free package of Microsoft's that this computer does not have. Run: winget install -e --id Microsoft.VCRedist.2015+.x64  then paste the line again"
    }
    Say "installed margincode.exe and av.exe into $dir"
    # Where Windows lists this user's WSL distributions.
    if (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss\{*}') {
        Say "this is the copy for Windows; WSL has one of its own. To install or update that one, run in the WSL terminal: curl -fsSL https://open.margincode.dev/install.sh | sh"
    }

    # Read and write HKCU\Environment directly: [Environment]::SetEnvironmentVariable would expand
    # %VAR% entries and store the user PATH as REG_SZ.
    $noModify = $env:MARGINCODE_NO_MODIFY_PATH -eq '1'
    $hkcu = [Microsoft.Win32.Registry]::CurrentUser
    if ($noModify) { $key = $hkcu.OpenSubKey('Environment') } else { $key = $hkcu.CreateSubKey('Environment') }
    try {
        $userPath = ''
        if ($key) { $userPath = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) }
        $entries = @($userPath -split ';' | Where-Object { $_.Trim() })
        $onUserPath = @($entries | ForEach-Object { Get-PathEntry $_ }) -contains $dir
        if ($noModify) {
            if (-not $onUserPath) { Say "$dir is not on your user PATH; add it to run av from a new terminal" }
        } else {
            # First, not last: an older av in another folder of the PATH would run instead.
            $rest = @($entries | Where-Object { (Get-PathEntry $_) -ne $dir })
            if (-not $entries -or (Get-PathEntry $entries[0]) -ne $dir) {
                $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
                if ($key.GetValueNames() -contains 'Path') { $kind = $key.GetValueKind('Path') }
                $userPath = (@($dir) + $rest) -join ';'
                $key.SetValue('Path', $userPath, $kind)
                # Tell Explorer the environment changed (setting any variable broadcasts it).
                [Environment]::SetEnvironmentVariable('MARGINCODE_INSTALL_BROADCAST', '1', 'User')
                [Environment]::SetEnvironmentVariable('MARGINCODE_INSTALL_BROADCAST', $null, 'User')
                Say "put $dir first in your user PATH (new terminals see it)"
            }
            $env:Path = (@($dir) + @($env:Path -split ';' | Where-Object { $_.Trim() -and (Get-PathEntry $_) -ne $dir })) -join ';'
        }

        # Windows puts the PATH for all users before the user's own.
        $before = $true
        foreach ($entry in "$([Environment]::GetEnvironmentVariable('Path', 'Machine'));$userPath" -split ';') {
            $folder = Get-PathEntry $entry
            if (-not $folder) { continue }
            if ($folder -eq $dir) { $before = $false; continue }
            # A network folder that does not answer would make this wait.
            if ($folder.StartsWith('\\')) { continue }
            $other = @('av.exe', 'av.cmd', 'av.bat') | ForEach-Object { "$folder\$_" } |
                Where-Object { Test-Path -LiteralPath $_ -ErrorAction SilentlyContinue } | Select-Object -First 1
            if (-not $other) { continue }
            if ($before) { Say "another av is at $other, and a new terminal finds that one first: remove it, or run $dir\av.exe" }
            else { Say "another av is at $other, not updated; av now runs the one just installed" }
        }
    } finally {
        if ($key) { $key.Close() }
    }

    Say "if Margincode Cloud gave you this line, there is nothing to pick: go on with what comes next"
    Say "otherwise: Windows gets the CLI only, the daemon runs elsewhere. Pick one:"
    Say "  Margincode Cloud:  av login https://ADDRESS   (the address in your invitation)"
    Say "  Docker Desktop:    docker run -d --name margincode -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/$repo"
    Say "  WSL (everything in Linux): curl -fsSL https://open.margincode.dev/install.sh | sh"
    Say "details: https://github.com/$repo/blob/main/docs/install.md#windows"
    Say "stuck, or a question? Ask us: https://github.com/$repo/discussions"
    Say "if Margincode helps, a star helps others find it: https://github.com/$repo"
}

Install-Margincode
