use super::{BAD_PATH, FAILED, Result, command};

pub(super) fn name() -> &'static str {
    "Task Scheduler at login"
}

pub(super) fn install(exe: &str) -> Result<()> {
    if exe.contains(['"', '%']) || exe.len() > 240 {
        return Err(BAD_PATH);
    }
    let root = std::env::var_os("SystemRoot").ok_or(FAILED)?;
    let path = std::path::PathBuf::from(root)
        .join("System32")
        .join("schtasks.exe");
    let tool = path.to_str().ok_or(FAILED)?;
    let name = "ELGLabs-elgddns";
    if command(tool, &["/Query", "/TN", name]).is_ok() {
        return Err("The task ELGLabs-elgddns already exists. It was left untouched.");
    }
    command(
        tool,
        &[
            "/Create",
            "/TN",
            name,
            "/SC",
            "MINUTE",
            "/MO",
            "5",
            "/IT",
            "/TR",
            &format!("\"{exe}\""),
        ],
    )
}
