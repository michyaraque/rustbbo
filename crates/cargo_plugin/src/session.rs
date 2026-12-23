use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

use plugin_host::{MISTAKES, PROGRAM};

use crate::{Trouble, home};

const LOCK: &str = "client.lock";
const PLACE: &str = "plugins.txt";
const FOLLOWED: &str = "followed.lock";

/// A file only one program can hold. The system lets go of it when that program ends, however it ends.
struct Hold(#[expect(dead_code, reason = "it is held while it is alive")] File);

fn hold(path: &Path) -> Result<Option<Hold>, Trouble> {
    let file = File::options().create(true).truncate(false).write(true).open(path).map_err(Trouble::file(path))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Hold(file))),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(why)) => Err(Trouble::file(path)(why)),
    }
}

/// The client that is open to try plugins. There is only one, and all the plugins that are being tried go in its folder.
pub struct Session {
    home: PathBuf,
    folder: PathBuf,
    opened: Option<Hold>,
}

impl Session {
    /// Joins the client that is open or, when there is none, takes the turn to open it with this folder.
    pub fn join(folder: &Path) -> Result<Self, Trouble> {
        let home = home::folder()?;
        let opened = hold(&home.join(LOCK))?;
        let place = home.join(PLACE);
        let folder = if opened.is_some() {
            std::fs::create_dir_all(folder).map_err(Trouble::file(folder))?;
            std::fs::write(&place, folder.display().to_string()).map_err(Trouble::file(&place))?;
            folder.to_owned()
        } else {
            PathBuf::from(std::fs::read_to_string(&place).map_err(Trouble::file(&place))?)
        };
        Ok(Self { home, folder, opened })
    }

    /// Whether it is this program that has to open the client.
    pub fn is_first(&self) -> bool {
        self.opened.is_some()
    }

    /// The folder the client watches.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether the client that another program opened is still there.
    pub fn is_open(&self) -> bool {
        self.is_first() || matches!(hold(&self.home.join(LOCK)), Ok(None))
    }

    /// Takes the turn to follow a plugin, or nothing when another program already follows it. What an earlier turn left goes away.
    pub fn follow(&self, id: &str) -> Result<Option<Followed>, Trouble> {
        let folder = self.folder.join(id);
        std::fs::create_dir_all(&folder).map_err(Trouble::file(&folder))?;
        let hold = hold(&folder.join(FOLLOWED))?;
        if hold.is_some() {
            put_away(&folder);
        }
        Ok(hold.map(|hold| Followed { folder, hold: Some(hold) }))
    }

    /// Takes away the plugins nobody follows any more. Their settings stay for the next time.
    pub fn tidy(&self) {
        for entry in self.folder.read_dir().into_iter().flatten().flatten() {
            let folder = entry.path();
            if folder.join(FOLLOWED).is_file() && matches!(hold(&folder.join(FOLLOWED)), Ok(Some(_))) {
                put_away(&folder);
            }
        }
    }
}

fn put_away(folder: &Path) {
    for file in [PROGRAM, MISTAKES] {
        let _ = std::fs::remove_file(folder.join(file));
    }
}

/// The place of a plugin in the client while this program follows it.
pub struct Followed {
    pub folder: PathBuf,
    hold: Option<Hold>,
}

impl Drop for Followed {
    fn drop(&mut self) {
        put_away(&self.folder);
        self.hold.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_is_followed_once_and_goes_away_with_who_follows_it() {
        let folder = std::env::temp_dir().join(format!("plugin-session-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        let session = Session { home: folder.clone(), folder: folder.clone(), opened: hold(&folder.join(LOCK)).expect("a lock") };
        let followed = session.follow("clock").expect("a folder").expect("nobody follows it");
        std::fs::write(followed.folder.join(PROGRAM), [1]).expect("a program");
        assert!(session.follow("clock").expect("a folder").is_none());
        session.tidy();
        assert!(folder.join("clock").join(PROGRAM).is_file());
        drop(followed);
        assert!(!folder.join("clock").join(PROGRAM).is_file());
        std::fs::remove_dir_all(&folder).expect("the folder of the test");
    }
}
