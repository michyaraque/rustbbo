use platform::update::Version;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LookTime {
    #[default]
    AtStart,
    OnRequest,
    Never,
}

impl LookTime {
    pub const CHOICES: [LookTime; 3] = [Self::AtStart, Self::OnRequest, Self::Never];

    fn tag(self) -> &'static str {
        match self {
            Self::AtStart => "start",
            Self::OnRequest => "request",
            Self::Never => "never",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DownloadConsent {
    #[default]
    Ask,
    Automatic,
}

impl DownloadConsent {
    pub const CHOICES: [DownloadConsent; 2] = [Self::Ask, Self::Automatic];

    fn tag(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Automatic => "automatic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Updates {
    pub look: LookTime,
    pub download: DownloadConsent,
    pub keep_previous: bool,
    pub skipped: Option<Version>,
    pub looked_ms: Option<i64>,
}

impl Default for Updates {
    fn default() -> Self {
        Self { look: LookTime::default(), download: DownloadConsent::default(), keep_previous: true, skipped: None, looked_ms: None }
    }
}

impl Updates {
    pub(super) fn encode(&self, mut line: impl FnMut(&str, &dyn std::fmt::Display)) {
        line("updates.look", &self.look.tag());
        line("updates.download", &self.download.tag());
        line("updates.keep_previous", &self.keep_previous);
        if let Some(version) = &self.skipped {
            line("updates.skipped", version);
        }
        if let Some(moment) = &self.looked_ms {
            line("updates.looked_ms", moment);
        }
    }

    pub(super) fn read(&mut self, key: &str, value: &str) {
        match key {
            "look" => self.look = LookTime::CHOICES.into_iter().find(|look| look.tag() == value).unwrap_or(LookTime::Never),
            "download" => {
                self.download = DownloadConsent::CHOICES.into_iter().find(|consent| consent.tag() == value).unwrap_or(DownloadConsent::Ask);
            }
            "keep_previous" => self.keep_previous = value != "false",
            "skipped" => self.skipped = value.parse().ok(),
            "looked_ms" => self.looked_ms = value.parse().ok(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_choice_falls_to_the_most_careful_one() {
        let mut updates = Updates { download: DownloadConsent::Automatic, ..Updates::default() };
        for (key, value) in [("look", "always"), ("download", "yes"), ("keep_previous", "?"), ("skipped", "next")] {
            updates.read(key, value);
        }
        assert_eq!(updates, Updates { look: LookTime::Never, ..Updates::default() });
    }
}
