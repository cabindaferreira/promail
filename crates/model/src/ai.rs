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
    /// DeepSeek (OpenAI's chat completions at api.deepseek.com).
    DeepSeek,
    /// Any service that speaks OpenAI's chat completions (OpenRouter, Groq, DeepSeek, Mistral,
    /// a local Ollama…), at the address the user gives.
    Compatible,
}

impl AiProvider {
    pub const ALL: [AiProvider; 5] = [AiProvider::OpenAi, AiProvider::Anthropic, AiProvider::Gemini, AiProvider::DeepSeek, AiProvider::Compatible];

    /// Its name as the settings show it.
    pub fn label(self) -> &'static str {
        match self {
            AiProvider::OpenAi => "OpenAI (ChatGPT)",
            AiProvider::Anthropic => "Anthropic (Claude)",
            AiProvider::Gemini => "Google Gemini",
            AiProvider::DeepSeek => "DeepSeek",
            AiProvider::Compatible => "Compatível com OpenAI",
        }
    }

    /// The model used when none is given.
    pub fn default_model(self) -> &'static str {
        match self {
            AiProvider::OpenAi => "gpt-4o-mini",
            AiProvider::Anthropic => "claude-sonnet-5-5",
            AiProvider::Gemini => "gemini-2.5-flash",
            AiProvider::DeepSeek => "deepseek-chat",
            AiProvider::Compatible => "",
        }
    }

    /// Where its key is made, for the settings to point to.
    pub fn key_page(self) -> &'static str {
        match self {
            AiProvider::OpenAi => "https://platform.openai.com/api-keys",
            AiProvider::Anthropic => "https://console.anthropic.com/settings/keys",
            AiProvider::Gemini => "https://aistudio.google.com/apikey",
            AiProvider::DeepSeek => "https://platform.deepseek.com/api_keys",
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

/// A turn of the conversation: what was said, the tools the model called (its own turns), and
/// what those calls gave (the user's turns that answer them).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiTurn {
    pub role: AiRole,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<AiCall>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<AiResult>,
}

impl AiTurn {
    pub fn user(text: impl Into<String>) -> AiTurn {
        AiTurn { role: AiRole::User, text: text.into(), calls: Vec::new(), results: Vec::new() }
    }

    pub fn assistant(text: impl Into<String>) -> AiTurn {
        AiTurn { role: AiRole::Assistant, text: text.into(), calls: Vec::new(), results: Vec::new() }
    }

    /// What tool calls gave, for the model.
    pub fn results(results: Vec<AiResult>) -> AiTurn {
        AiTurn { role: AiRole::User, text: String::new(), calls: Vec::new(), results }
    }
}

/// A tool the model may call: its name, what it does, and its arguments (a JSON schema).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiTool {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// A call of a tool by the model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiCall {
    /// The provider's id for it (made up where the provider gives none: Gemini).
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
    /// What Gemini asks to be given back with the call (its "thought signature").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signature: String,
}

/// What a tool call gave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiResult {
    pub id: String,
    pub name: String,
    /// JSON, or words.
    pub content: String,
    #[serde(default)]
    pub error: bool,
}

/// The model's answer: its words, and the tools it calls.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiReply {
    pub text: String,
    pub calls: Vec<AiCall>,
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
    /// The tools it may call (none: it only answers).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<AiTool>,
}

impl AiAsk {
    pub fn new(settings: AiSettings, system: impl Into<String>, question: impl Into<String>) -> AiAsk {
        AiAsk { settings, system: system.into(), turns: vec![AiTurn::user(question)], max_tokens: 2048, tools: Vec::new() }
    }
}
