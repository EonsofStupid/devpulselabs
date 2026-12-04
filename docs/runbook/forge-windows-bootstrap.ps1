# Provision the forge CI's Windows runner on the VM dpl-ci-windows
# (docs/runbook/ci-runners.md, "Forge CI"). Idempotent; ends with
# verify-or-die. Run as the VM's admin user `ci`, over SSH from platinum,
# after the installers below are copied to C:\ci\installers:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File C:\ci\installers\forge-windows-bootstrap.ps1 `
#     -Url http://<forge-ci's bridge address>:3000 -Token <repo runner registration token> `
#     -PasswordFile C:\ci\installers\ci.password
#   powershell -NoProfile -ExecutionPolicy Bypass -File C:\ci\installers\forge-windows-bootstrap.ps1 -VerifyOnly
#
# The runner serves exactly one repo, hades/devpulselabs (the token's scope),
# in host mode, with the label `dpl-windows`. It runs as `ci`, never SYSTEM,
# because rustup installs per user. The build cache lives in C:\ci\cargo,
# outside every checkout.
param(
    [string]$Url = '',
    [string]$Token = '',
    [string]$PasswordFile = '',
    [switch]$VerifyOnly
)
$ErrorActionPreference = 'Stop'

$Installers = 'C:\ci\installers'
$RunnerHome = 'C:\ci\runner'
$RunnerVersion = 'v13.3.0'
$Label = 'dpl-windows'
$TaskName = 'dpl-forgejo-runner'
$Git = 'C:\Program Files\Git\cmd\git.exe'
$LibClang = 'C:\Program Files\LLVM\bin\libclang.dll'
$Rustup = 'C:\Users\ci\.cargo\bin\rustup.exe'

# Each installer, checked before it runs.
$Pins = @{
    'Git-2.56.1.2-64-bit.exe' = '4666c08263a3d9e2b2631cc27a4b4b4fac67ce9815470b8fe10219dc09bd8b1f'
    'rustup-init.exe'         = '38027d51d69a5d05493627a0634dbea52d6cd793c8f072d2373d3f4163eec7db'
    # LLVM publishes no digest or signature for this file: pinned on first
    # use, 2026-12-03. 18.1.8 matches the dev laptop.
    'LLVM-18.1.8-win64.exe'   = '94af030060d88cc17e9f00ef1663ebdc1126b35e16bebdfa1e807984b70abd8f'
    # Forgejo publishes no Windows runner: built from the runner's v13.3.0 tag
    # with its pinned Go 1.26.11 (GOOS=windows, CGO_ENABLED=0).
    'forgejo-runner.exe'      = '5653886ed1fffb6f7988dddb151d9720e0326719403bc647e6b033aa446b9978'
}

function Stop-Verify([string]$Message) {
    [Console]::Error.WriteLine("VERIFY FAILED: $Message")
    exit 1
}

function Get-VcTools {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) { return $null }
    & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}

