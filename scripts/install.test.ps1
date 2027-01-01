# install.ps1 on a PC with no av, with an older one in the user's PATH, and with one in the PATH
# for all users. Changes this machine's PATH: for CI (`windows-cli`), not for your own computer.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\install.test.ps1
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'this changes the PATH of the computer: CI only' }

$script = Get-Content -Raw (Join-Path $PSScriptRoot 'install.ps1')
$dir = Join-Path $env:LOCALAPPDATA 'margincode\bin'
$old = Join-Path $env:USERPROFILE 'old av'
New-Item -ItemType Directory -Force $old | Out-Null
Set-Content "$old\av.cmd" '@echo the old av'
$machine = [Environment]::GetEnvironmentVariable('Path', 'Machine')
$user = [Environment]::GetEnvironmentVariable('Path', 'User')
$window = $env:Path
# Without it, each run asks GitHub for the newest release, which it allows 60 times an hour.
$env:MARGINCODE_VERSION = 'release/0.0.15'
$script:wrong = 0

function Check([string]$what, [bool]$ok) {
    if ($ok) { Write-Host "ok    $what" } else { Write-Host "WRONG $what"; $script:wrong++ }
}

# The board's line: the script through iex, then av by its name in the same window.
function Install([string]$userPath, [string]$machinePath) {
    [Environment]::SetEnvironmentVariable('Path', $userPath, 'User')
    [Environment]::SetEnvironmentVariable('Path', $machinePath, 'Machine')
    $env:Path = "$machinePath;$userPath"
    $said = (Invoke-Expression $script 6>&1 | Out-String -Width 1000)
    $here = (av --version | Out-String).Trim()
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    $new = (av --version | Out-String).Trim()
    @{ said = $said; here = $here; new = $new }
}

try {
    $r = Install $user $machine
    Check 'no other av: this window' ($r.here -like 'margincode *')
    Check 'no other av: a new terminal' ($r.new -like 'margincode *')
    Check 'no other av: none is named' ($r.said -notlike '*another av*')

    $r = Install "$old;$user" $machine
    Check 'an older av of this user: this window' ($r.here -like 'margincode *')
    Check 'an older av of this user: a new terminal' ($r.new -like 'margincode *')
    Check 'an older av of this user: it is named' ($r.said -like "*another av is at $old\av.cmd, not updated*")

    $r = Install "$old;$dir;$user" $machine
    Check 'an update behind an older av: this window' ($r.here -like 'margincode *')
    Check 'an update behind an older av: a new terminal' ($r.new -like 'margincode *')
    $entries = [Environment]::GetEnvironmentVariable('Path', 'User') -split ';'
    Check 'an update behind an older av: the folder is there once' (@($entries | Where-Object { $_ -eq $dir }).Count -eq 1)

    $r = Install $user "$old;$machine"
    Check 'an older av for all users: this window' ($r.here -like 'margincode *')
    Check 'an older av for all users: it says a new terminal finds that one' ($r.said -like "*$old\av.cmd, and a new terminal finds that one first*")

    $r = Install "a|b<c>;zz:\nowhere;\\?\bad;::;$old;$user" $machine
    Check 'entries that are no path: this window' ($r.here -like 'margincode *')
    Check 'entries that are no path: the script goes on to its end' ($r.said -like '*details:*' -and $r.said -like '*another av is at*')

    icacls $dir /deny "${env:USERNAME}:(OI)(CI)(W,D,DC)" | Out-Null
    try { Install $user $machine | Out-Null; $said = '' } catch { $said = "$_" } finally { icacls $dir /remove:d $env:USERNAME | Out-Null }
    Check 'a folder Windows guards: it says what to do instead' ($said -like '*did not let margincode.exe*WSL*')

    # What `av start` runs after Claude Code's installer.
    $add = Get-Content -Raw (Join-Path $PSScriptRoot '..\crates\margincode-cli\src\add_to_path.ps1')
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
    $raw = { [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) }
    $own = 'Jos' + [char]0xE9 + ' N\.local\bin' # 5.1 would read the letter itself wrong here
    $env:AV_NEW_PATH_DIR = Join-Path $env:USERPROFILE $own
    foreach ($kind in 'ExpandString', 'String') {
        $key.SetValue('Path', '%USERPROFILE%\mine;C:\x\;', [Microsoft.Win32.RegistryValueKind]$kind)
        foreach ($time in 1, 2) { powershell -NoProfile -ExecutionPolicy Bypass -Command $add }
        Check "a folder is added to a $kind PATH once, and the rest stays" ($LASTEXITCODE -eq 0 -and (& $raw) -eq "%USERPROFILE%\mine;C:\x\;$env:AV_NEW_PATH_DIR")
        Check "a $kind PATH stays one" ("$($key.GetValueKind('Path'))" -eq $kind)
    }
    $key.SetValue('Path', "%USERPROFILE%\$own\", [Microsoft.Win32.RegistryValueKind]::ExpandString)
    powershell -NoProfile -ExecutionPolicy Bypass -Command $add
    Check 'a folder that is there as %USERPROFILE% is not added again' ((& $raw) -notlike '*;*')
} finally {
    [Environment]::SetEnvironmentVariable('Path', $machine, 'Machine')
    [Environment]::SetEnvironmentVariable('Path', $user, 'User')
    $env:Path = $window
}
Write-Host "$script:wrong wrong"
exit $script:wrong
