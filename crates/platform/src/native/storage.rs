use std::io;
use std::path::Path;

pub fn read(dir: Option<&Path>, name: &str) -> Option<String> {
    std::fs::read_to_string(dir?.join(name)).ok()
}

pub fn write(dir: Option<&Path>, name: &str, text: &str) -> io::Result<()> {
    dir.map_or(Ok(()), |dir| std::fs::write(dir.join(name), text))
}
