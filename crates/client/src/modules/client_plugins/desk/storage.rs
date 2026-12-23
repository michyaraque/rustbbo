use plugins::api::StorageHost;

use super::Desk;

impl StorageHost for Desk<'_, '_> {
    fn read_bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        self.kept.storage.read(name)
    }

    fn write_bytes(&mut self, name: &str, bytes: &[u8]) -> bool {
        let Err(why) = self.kept.storage.write(name, bytes) else { return true };
        if self.kept.diary.is_kept() {
            self.kept.diary.trouble(&self.package.about.id, &why, self.ctx.time());
        }
        false
    }

    fn delete(&mut self, name: &str) {
        self.kept.storage.delete(name);
    }

    fn names(&mut self) -> Vec<String> {
        self.kept.storage.names()
    }
}
