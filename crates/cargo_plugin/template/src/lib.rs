use plugins::prelude::*;

#[plugin]
struct PluginName {
    greets: bool,
    #[default("Hello")]
    words: String,
}

#[events]
impl Events for PluginName {
    fn chat(&mut self, line: &mut Line) {
        if self.greets && line.contains(&self.words) {
            log!("{} said it", line.name);
            Sound::MessageReceived.play();
        }
    }
}

#[actions]
impl PluginName {
    /// Opens the window of the plugin.
    #[window("{{title}}", width = 300)]
    #[command("{{name}}")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.toggle("Ring when somebody says", &mut self.greets);
        ui.input("Words", &mut self.words);
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn it_rings_when_somebody_says_the_words() {
        let mut client = Client::with(PluginName::default());
        client.says("Pip", "Hello there");
        assert!(client.done().is_empty());

        client.open(PluginName::PANEL).toggle("Ring when somebody says");
        client.says("Pip", "Hello there");
        assert!(client.did(|| Sound::MessageReceived.play()));
    }
}
