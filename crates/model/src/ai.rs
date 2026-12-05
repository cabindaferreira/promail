//! Promail's built-in AI: the provider the user set up (File › Options › Inteligência
//! artificial), and a question for it in transit between the window and the network layer
//! ([`crate::job::Job::Ai`]). The provider's key is never here: it lives in the system's
//! keychain and only the network layer reads it.

use serde::{Deserialize, Serialize};

/// Who answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiProvider {
    #[default]
    OpenAi,
    Anthropic,
    Gemini,
    /// Any service that speaks OpenAI's chat completions (OpenRouter, Groq, DeepSeek, Mistral,
    /// a local Ollama…), at the address the user gives.
    Compatible,
}

impl AiProvider {
    pub const ALL: [AiProvider; 4] = [AiProvider::OpenAi, AiProvider::Anthropic, AiProvider::Gemini, AiProvider::Compatible];

    /// Its name as the settings show it.
    pub fn label(self) -> &'static str {
        match self {
            AiProvider::OpenAi => "OpenAI (ChatGPT)",
            AiProvider::Anthropic => "Anthropic (Claude)",
            AiProvider::Gemini => "Google Gemini",
            AiProvider::Compatible => "Compatível com OpenAI",
        }
    }

    /// The model used when none is given.
    pub fn default_model(self) -> &'static str {
        match self {
            AiProvider::OpenAi => "gpt-4o-mini",
            AiProvider::Anthropic => "claude-sonnet-5-5",
            AiProvider::Gemini => "gemini-2.5-flash",
            AiProvider::Compatible => "",
        }
    }

    /// Where its key is made, for the settings to point to.
    pub fn key_page(self) -> &'static str {
        match self {
            AiProvider::OpenAi => "https://platform.openai.com/api-keys",
            AiProvider::Anthropic => "https://console.anthropic.com/settings/keys",
            AiProvider::Gemini => "https://aistudio.google.com/apikey",
            AiProvider::Compatible => "",
        }
    }
}

/// The AI settings (the key apart). On by default, but nothing is ever asked of a provider
/// until the user has given a key and asks for something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AiSettings {
    /// Off: no AI anywhere in the window (an organisation may lock it so).
    pub enabled: bool,
    pub provider: AiProvider,
    /// Empty: the provider's [`AiProvider::default_model`].
    pub model: String,
    /// The address of a [`AiProvider::Compatible`] service (`https://openrouter.ai/api/v1`);
    /// for the others, empty (or a proxy of the organisation's in front of them).
    pub base_url: String,
}

impl Default for AiSettings {
    fn default() -> AiSettings {
        AiSettings { enabled: true, provider: AiProvider::default(), model: String::new(), base_url: String::new() }
    }
}

impl AiSettings {
    /// The model asked for.
    pub fn model(&self) -> &str {
        let m = self.model.trim();
        if m.is_empty() { self.provider.default_model() } else { m }
    }
}

/// Who said a turn of a conversation with the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiTurn {
    pub role: AiRole,
    pub text: String,
}

impl AiTurn {
    pub fn user(text: impl Into<String>) -> AiTurn {
        AiTurn { role: AiRole::User, text: text.into() }
    }
}

/// A question for the model: what it's told it is (`system`), and the conversation so far,
/// ending with the user's turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAsk {
    pub settings: AiSettings,
    pub system: String,
    pub turns: Vec<AiTurn>,
    /// The longest answer, in tokens.
    pub max_tokens: u32,
}

impl AiAsk {
    pub fn new(settings: AiSettings, system: impl Into<String>, question: impl Into<String>) -> AiAsk {
        AiAsk { settings, system: system.into(), turns: vec![AiTurn::user(question)], max_tokens: 2048 }
    }
}
