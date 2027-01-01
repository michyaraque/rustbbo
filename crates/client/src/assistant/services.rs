use ::assistant::Provider;
use serde::{Deserialize, Serialize};

use super::texts::Texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Anthropic,
    OpenAi,
    Google,
    OpenRouter,
    OpenCode,
    DeepSeek,
    Groq,
    Mistral,
    Xai,
    Compatible,
    Ollama,
    LmStudio,
    ClaudeCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyNeed {
    Needed,
    Optional,
    Useless,
}

impl Service {
    pub const ALL: [Self; 13] = [
        Self::Anthropic,
        Self::OpenAi,
        Self::Google,
        Self::OpenRouter,
        Self::OpenCode,
        Self::DeepSeek,
        Self::Groq,
        Self::Mistral,
        Self::Xai,
        Self::Compatible,
        Self::Ollama,
        Self::LmStudio,
        Self::ClaudeCode,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::OpenAi => "open_ai",
            Self::Google => "google",
            Self::OpenRouter => "open_router",
            Self::OpenCode => "open_code",
            Self::DeepSeek => "deep_seek",
            Self::Groq => "groq",
            Self::Mistral => "mistral",
            Self::Xai => "xai",
            Self::Compatible => "compatible",
            Self::Ollama => "ollama",
            Self::LmStudio => "lm_studio",
            Self::ClaudeCode => "claude_code",
        }
    }

    pub fn is_listed(self) -> bool {
        self != Self::ClaudeCode
    }

    pub fn entry(self) -> Self {
        if self == Self::ClaudeCode { Self::Anthropic } else { self }
    }

    pub fn called(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|service| service.slug() == slug)
    }

    pub fn name(self, texts: &Texts) -> &'static str {
        match self {
            Self::Anthropic => "Anthropic",
            Self::OpenAi => "OpenAI",
            Self::Google => "Google Gemini",
            Self::OpenRouter => "OpenRouter",
            Self::OpenCode => "OpenCode",
            Self::DeepSeek => "DeepSeek",
            Self::Groq => "Groq",
            Self::Mistral => "Mistral",
            Self::Xai => "xAI",
            Self::Compatible => texts.compatible,
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
            Self::ClaudeCode => "Claude Code",
        }
    }

    pub fn provider(self) -> Provider {
        match self {
            Self::Anthropic => Provider::Anthropic,
            Self::ClaudeCode => Provider::ClaudeCode,
            Self::Ollama | Self::LmStudio => Provider::ThisComputer,
            _ => Provider::Compatible,
        }
    }

    pub fn is_of_this_computer(self) -> bool {
        self.provider() == Provider::ThisComputer
    }

    pub fn address(self) -> &'static str {
        match self {
            Self::Anthropic | Self::ClaudeCode | Self::Compatible => "",
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Google => "https://generativelanguage.googleapis.com/v1beta/openai",
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::OpenCode => "https://opencode.ai/zen/v1",
            Self::DeepSeek => "https://api.deepseek.com/v1",
            Self::Groq => "https://api.groq.com/openai/v1",
            Self::Mistral => "https://api.mistral.ai/v1",
            Self::Xai => "https://api.x.ai/v1",
            Self::Ollama => "http://localhost:11434",
            Self::LmStudio => "http://localhost:1234",
        }
    }

    pub fn asks_for_an_address(self) -> bool {
        self == Self::Compatible || self.is_of_this_computer()
    }

    pub fn key(self) -> KeyNeed {
        match self {
            Self::Compatible => KeyNeed::Optional,
            Self::Ollama | Self::LmStudio | Self::ClaudeCode => KeyNeed::Useless,
            _ => KeyNeed::Needed,
        }
    }

    pub fn key_page(self) -> Option<&'static str> {
        match self {
            Self::Anthropic => Some("https://platform.claude.com/settings/keys"),
            Self::OpenAi => Some("https://platform.openai.com/api-keys"),
            Self::Google => Some("https://aistudio.google.com/apikey"),
            Self::OpenRouter => Some("https://openrouter.ai/keys"),
            Self::OpenCode => Some("https://opencode.ai/auth"),
            Self::DeepSeek => Some("https://platform.deepseek.com/api_keys"),
            Self::Groq => Some("https://console.groq.com/keys"),
            Self::Mistral => Some("https://console.mistral.ai/api-keys"),
            Self::Xai => Some("https://console.x.ai"),
            Self::Compatible | Self::Ollama | Self::LmStudio | Self::ClaudeCode => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use ::assistant::Model;

    use super::*;

    #[test]
    fn every_service_that_is_known_has_an_address_that_can_be_asked() {
        for service in Service::ALL {
            assert_eq!(Service::called(service.slug()), Some(service));
            assert_eq!(serde_json::to_value(service).ok(), Some(service.slug().into()));
            let model = Model { provider: service.provider(), address: service.address().into(), name: "m".into() };
            assert_eq!(model.base().is_ok(), service != Service::Compatible, "{service:?}");
            assert_eq!(service.key_page().is_some(), service.key() == KeyNeed::Needed, "{service:?}");
        }
    }
}
