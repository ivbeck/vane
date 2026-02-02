//! Ollama service: communicate with local Ollama (localhost:11434) for outfit suggestions.
//!
//! Stylist will send a structured prompt with weather, occasion, and wardrobe JSON;
//! Ollama returns a JSON "Outfit of the Day" (to be wired in handlers).

use ollama_rs::generation::completion::request::GenerationRequest;
use ollama_rs::Ollama;
use std::time::Duration;

/// Default timeout for Ollama generate requests.
const OLLAMA_TIMEOUT_SECS: u64 = 120;

/// Client for the local Ollama API (ollama-rs wrapper).
#[derive(Clone)]
pub struct OllamaClient {
    inner: Ollama,
    #[allow(dead_code)]
    timeout: Duration,
}

impl OllamaClient {
    /// Create client from base URL (e.g. `http://localhost:11434`).
    pub fn new(base_url: impl AsRef<str>) -> Self {
        let (host, port) = parse_base_url(base_url.as_ref());
        let inner = Ollama::new(host, port);
        Self {
            inner,
            timeout: Duration::from_secs(OLLAMA_TIMEOUT_SECS),
        }
    }

    /// Check if Ollama is reachable (e.g. list models).
    pub async fn ping(&self) -> Result<bool, String> {
        self.inner.list_local_models().await.map(|_| true).map_err(|e| e.to_string())
    }

    /// Generate completion from a model with the given prompt.
    /// Used by the stylist to get "Outfit of the Day" JSON from wardrobe + weather + occasion.
    pub async fn generate(&self, model: &str, prompt: &str) -> Result<String, String> {
        let req = GenerationRequest::new(model.to_string(), prompt.to_string());
        dbg!(&req);
        let res = self.inner.generate(req).await.map_err(|e| e.to_string())?;
        dbg!(&res);
        Ok(res.response)
    }
}

impl Default for OllamaClient {
    fn default() -> Self {
        Self::new("http://localhost:11434")
    }
}

fn parse_base_url(base_url: &str) -> (String, u16) {
    let url = base_url.trim_end_matches('/');
    if let Some(rest) = url.rsplit_once(':') {
        if let Ok(port) = rest.1.parse::<u16>() {
            let host = rest.0.to_string();
            return (host, port);
        }
    }
    ("http://localhost".to_string(), 11434)
}
