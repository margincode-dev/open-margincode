# Puts the folder $env:AV_NEW_PATH_DIR at the end of the user's PATH, unless it is there. `av start` runs
# this after Claude Code's installer (start.rs); scripts/install.test.ps1 tests it.
# As scripts/install.ps1 does it: straight in the registry, since [Environment]::SetEnvironmentVariable
# would expand the %VAR% entries of others and store the PATH as REG_SZ. It is given to powershell as an
# argument: no double quote in here.
$ErrorActionPreference = 'Stop'
$dir = $env:AV_NEW_PATH_DIR
$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
try {
    $path = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    $there = $path -split ';' | ForEach-Object {
        [Environment]::ExpandEnvironmentVariables($_.Trim().Trim([char]34)).Replace('/', '\').TrimEnd('\')
    }
    if ($there -notcontains $dir) {
        $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
        if ($key.GetValueNames() -contains 'Path') { $kind = $key.GetValueKind('Path') }
        $path = $path.TrimEnd(';')
        if ($path) { $path += ';' }
        $key.SetValue('Path', $path + $dir, $kind)
        # Tell Explorer the environment changed (setting any variable broadcasts it).
        [Environment]::SetEnvironmentVariable('MARGINCODE_INSTALL_BROADCAST', '1', 'User')
        [Environment]::SetEnvironmentVariable('MARGINCODE_INSTALL_BROADCAST', $null, 'User')
    }
} finally {
    $key.Close()
}
