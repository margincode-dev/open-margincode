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
        $releases = Invoke-RestMethod -UseBasicParsing "https://api.github.com/repos/$repo/releases?per_page=1"
        $tag = @($releases)[0].tag_name
        if (-not $tag) { throw "margincode install: cannot find a release of $repo" }
    }

    # As release.yml names archives: release/0.1.0 -> v0.1.0
    $ver = 'v' + (($tag -replace '^release/', '') -replace '^v', '')
    $name = "margincode-$ver-$target"
    $base = "https://github.com/$repo/releases/download/$tag"

    $dir = $env:MARGINCODE_INSTALL_DIR
    if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA 'margincode\bin' }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("margincode-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $zip = Join-Path $tmp "$name.zip"
        Say "downloading $name ($tag)"
        try {
            Invoke-WebRequest -UseBasicParsing -OutFile $zip "$base/$name.zip"
        } catch {
            throw "margincode install: download failed: $base/$name.zip (releases before 0.0.4 have no Windows build)"
        }
        $sums = (Invoke-WebRequest -UseBasicParsing "$base/$name.zip.sha256").Content
        if ($sums -is [byte[]]) { $sums = [Text.Encoding]::ASCII.GetString($sums) }
        $expected = ($sums.Trim() -split '\s+')[0].ToLowerInvariant()
        $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
        if ($expected -ne $actual) { throw "margincode install: checksum mismatch for $name.zip" }

        Expand-Archive -Path $zip -DestinationPath $tmp
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        foreach ($bin in 'margincode.exe', 'av.exe') {
            Copy-Item -Force (Join-Path $tmp "$name\$bin") (Join-Path $dir $bin)
        }
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
    Say "installed margincode.exe and av.exe into $dir"

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $parts = @($userPath -split ';' | Where-Object { $_ })
    if ($env:MARGINCODE_NO_MODIFY_PATH -eq '1') {
        if ($parts -notcontains $dir) { Say "$dir is not on your user PATH; add it to run av from a new terminal" }
    } elseif ($parts -notcontains $dir) {
        [Environment]::SetEnvironmentVariable('Path', (($parts + $dir) -join ';'), 'User')
        Say "added $dir to your user PATH (new terminals see it)"
    }
    if (@($env:Path -split ';') -notcontains $dir) { $env:Path = "$env:Path;$dir" }

    Say "Windows gets the CLI only; the daemon runs elsewhere. Pick one:"
    Say "  Margincode Cloud:  av login"
    Say "  Docker Desktop:    docker run -d --name margincode -p 127.0.0.1:7420:7420 -e AV_LISTEN_OPEN=1 -v margincode:/data ghcr.io/$repo"
    Say "  WSL (everything in Linux): curl -fsSL https://open.margincode.dev/install.sh | sh"
    Say "details: https://github.com/$repo/blob/main/docs/install.md#windows"
    Say "if Margincode helps, a star helps others find it: https://github.com/$repo"
}

Install-Margincode
