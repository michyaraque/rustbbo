use std::io;
use std::path::Path;

use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use crate::exchange::LinkHandler;

const CLASSES: &str = r"Software\Classes";
const COMMAND: &str = r"shell\open\command";
const DEFAULT: &str = "";
const PROTOCOL: &str = "URL Protocol";
const PREVIOUS: &str = "Previous";
const LINK: &str = "\"%1\"";

struct Handler<'a> {
    classes: &'a str,
    scheme: &'a str,
    argument: &'a str,
}

fn found<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl Handler<'_> {
    fn path(&self) -> String {
        format!(r"{}\{}", self.classes, self.scheme)
    }

    fn command_path(&self) -> String {
        format!(r"{}\{COMMAND}", self.path())
    }

    fn value(&self, name: &str) -> io::Result<Option<String>> {
        let Some(key) = found(RegKey::predef(HKEY_CURRENT_USER).open_subkey(self.command_path()))? else { return Ok(None) };
        found(key.get_value(name))
    }

    fn suffix(&self) -> String {
        format!("{} {LINK}", self.argument)
    }

    fn is_ours(&self, command: &str, program: &Path) -> bool {
        command.starts_with(&format!("\"{}\" ", program.display())) && command.ends_with(&self.suffix())
    }

    fn is_claimed(&self, program: &Path) -> bool {
        matches!(self.value(DEFAULT), Ok(Some(command)) if self.is_ours(&command, program))
    }

    fn claim(&self, program: &Path, folder: &Path) -> io::Result<()> {
        let current = self.value(DEFAULT)?.unwrap_or_default();
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let (scheme, _) = user.create_subkey(self.path())?;
        if found(scheme.get_value::<String, _>(PROTOCOL))?.is_none() {
            scheme.set_value(DEFAULT, &format!("URL:{}", self.scheme))?;
            scheme.set_value(PROTOCOL, &DEFAULT)?;
        }
        let (command, _) = user.create_subkey(self.command_path())?;
        if !current.ends_with(&self.suffix()) {
            command.set_value(PREVIOUS, &current)?;
        }
        let folder = folder.display().to_string();
        let folder = folder.trim_end_matches('\\');
        command.set_value(DEFAULT, &format!("\"{}\" --folder \"{folder}\\.\" {}", program.display(), self.suffix()))
    }

    fn release(&self, program: &Path) -> io::Result<()> {
        if !self.is_claimed(program) {
            return Ok(());
        }
        let previous = self.value(PREVIOUS)?.unwrap_or_default();
        let user = RegKey::predef(HKEY_CURRENT_USER);
        if previous.is_empty() {
            return user.delete_subkey_all(self.path());
        }
        let (command, _) = user.create_subkey(self.command_path())?;
        command.set_value(DEFAULT, &previous)?;
        command.delete_value(PREVIOUS)
    }
}

pub fn is_supported() -> bool {
    true
}

fn installed<'a>(handler: LinkHandler<'a>) -> Handler<'a> {
    Handler { classes: CLASSES, scheme: handler.scheme, argument: handler.argument }
}

pub fn is_claimed(handler: LinkHandler) -> bool {
    std::env::current_exe().is_ok_and(|program| installed(handler).is_claimed(&program))
}

pub fn claim(handler: LinkHandler) -> io::Result<()> {
    installed(handler).claim(&std::env::current_exe()?, &std::env::current_dir()?)
}

pub fn release(handler: LinkHandler) -> io::Result<()> {
    installed(handler).release(&std::env::current_exe()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER: &str = "\"C:\\Other\\launcher.exe\" \"%1\"";

    struct Sandbox(String);

    impl Sandbox {
        fn new(name: &str) -> Self {
            Self(format!(r"Software\deeplink-test-{}-{name}", std::process::id()))
        }

        fn handler(&self) -> Handler<'_> {
            Handler { classes: &self.0, scheme: "sample", argument: "--deeplink" }
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.0);
        }
    }

    #[test]
    fn the_previous_program_gets_its_links_back() {
        let sandbox = Sandbox::new("previous");
        let handler = sandbox.handler();
        let (command, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(handler.command_path()).unwrap();
        command.set_value(DEFAULT, &OTHER).unwrap();
        let (first, second) = (Path::new(r"C:\Game\one.exe"), Path::new(r"C:\Game\two.exe"));
        handler.claim(first, Path::new(r"C:\")).unwrap();
        assert!(handler.is_claimed(first) && !handler.is_claimed(second));
        let ours = r#""C:\Game\one.exe" --folder "C:\." --deeplink "%1""#;
        assert_eq!(handler.value(DEFAULT).unwrap().as_deref(), Some(ours));
        handler.claim(second, Path::new(r"C:\Game")).unwrap();
        handler.release(first).unwrap();
        assert!(handler.is_claimed(second));
        handler.release(second).unwrap();
        assert_eq!(handler.value(DEFAULT).unwrap().as_deref(), Some(OTHER));
        assert_eq!(handler.value(PREVIOUS).unwrap(), None);
    }

    #[test]
    fn a_scheme_nobody_had_is_removed_again() {
        let sandbox = Sandbox::new("nobody");
        let handler = sandbox.handler();
        let program = Path::new(r"C:\Game\one.exe");
        assert!(!handler.is_claimed(program));
        handler.claim(program, Path::new(r"C:\Game")).unwrap();
        assert!(handler.is_claimed(program));
        handler.release(program).unwrap();
        assert!(RegKey::predef(HKEY_CURRENT_USER).open_subkey(handler.path()).is_err());
    }
}