function Test-Provisioned {
    $policy = Get-ExecutionPolicy -Scope LocalMachine
    if ($policy -ne 'RemoteSigned') { Stop-Verify "the machine's PowerShell execution policy is $policy, not RemoteSigned" }
    if ((Get-Service w32time).StartType -ne 'Automatic') { Stop-Verify 'the Windows time service does not start automatically' }
    if (-not (Test-Path $Git)) { Stop-Verify 'Git for Windows is missing' }
    if (-not (Get-VcTools)) { Stop-Verify 'the MSVC x64 build tools are missing' }
    if (-not (Test-Path $LibClang)) { Stop-Verify 'LLVM libclang.dll is missing' }
    if (-not (Test-Path $Rustup)) { Stop-Verify 'rustup is missing for ci' }
    if (-not (Test-Path "$RunnerHome\forgejo-runner.exe")) { Stop-Verify 'forgejo-runner.exe is missing' }
    $version = & "$RunnerHome\forgejo-runner.exe" --version
    if ("$version" -notmatch [regex]::Escape($RunnerVersion)) { Stop-Verify "forgejo-runner $RunnerVersion is not installed" }
    if (-not (Test-Path "$RunnerHome\.runner")) { Stop-Verify 'the runner is not registered' }
    if (-not (Select-String -Quiet -SimpleMatch "`"${Label}:host`"" "$RunnerHome\.runner")) { Stop-Verify "the runner is not labelled ${Label}:host" }
    if (-not (Select-String -Quiet -SimpleMatch 'DPL_FORGE_GIT: http' "$RunnerHome\config.yml")) { Stop-Verify 'the runner gives jobs no DPL_FORGE_GIT' }
    $task = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    if (-not $task) { Stop-Verify "the scheduled task $TaskName is missing" }
    if ($task.Principal.UserId -notmatch '(^|\\)ci$') { Stop-Verify "$TaskName does not run as ci" }
    if ($task.State -ne 'Running') { Stop-Verify "$TaskName is not running ($($task.State))" }
    foreach ($dir in 'C:\ci\cargo', 'C:\ci\src', "$RunnerHome\work") {
        if (-not (Test-Path $dir)) { Stop-Verify "$dir is missing" }
    }
    Write-Output "verify: git, MSVC, libclang, rustup, runner $RunnerVersion, registration (${Label}:host), task and folders are all in place"
}

if ($VerifyOnly) {
    Test-Provisioned
    exit 0
}

# 0. Every installer matches its pin; the VS bootstrapper, which changes with
#    each release, must carry a valid Microsoft signature instead.
foreach ($name in $Pins.Keys) {
    $hash = (Get-FileHash -Algorithm SHA256 (Join-Path $Installers $name)).Hash.ToLower()
    if ($hash -ne $Pins[$name]) { Stop-Verify "$name does not match its pinned sha256" }
}
$signature = Get-AuthenticodeSignature (Join-Path $Installers 'vs_buildtools.exe')
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') {
    Stop-Verify 'vs_buildtools.exe is not validly signed by Microsoft'
}

# 0b. PowerShell may run the runner's generated step scripts. Windows 11's
#     default, Restricted, refuses every one of them (the estate's lesson,
#     relearned 2026-12-03). RemoteSigned allows local scripts.
# Run under -ExecutionPolicy Bypass, this reports that the session's own
# policy outranks it. The machine's policy is set all the same, and the verify
# step checks it.
Set-ExecutionPolicy -Scope LocalMachine -ExecutionPolicy RemoteSigned -Force -ErrorAction SilentlyContinue

# 0c. The clock keeps itself right. Incus gives a Windows VM a hardware clock
#     in the host's local time, so the VM's time zone matches the host's
#     (the answer file), and the time service keeps it in sync.
Set-Service -Name w32time -StartupType Automatic
Start-Service -Name w32time -ErrorAction SilentlyContinue
w32tm /config /manualpeerlist:time.windows.com /syncfromflags:manual /update | Out-Null

# 1. Git for Windows.
if (-not (Test-Path $Git)) {
    Start-Process -Wait -FilePath (Join-Path $Installers 'Git-2.56.1.2-64-bit.exe') `
        -ArgumentList '/VERYSILENT', '/NORESTART', '/NOCANCEL', '/SP-', '/SUPPRESSMSGBOXES'
}
& $Git config --system core.longpaths true

# 2. The MSVC build tools and the Windows 11 SDK.
if (-not (Get-VcTools)) {
    $vs = Start-Process -Wait -PassThru -FilePath (Join-Path $Installers 'vs_buildtools.exe') -ArgumentList `
        '--quiet', '--wait', '--norestart', '--nocache',
        '--add', 'Microsoft.VisualStudio.Workload.VCTools',
        '--add', 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64',
        '--add', 'Microsoft.VisualStudio.Component.Windows11SDK.26100'
    # 3010: installed, a reboot is pending.
    if ($vs.ExitCode -ne 0 -and $vs.ExitCode -ne 3010) { Stop-Verify "the VS build tools failed ($($vs.ExitCode))" }
}

# 3. LLVM, for bindgen's libclang.
if (-not (Test-Path $LibClang)) {
    Start-Process -Wait -FilePath (Join-Path $Installers 'LLVM-18.1.8-win64.exe') -ArgumentList '/S'
}

# 4. rustup with no default toolchain: each run installs the one that
#    rust-toolchain.toml pins.
if (-not (Test-Path $Rustup)) {
    & (Join-Path $Installers 'rustup-init.exe') -y --profile minimal --default-toolchain none
    if ($LASTEXITCODE -ne 0) { Stop-Verify "rustup-init failed ($LASTEXITCODE)" }
}

# 5. The runner, its configuration, and its registration (once).
if (-not $Url) { Stop-Verify '-Url is needed (Forgejo as this VM reaches it)' }
New-Item -ItemType Directory -Force -Path $RunnerHome, "$RunnerHome\work", 'C:\ci\cargo', 'C:\ci\src' | Out-Null
$task = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
if ($task) { Stop-ScheduledTask -TaskName $TaskName; Start-Sleep -Seconds 2 }
Copy-Item -Force (Join-Path $Installers 'forgejo-runner.exe') "$RunnerHome\forgejo-runner.exe"
@"
log:
  level: info
runner:
  file: '$RunnerHome\.runner'
  capacity: 1
  timeout: 3h
  labels:
    - "${Label}:host"
  envs:
    DPL_FORGE_GIT: $Url
    CARGO_TARGET_DIR: 'C:\ci\cargo\devpulselabs'
    LIBCLANG_PATH: 'C:\Program Files\LLVM\bin'
cache:
  enabled: false
host:
  workdir_parent: '$RunnerHome\work'
"@ | Set-Content -Encoding ascii "$RunnerHome\config.yml"
if (-not (Test-Path "$RunnerHome\.runner")) {
    if (-not $Token) { Stop-Verify '-Token is needed to register' }
    Push-Location $RunnerHome
    & "$RunnerHome\forgejo-runner.exe" register --no-interactive --config "$RunnerHome\config.yml" `
        --instance $Url --token $Token --name dpl-ci-windows --labels "${Label}:host"
    $registered = $LASTEXITCODE
    Pop-Location
    if ($registered -ne 0) { Stop-Verify "registration failed ($registered)" }
}

# 6. A startup task that runs the runner as ci, restarted if it ever stops.
if (-not $PasswordFile -or -not (Test-Path $PasswordFile)) { Stop-Verify '-PasswordFile is needed for the task' }
$password = (Get-Content -Raw $PasswordFile).Trim()
$action = New-ScheduledTaskAction -Execute 'cmd.exe' -WorkingDirectory $RunnerHome -Argument `
    "/c `"`"$RunnerHome\forgejo-runner.exe`" daemon --config `"$RunnerHome\config.yml`" >> `"$RunnerHome\runner.log`" 2>&1`""
$trigger = New-ScheduledTaskTrigger -AtStartup
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 999 `
    -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Settings $settings `
    -User "$env:COMPUTERNAME\ci" -Password $password -RunLevel Highest -Force | Out-Null
Remove-Item -Force $PasswordFile
Start-ScheduledTask -TaskName $TaskName
Start-Sleep -Seconds 5

Test-Provisioned
