use std::io::Result;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, id};
use std::{env, fs};

const COPY: &str = "setup.exe";
const WEBVIEW: &str = "webview";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The temporary folder of one run. It goes when the program has ended.
pub struct Workspace(PathBuf);

impl Workspace {
    pub fn create() -> Result<Self> {
        let folder = env::temp_dir().join(format!("depesche-setup-{}", id()));
        // fails if it exists: nobody else may have put anything there
        fs::create_dir(&folder)?;
        Ok(Self(folder))
    }

    /// The workspace that `start_copy` put this program into.
    pub fn of_copy() -> Result<Self> {
        let program = env::current_exe()?;
        Ok(Self(program.parent().unwrap_or(Path::new("")).to_owned()))
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn webview_data(&self) -> PathBuf {
        self.file(WEBVIEW)
    }

    /// Goes on in a copy of this program, so that the folder it was started from can be deleted.
    pub fn start_copy(&self, argument: &str) -> Result<()> {
        let copy = self.file(COPY);
        fs::copy(env::current_exe()?, &copy)?;
        Command::new(copy).arg(argument).current_dir(env::temp_dir()).spawn().map(drop)
    }

    /// Windows lets no program delete itself, so a hidden shell does it, as soon as this one and its web view have ended.
    /// `with_program` takes along this program itself, and its folder if that is empty then: what an update downloaded.
    pub fn delete_after_exit(&self, with_program: bool) -> Result<()> {
        // by their full paths: programs are looked for beside this one first, and that is the downloads folder
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32");
        let ping = system.join("ping.exe");
        let (folder, webview, copy) = (self.0.display(), self.webview_data(), self.file(COPY));
        let mut delete = format!(r#"rd /s /q "{}" & del /q "{}" & rd "{folder}""#, webview.display(), copy.display());
        if with_program {
            let program = env::current_exe()?;
            let parent = program.parent().unwrap_or(Path::new(""));
            delete = format!(r#"del /q "{}" & rd "{}" & {delete}"#, program.display(), parent.display());
        }
        Command::new(system.join("cmd.exe"))
            .raw_arg(format!(r#"/d /s /c "for /l %i in (1,1,20) do if exist "{folder}" ("{}" -n 2 127.0.0.1 & {delete})""#, ping.display()))
            .current_dir(system)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(drop)
    }
}
