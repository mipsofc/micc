use super::*;
use semver::Version;
use std::{os::windows::process::CommandExt, process::Command, thread};

pub struct Job {
    worker: thread::JoinHandle<Result<Outcome, ()>>,
    pub label: &'static str,
}

struct Release {
    tag: String,
    hash: String,
}
enum Outcome {
    Current,
    Available(Release),
    Started,
}

fn parse(response: &str, current: &str) -> Result<Outcome, ()> {
    let (tag, digest) = response.trim().split_once(' ').ok_or(())?;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| ())?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err(());
    }
    if version <= Version::parse(current).map_err(|_| ())? {
        return Ok(Outcome::Current);
    }
    let hash = digest.strip_prefix("sha256:").ok_or(())?;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(());
    }
    Ok(Outcome::Available(Release {
        tag: tag.into(),
        hash: hash.into(),
    }))
}

fn run(release: Option<Release>) -> Result<Outcome, ()> {
    let mut cmd = Command::new(
        std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or(())?)
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    cmd.creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("update.ps1"),
        ])
        .env_remove("MICC_TAG")
        .env_remove("MICC_HASH");
    if let Some(r) = &release {
        cmd.env("MICC_TAG", &r.tag).env("MICC_HASH", &r.hash);
    }
    let out = cmd.output().map_err(|_| ())?;
    if !out.status.success() {
        return Err(());
    }
    if release.is_some() {
        return Ok(Outcome::Started);
    }
    parse(
        std::str::from_utf8(&out.stdout).map_err(|_| ())?,
        env!("CARGO_PKG_VERSION"),
    )
}

pub const TIMER: usize = 3;
impl Ui {
    pub unsafe fn check_updates(&mut self) {
        self.start_job(None);
    }
    unsafe fn start_job(&mut self, release: Option<Release>) {
        if self.update.is_some() {
            return;
        }
        let label = if release.is_some() {
            "Downloading..."
        } else {
            "Checking..."
        };
        self.update = Some(Job {
            label,
            worker: thread::spawn(move || run(release)),
        });
        SetTimer(self.h, TIMER, 150, None);
    }
    pub unsafe fn poll_update(&mut self) {
        if !self.update.as_ref().is_some_and(|j| j.worker.is_finished()) {
            return;
        }
        KillTimer(self.h, TIMER);
        let job = self.update.take().unwrap();
        let title = wide("Micc updates");
        match job.worker.join().unwrap_or(Err(())) {
            Ok(Outcome::Available(r)) => {
                let prompt=format!("Micc {} is available. Download and open the installer? Micc will close when setup starts.",r.tag);
                if MessageBoxW(
                    self.h,
                    wide(&prompt).as_ptr(),
                    title.as_ptr(),
                    MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                ) == IDYES
                {
                    self.start_job(Some(r));
                }
            }
            Ok(Outcome::Current) => {
                MessageBoxW(
                    self.h,
                    wide("Micc is up to date.").as_ptr(),
                    title.as_ptr(),
                    MB_ICONINFORMATION,
                );
            }
            Ok(Outcome::Started) => {
                PostMessageW(self.h, WM_CLOSE, 0, 0);
            }
            Err(()) => {
                MessageBoxW(self.h,wide("Could not retrieve or verify the update. Try again later or visit github.com/mipsofc/micc/releases.").as_ptr(),title.as_ptr(),MB_ICONWARNING);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_versions_are_compared_numerically() {
        let data = format!("v0.10.0 sha256:{}\r\n", "a".repeat(64));
        assert!(matches!(parse(&data, "0.2.0"), Ok(Outcome::Available(_))));
        for local in ["0.10.0", "1.0.0"] {
            assert!(matches!(parse(&data, local), Ok(Outcome::Current)));
        }
    }
    #[test]
    fn rejects_unverified_or_unstable_releases() {
        for tag in ["v1.0.0-beta", "../x", "v1.0.0+extra"] {
            assert!(parse(&format!("{tag} sha256:{}", "0".repeat(64)), "0.2.0").is_err());
        }
        assert!(parse("v1.0.0 sha256:abc", "0.2.0").is_err());
    }
}
