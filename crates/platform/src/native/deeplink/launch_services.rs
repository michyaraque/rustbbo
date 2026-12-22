use std::io;
use std::path::{Path, PathBuf};

use super::programs::output;
use crate::exchange::LinkHandler;

const HOME: &str = "HOME";
const PLIST_BUDDY: &str = "/usr/libexec/PlistBuddy";
const REGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
const PROGRAM: &str = "LinkProgram";
const PREVIOUS: &str = "PreviousLinkHandler";
const CURRENT: &str = r#"function run([scheme]) {
  ObjC.import("AppKit");
  const app = $.NSWorkspace.sharedWorkspace.URLForApplicationToOpenURL($.NSURL.URLWithString(scheme + "://x"));
  return app.isNil() ? "" : app.path.js;
}"#;
const BUNDLE: &str = r#"function run([path]) {
  ObjC.import("AppKit");
  const id = $.NSBundle.bundleWithPath(path).bundleIdentifier;
  return id.isNil() ? "" : id.js;
}"#;
const CHOOSE: &str = r#"function run([scheme, bundle]) {
  ObjC.import("CoreServices");
  const status = $.LSSetDefaultHandlerForURLScheme($(scheme), $(bundle));
  if (status !== 0) throw new Error("status " + status);
}"#;

fn script(source: &str, arguments: &[&str]) -> io::Result<String> {
    output("osascript", ["-l", "JavaScript", "-e", source].into_iter().chain(arguments.iter().copied()))
}

fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn script_quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', r"\\").replace('"', "\\\""))
}

fn property(plist: &Path, name: &str) -> Option<String> {
    output(PLIST_BUDDY, ["-c", &format!("Print :{name}"), &plist.to_string_lossy()]).ok()
}

impl LinkHandler<'_> {
    fn app(&self) -> io::Result<PathBuf> {
        let home = std::env::var_os(HOME).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
        Ok(Path::new(&home).join("Applications").join(format!("{} Links.app", self.name)))
    }

    fn bundle(&self) -> String {
        format!("{}.{}.links", self.name.to_lowercase(), self.scheme)
    }

    fn opener(&self, program: &Path, folder: &Path) -> [String; 3] {
        let (program, folder) = (shell_quoted(&program.to_string_lossy()), shell_quoted(&folder.to_string_lossy()));
        let command = script_quoted(&format!("{program} --folder {folder} {} ", self.argument));
        [
            "on open location link".into(),
            format!("do shell script {command} & quoted form of link & \" > /dev/null 2>&1 &\""),
            "end open location".into(),
        ]
    }

    fn is_current(&self, app: &Path) -> io::Result<bool> {
        Ok(Path::new(&script(CURRENT, &[self.scheme])?) == app)
    }

    fn is_claimed_by(&self, program: &Path) -> io::Result<bool> {
        let app = self.app()?;
        let recorded = property(&app.join("Contents/Info.plist"), PROGRAM);
        Ok(recorded.is_some_and(|recorded| Path::new(&recorded) == program) && self.is_current(&app)?)
    }

    fn previous(&self, app: &Path) -> io::Result<String> {
        if self.is_current(app)? {
            return Ok(property(&app.join("Contents/Info.plist"), PREVIOUS).unwrap_or_default());
        }
        match script(CURRENT, &[self.scheme])?.as_str() {
            "" => Ok(String::new()),
            other => script(BUNDLE, &[other]),
        }
    }

    fn claim_for(&self, program: &Path, folder: &Path) -> io::Result<()> {
        let app = self.app()?;
        let previous = self.previous(&app)?;
        if app.exists() {
            std::fs::remove_dir_all(&app)?;
        }
        if let Some(applications) = app.parent() {
            std::fs::create_dir_all(applications)?;
        }
        let path = app.to_string_lossy();
        let [open, launch, end] = self.opener(program, folder);
        output("osacompile", ["-o", &path, "-e", &open, "-e", &launch, "-e", &end])?;
        let plist = app.join("Contents/Info.plist");
        let plist = plist.to_string_lossy();
        let schemes = format!(r#"[{{"CFBundleURLName":"{0}","CFBundleURLSchemes":["{0}"]}}]"#, self.scheme);
        output("plutil", ["-replace", "CFBundleURLTypes", "-json", &schemes, &plist])?;
        output("plutil", ["-replace", "LSUIElement", "-bool", "true", &plist])?;
        for (name, value) in [("CFBundleIdentifier", self.bundle().as_str()), (PROGRAM, &program.to_string_lossy()), (PREVIOUS, &previous)] {
            output("plutil", ["-replace", name, "-string", value, &plist])?;
        }
        output("codesign", ["--force", "--sign", "-", &path])?;
        output(REGISTER, ["-f", &path])?;
        script(CHOOSE, &[self.scheme, &self.bundle()]).map(drop)
    }

    fn release_from(&self, program: &Path) -> io::Result<()> {
        if !self.is_claimed_by(program)? {
            return Ok(());
        }
        let app = self.app()?;
        let previous = self.previous(&app)?;
        if !previous.is_empty() {
            script(CHOOSE, &[self.scheme, &previous])?;
        }
        output(REGISTER, ["-u", &app.to_string_lossy()])?;
        std::fs::remove_dir_all(app)
    }
}

pub fn is_supported() -> bool {
    true
}

pub fn is_claimed(handler: LinkHandler) -> bool {
    std::env::current_exe().and_then(|program| handler.is_claimed_by(&program)).unwrap_or(false)
}

pub fn claim(handler: LinkHandler) -> io::Result<()> {
    handler.claim_for(&std::env::current_exe()?, &std::env::current_dir()?)
}

pub fn release(handler: LinkHandler) -> io::Result<()> {
    handler.release_from(&std::env::current_exe()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANDLER: LinkHandler = LinkHandler { scheme: "sample", argument: "--deeplink", name: "Sample" };

    #[test]
    fn the_opener_quotes_the_paths_for_the_shell_and_the_script() {
        let [_, launch, _] = HANDLER.opener(Path::new("/Users/a/it's \"here\"/play"), Path::new("/tmp"));
        let expected = r#"do shell script "'/Users/a/it'\\''s \"here\"/play' --folder '/tmp' --deeplink " & quoted form of link & " > /dev/null 2>&1 &""#;
        assert_eq!(launch, expected);
    }

    #[test]
    #[ignore = "changes the link handlers of the desktop"]
    fn the_links_are_claimed_and_given_back() {
        let program = Path::new("/usr/bin/true");
        HANDLER.claim_for(program, Path::new("/tmp")).unwrap();
        assert!(HANDLER.is_claimed_by(program).unwrap());
        HANDLER.release_from(program).unwrap();
        assert!(!HANDLER.app().unwrap().exists());
    }
}
