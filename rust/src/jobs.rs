use std::{
    ffi::OsStr,
    io::{self, BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};
pub fn powershell(root: &Path, script: &Path) -> Command {
    let mut cmd = Command::new(
        Path::new(&std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
            .join("System32/WindowsPowerShell/v1.0/powershell.exe"),
    );
    // Windows PowerShell must discover its own built-in modules even when the
    // launcher was started by PowerShell 7 with a different PSModulePath.
    cmd.env_remove("PSModulePath");
    cmd.current_dir(root)
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script);
    cmd
}
fn stream(r: impl Read + Send + 'static, tx: Sender<String>) {
    thread::spawn(move || {
        for line in BufReader::new(r).split(b'\n').map_while(Result::ok) {
            let s = String::from_utf8_lossy(&line).trim().to_owned();
            if !s.is_empty() && tx.send(s).is_err() {
                break;
            }
        }
    });
}
pub struct Job {
    pub kind: &'static str,
    pub child: Child,
    pub rx: Receiver<String>,
    pub cancelled: bool,
}
impl Job {
    pub fn start(kind: &'static str, root: &Path, file: &str, args: &[&OsStr]) -> io::Result<Self> {
        let mut p = powershell(root, &root.join(file))
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let (tx, rx) = mpsc::channel();
        stream(p.stdout.take().unwrap(), tx.clone());
        stream(p.stderr.take().unwrap(), tx);
        Ok(Self {
            kind,
            child: p,
            rx,
            cancelled: false,
        })
    }
    pub fn cancel(&mut self) -> io::Result<()> {
        if self.child.try_wait()?.is_none() {
            let status = Command::new("taskkill.exe")
                .creation_flags(0x08000000)
                .args(["/PID", &self.child.id().to_string(), "/T", "/F"])
                .output()?;
            if !status.status.success() && self.child.try_wait()?.is_none() {
                return Err(io::Error::other("Não foi possível encerrar a tarefa."));
            }
        }
        self.cancelled = true;
        Ok(())
    }
}
pub fn external_runtime() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::*,
    };
    // Only inspect the executable names. Never terminate another launcher's session.
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h == INVALID_HANDLE_VALUE {
            return true;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of_val(&e) as u32;
        let mut current = Process32FirstW(h, &mut e);
        let mut found = false;
        while current != 0 {
            let name = String::from_utf16_lossy(
                &e.szExeFile[..e
                    .szExeFile
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(e.szExeFile.len())],
            )
            .to_ascii_lowercase();
            if name == "larp.exe" || name.starts_with("larp-offline") {
                found = true;
                break;
            }
            current = Process32NextW(h, &mut e);
        }
        CloseHandle(h);
        found
    }
}

pub fn request_close(parent: u32) -> io::Result<()> {
    let script = format!(
        r#"$tree=@({parent});$rows=@(Get-CimInstance Win32_Process);for($i=0;$i -lt $tree.Count;$i++){{$tree+=@($rows|Where-Object {{$_.ParentProcessId -eq $tree[$i] -and $_.ProcessId -notin $tree}}|ForEach-Object {{$_.ProcessId}})}};Get-Process -Name larp -ErrorAction SilentlyContinue|Where-Object {{$_.Id -in $tree}}|ForEach-Object {{[void]$_.CloseMainWindow()}}"#
    );
    let mut child = Command::new("powershell.exe")
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .spawn()?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
