# Installs the prebuilt `margincode` CLI and its alias `av` for Windows from a GitHub release:
#
#   irm https://open.margincode.dev/install.ps1 | iex
#
# MARGINCODE_VERSION      a release tag (`release/0.0.12`, `v0.1.0`); default: the newest release,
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

    # A download from GitHub can stall with no bytes; without a timeout Invoke-WebRequest waits
    # forever. PowerShell 7.4+ can also time out a stalled read (OperationTimeoutSeconds).
    function Get-Web([string]$url, [string]$out) {
        $p = @{ UseBasicParsing = $true; Uri = $url; TimeoutSec = 60 }
        if ((Get-Command Invoke-WebRequest).Parameters.ContainsKey('OperationTimeoutSeconds')) { $p.OperationTimeoutSeconds = 60 }
        if ($out) { $p.OutFile = $out }
        for ($try = 1; ; $try++) {
            try { return Invoke-WebRequest @p }
            catch {
                # An HTTP answer (404 for a missing release) will not change on a retry.
                if ($try -ge 3 -or $_.Exception.Response) { throw }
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
        $releases = (Get-Web "https://api.github.com/repos/$repo/releases?per_page=1").Content | ConvertFrom-Json
        $tag = @($releases)[0].tag_name
        if (-not $tag) { throw "margincode install: cannot find a release of $repo" }
    }

    # As release.yml names archives: release/0.1.0 -> v0.1.0
    $ver = 'v' + (($tag -replace '^release/', '') -replace '^v', '')
    $name = "margincode-$ver-$target"
    $base = "https://github.com/$repo/releases/download/$tag"

    $dir = $env:MARGINCODE_INSTALL_DIR
    if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA 'margincode\bin' }
    $dir = [IO.Path]::GetFullPath($dir).TrimEnd('\')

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
            if (-not (Test-Path (Join-Path $tmp "$name\$bin"))) { throw "margincode install: $bin is missing from $name.zip" }
        }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        foreach ($bin in 'margincode.exe', 'av.exe') {
            Copy-Item -Force (Join-Path $tmp "$name\$bin") (Join-Path $dir $bin)
        }
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
    Say "installed margincode.exe and av.exe into $dir"

    # Read and write HKCU\Environment directly: [Environment]::SetEnvironmentVariable would expand
    # %VAR% entries and store the user PATH as REG_SZ.
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    $userPath = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    $onUserPath = @($userPath -split ';' | ForEach-Object { [Environment]::ExpandEnvironmentVariables($_.Trim('"')).TrimEnd('\') }) -contains $dir
    if ($env:MARGINCODE_NO_MODIFY_PATH -eq '1') {
        if (-not $onUserPath) { Say "$dir is not on your user PATH; add it to run av from a new terminal" }
    } else {
        if (-not $onUserPath) {
            $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
            if ($key.GetValueNames() -contains 'Path') { $kind = $key.GetValueKind('Path') }
            $key.SetValue('Path', ((@($userPath -split ';' | Where-Object { $_ }) + $dir) -join ';'), $kind)
            # Tell Explorer the environment changed (setting any variable broadcasts it).
            [Environment]::SetEnvironmentVariable('MARGINCODE_INSTALL_BROADCAST', '1', 'User')
            [Environment]::SetEnvironmentVariable('MARGINCODE_INSTALL_BROADCAST', $null, 'User')
            Say "added $dir to your user PATH (new terminals see it)"
        }
        if (@($env:Path -split ';' | ForEach-Object { $_.Trim('"').TrimEnd('\') }) -notcontains $dir) {
            $env:Path = (@($env:Path -split ';' | Where-Object { $_ }) + $dir) -join ';'
        }
    }
    $key.Close()

    Say "Windows gets the CLI only; the daemon runs elsewhere. Pick one:"
    Say "  Margincode Cloud:  av login https://ADDRESS   (the address in your invitation)"
    Say "  Docker Desktop:    docker run -d --name margincode -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/$repo"
    Say "  WSL (everything in Linux): curl -fsSL https://open.margincode.dev/install.sh | sh"
    Say "details: https://github.com/$repo/blob/main/docs/install.md#windows"
    Say "if Margincode helps, a star helps others find it: https://github.com/$repo"
}

Install-Margincode
