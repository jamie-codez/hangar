# Setup step 4, run by kiri-win (crates/kiri-win/src/setup.rs): the docker
# CLI, Compose, buildx and the `hangar` command into %LOCALAPPDATA%\Hangar\bin,
# the `hangar` context and Hangar's builder, and, if asked, Hangar as docker's
# default. Prints "TASK <n>" as each task finishes, for the setup screen.
# Per user, no admin; the same as hangar.ps1 does. Installed beside
# hangar-win.exe, which checks it against the SHA-256 it was built with and runs
#   powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File setup-tools.ps1 -Bundle <folder> [-Default]
param([string]$Bundle, [string]$Pipe = "npipe:////./pipe/hangar", [switch]$Default)
$ErrorActionPreference = "Stop"
# Runs docker and returns what it printed (both streams), leaving its exit
# code in $LASTEXITCODE. Needed because, with hangar-win reading stderr and
# $ErrorActionPreference = Stop, Windows PowerShell turns anything a native
# command writes to stderr (docker's "Successfully created context", a
# buildx inspect that rightly finds nothing yet) into a terminating error.
function Docker {
  $prev = $ErrorActionPreference; $ErrorActionPreference = "Continue"
  try { $out = (& $docker @args 2>&1 | ForEach-Object { "$_" }) -join "`n" } finally { $ErrorActionPreference = $prev }
  $out
}
# A failure anywhere ends as one "ERROR <why>" line on stdout, which is
# what hangar-win shows; without it, the first stderr line would be shown.
trap {
  # @(): one line left would be a string, and [0] its first character.
  $why = @($_.Exception.Message -split "`r?`n" | Where-Object { $_.Trim() })[0]
  "ERROR $why"
  exit 1
}
$dir = Join-Path $env:LOCALAPPDATA "Hangar"
$bin = Join-Path $dir "bin"
$plugins = Join-Path $bin "cli-plugins"
$dockerConfig = Join-Path $env:USERPROFILE ".docker\config.json"
New-Item -ItemType Directory -Force $plugins | Out-Null
# The MSI installs the bundle straight into %LOCALAPPDATA%\Hangar: nothing to copy then.
$inPlace = (Resolve-Path $Bundle).Path.TrimEnd('\') -ieq $dir.TrimEnd('\')

if (-not $inPlace) { Copy-Item (Join-Path $Bundle "bin\docker.exe"), (Join-Path $Bundle "bin\hangar.exe") $bin -Force }
# Hangar's bin last on this user's PATH: a docker CLI already installed keeps
# winning. Through the registry so the value keeps its kind (REG_EXPAND_SZ)
# and its %USERPROFILE%-style entries; SetEnvironmentVariable would flatten
# them into fixed paths. Then the broadcast it would have sent, so new
# terminals see the change.
$key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Environment", $true)
try {
  $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
  $raw = ""
  if ($key.GetValueNames() -contains "Path") {
    $kind = $key.GetValueKind("Path")
    $raw = [string]$key.GetValue("Path", "", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
  }
  $parts = @(($raw -split ";") | Where-Object { $_ -and $_ -ne $bin -and ([Environment]::ExpandEnvironmentVariables($_) -ne $bin) }) + $bin
  $key.SetValue("Path", ($parts -join ";"), $kind)
} finally { $key.Close() }
Add-Type -Namespace Hangar -Name Env -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint msg, UIntPtr wParam, string lParam, uint flags, uint timeout, out UIntPtr result);'
$r = [UIntPtr]::Zero
[Hangar.Env]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, "Environment", 2, 5000, [ref]$r) | Out-Null
"TASK 0"

if (-not $inPlace) { Copy-Item (Join-Path $Bundle "bin\cli-plugins\docker-compose.exe") $plugins -Force }
# Plugins through cliPluginsExtraDirs; the config holds registry logins, so
# it is merged, and backed up once before Hangar first changes it.
$cfg = if (Test-Path $dockerConfig) { Get-Content $dockerConfig -Raw | ConvertFrom-Json } else { [pscustomobject]@{} }
$dirs = @(@($cfg.cliPluginsExtraDirs) | Where-Object { $_ -and $_ -ne $plugins }) + $plugins
if ((Test-Path $dockerConfig) -and -not (Test-Path "$dockerConfig.before-kiri")) { Copy-Item $dockerConfig "$dockerConfig.before-kiri" }
$cfg | Add-Member -NotePropertyName cliPluginsExtraDirs -NotePropertyValue $dirs -Force
New-Item -ItemType Directory -Force (Split-Path $dockerConfig) | Out-Null
# UTF-8 without a BOM: Set-Content -Encoding utf8 writes one in Windows
# PowerShell, and docker then rejects the whole file, logins included.
[IO.File]::WriteAllText($dockerConfig, ($cfg | ConvertTo-Json -Depth 32), (New-Object Text.UTF8Encoding $false))
$docker = Join-Path $bin "docker.exe"
$prev = $ErrorActionPreference; $ErrorActionPreference = "Continue"
$out = (& $docker context ls 2>&1 | ForEach-Object { "$_" }) -join "`n"
$ErrorActionPreference = $prev
if ($out -match "Error parsing config") { throw "docker cannot read $dockerConfig after Hangar changed it (the backup is $dockerConfig.before-kiri): $out" }
"TASK 1"

if (-not $inPlace) { Copy-Item (Join-Path $Bundle "bin\cli-plugins\docker-buildx.exe") $plugins -Force }
"TASK 2"

Docker context rm -f hangar | Out-Null
$out = Docker context create hangar --description "Hangar (WSL2)" --docker "host=$Pipe"
if ($LASTEXITCODE -ne 0) { throw "could not create the hangar docker context: $out" }
Docker buildx inspect hangar-build | Out-Null
if ($LASTEXITCODE -ne 0) {
  $out = Docker buildx create --name hangar-build --driver docker-container --driver-opt default-load=true hangar
  if ($LASTEXITCODE -ne 0) { throw "could not create Hangar's builder: $out" }
}
"TASK 3"

if ($Default) {
  $out = Docker context use hangar
  if ($LASTEXITCODE -ne 0) { throw "could not make hangar the default context: $out" }
  # `docker build` then uses the builder named after the context, which
  # hangar-win makes a copy of Hangar's (crates/kiri/src/buildwith.rs): no
  # BUILDX_BUILDER, which would send every build to Hangar whatever docker uses.
}
"TASK 4"
