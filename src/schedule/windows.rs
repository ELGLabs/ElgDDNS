//! Use the scheduler's structured task definition instead of parsing localized
//! schtasks output. The program path is data, never part of the script.
use super::{BAD_PATH, CONFLICT, FAILED, Mode, Result, old_command};
use std::{
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};

const TASK: &str = r#"
$ErrorActionPreference = 'Stop'
try {
    $svc = New-Object -ComObject Schedule.Service
    $svc.Connect()
    $folder = $svc.GetFolder('\')
    $name = 'ELGLabs-elgddns'
    $tag = 'org.elglabs.elgddns.schedule.v1'
    $exe = $env:ELGDDNS_JOB_PATH
    $task = $null
    try { $task = $folder.GetTask($name) } catch {
        if ($_.Exception.HResult -ne -2147024894 -and $_.Exception.InnerException.HResult -ne -2147024894) { throw }
    }
    $legacy = $false
    $renamed = $false
    if ($task) {
        $def = $task.Definition
        $action = $def.Actions.Item(1)
        $trigger = $def.Triggers.Item(1)
        $path = $action.Path.Trim('"')
        $renamed = $env:ELGDDNS_OLD_JOB_PATH -and $path -eq $env:ELGDDNS_OLD_JOB_PATH
        if ($def.Actions.Count -ne 1 -or $action.Type -ne 0 -or ($path -ne $exe -and !$renamed) -or
            $def.Triggers.Count -ne 1 -or $def.Principal.LogonType -ne 3) { exit 3 }
        $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
        if ($def.Principal.UserId -notin @($identity.User.Value, $identity.Name, $env:USERNAME)) { exit 3 }
        $legacy = !$action.Arguments -and $trigger.Repetition.Interval -eq 'PT5M' -and !$def.RegistrationInfo.Description
        if (!$legacy -and ($action.Arguments -ne '--scheduled' -or $def.RegistrationInfo.Description -ne $tag -or
            $trigger.Repetition.Interval -ne 'PT1M')) { exit 3 }
    }
    switch ($env:ELGDDNS_JOB_ACTION) {
        'probe' { if ($legacy) {exit 5}; exit 0 }
        'stop' { if ($task) { $folder.DeleteTask($name,0) }; exit 0 }
        'install' {
            if ($task -and !$legacy) {
                if ($renamed) {
                    $action.Path = $exe
                    $def.Settings.Enabled = $true
                    $null = $folder.RegisterTaskDefinition($name,$def,4,$def.Principal.UserId,$null,3)
                } else {
                    $task.Enabled = $true
                }
                exit 0
            }
            $def = $svc.NewTask(0)
            $def.RegistrationInfo.Description = $tag
            $def.Principal.UserId = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
            $def.Principal.LogonType = 3
            $def.Settings.DisallowStartIfOnBatteries = $false
            $def.Settings.StopIfGoingOnBatteries = $false
            $def.Settings.StartWhenAvailable = $true
            $def.Settings.MultipleInstances = 2
            $trigger = $def.Triggers.Create(1)
            $trigger.StartBoundary = (Get-Date).AddMinutes(1).ToString('s')
            $trigger.Repetition.Interval = 'PT1M'
            $action = $def.Actions.Create(0)
            $action.Path = $exe
            $action.Arguments = '--scheduled'
            $flags = if ($legacy) {4} else {2}
            $null = $folder.RegisterTaskDefinition($name,$def,$flags,$def.Principal.UserId,$null,3)
            exit 0
        }
    }
} catch { exit 1 }
exit 1
"#;

fn task(exe: &str, action: &str) -> Result<bool> {
    if exe.contains(['"', '%']) || exe.len() > 240 {
        return Err(BAD_PATH);
    }
    let root = std::env::var_os("SystemRoot").ok_or(FAILED)?;
    let tool =
        std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let status = Command::new(tool)
        .args(["-NoProfile", "-NonInteractive", "-Command", TASK])
        .env("ELGDDNS_JOB_PATH", exe)
        .env("ELGDDNS_OLD_JOB_PATH", old_command(exe).unwrap_or_default())
        .env("ELGDDNS_JOB_ACTION", action)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| FAILED)?;
    match status.code() {
        Some(0) => Ok(false),
        Some(5) => Ok(true),
        Some(3) => Err(CONFLICT),
        _ => Err(FAILED),
    }
}

pub(super) fn select(exe: &str) -> Result<(Mode, bool)> {
    match task(exe, "probe") {
        Ok(old) => Ok((Mode::Windows, old)),
        Err(FAILED) => Ok((Mode::Worker, false)),
        Err(e) => Err(e),
    }
}

pub(super) fn configure(mode: Mode, exe: &str, enable: bool) -> Result<()> {
    if mode != Mode::Windows {
        return Err(CONFLICT);
    }
    task(exe, if enable { "install" } else { "stop" }).map(|_| ())
}
