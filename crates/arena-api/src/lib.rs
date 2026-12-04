use arena_domain::{validate_model_id, validate_prompt, ModelInfo, Role};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

pub const OFFICIAL_API_BASE_URL: &str = "https://api.arena.ai/v1";
pub const OFFICIAL_LEADERBOARD_URL: &str = "https://arena.ai/leaderboard/chat/text";
pub const OFFICIAL_KEYS_URL: &str = "https://platform.arena.ai/dashboard/keys";

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("Chiave API mancante")]
    MissingApiKey,
    #[error("URL base non valido")]
    InvalidBaseUrl,
    #[error("Errore di validazione: {0}")]
    Validation(#[from] arena_domain::DomainError),
    #[error("Autenticazione rifiutata: verifica la chiave API")]
    Unauthorized,
    #[error("Limite di richieste raggiunto. Riprova tra {retry_after_secs:?} secondi")]
    RateLimited { retry_after_secs: Option<u64> },
    #[error("Risposta non valida dal server (HTTP {status})")]
    HttpStatus { status: u16 },
    #[error("Errore di connessione TLS/rete")]
    Network,
    #[error("Risposta JSON inattesa")]
    Parse,
}

#[derive(Debug, Clone)]
pub struct ArenaApiClient {
    http: reqwest::Client,
    base_url: Url,
}

#[derive(Debug, Deserialize)]
struct ModelsResponse {
    data: Vec<ApiModelItem>,
}

#[derive(Debug, Deserialize)]
struct ApiModelItem {
    id: String,
    owned_by: Option<String>,
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ApiChatMessage>,
    stream: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct ApiChatMessage {
    role: Role,
    content: String,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ApiChatMessage,
}

impl ArenaApiClient {
    pub fn new_official() -> Result<Self, ApiError> {
        Self::with_base_url(OFFICIAL_API_BASE_URL)
    }

    pub fn with_base_url(base_url: &str) -> Result<Self, ApiError> {
        let parsed = Url::parse(base_url).map_err(|_| ApiError::InvalidBaseUrl)?;
        let http = reqwest::Client::builder()
            .https_only(!cfg!(test))
            .user_agent("arena-unofficially-foss-client/0.1.0")
            .build()
            .map_err(|_| ApiError::Network)?;
        Ok(Self {
            http,
            base_url: parsed,
        })
    }

    pub async fn list_models(&self, api_key: &str) -> Result<Vec<ModelInfo>, ApiError> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(ApiError::MissingApiKey);
        }

        let url = format!("{}/models", self.base_url.as_str().trim_end_matches('/'));
        let resp = self
            .http
            .get(url)
            .header(AUTHORIZATION, format!("Bearer {key}"))
            .send()
            .await
            .map_err(|_| ApiError::Network)?;

        Self::check_status(&resp)?;
        let parsed: ModelsResponse = resp.json().await.map_err(|_| ApiError::Parse)?;
        Ok(parsed
            .data
            .into_iter()
            .map(|m| ModelInfo {
                id: m.id,
                owned_by: m.owned_by,
            })
            .collect())
    }

    pub async fn chat_completion(
        &self,
        api_key: &str,
        model_id: &str,
        prompt: &str,
    ) -> Result<String, ApiError> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(ApiError::MissingApiKey);
        }
        let clean_model = validate_model_id(model_id)?;
        let clean_prompt = validate_prompt(prompt)?;

        let url = format!(
            "{}/chat/completions",
            self.base_url.as_str().trim_end_matches('/')
        );
        let body = ChatCompletionRequest {
            model: clean_model,
            messages: vec![ApiChatMessage {
                role: Role::User,
                content: clean_prompt,
            }],
            stream: false,
        };

        let resp = self
            .http
            .post(url)
            .header(AUTHORIZATION, format!("Bearer {key}"))
            .header(CONTENT_TYPE, "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|_| ApiError::Network)?;

        Self::check_status(&resp)?;
        let parsed: ChatCompletionResponse = resp.json().await.map_err(|_| ApiError::Parse)?;
        parsed
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .ok_or(ApiError::Parse)
    }

    fn check_status(resp: &reqwest::Response) -> Result<(), ApiError> {
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(ApiError::Unauthorized);
        }
        if status.as_u16() == 429 {
            let retry_after_secs = resp
                .headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok());
            return Err(ApiError::RateLimited { retry_after_secs });
        }
        Err(ApiError::HttpStatus {
            status: status.as_u16(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn list_models_and_chat_with_mock_server() {
        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .and(header("authorization", "Bearer test-key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": [
                    { "id": "coding-router-preview", "owned_by": "arena" }
                ]
            })))
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(header("authorization", "Bearer test-key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [
                    { "message": { "role": "assistant", "content": "Risposta di test" } }
                ]
            })))
            .mount(&server)
            .await;

        let client = ArenaApiClient::with_base_url(&format!("{}/v1", server.uri())).unwrap();
        let models = client.list_models("test-key").await.unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "coding-router-preview");

        let reply = client
            .chat_completion("test-key", "coding-router-preview", "Ciao")
            .await
            .unwrap();
        assert_eq!(reply, "Risposta di test");
    }

    #[tokio::test]
    async fn handles_rate_limit_429() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "12"))
            .mount(&server)
            .await;

        let client = ArenaApiClient::with_base_url(&format!("{}/v1", server.uri())).unwrap();
        let err = client.list_models("test-key").await.unwrap_err();
        assert!(matches!(
            err,
            ApiError::RateLimited {
                retry_after_secs: Some(12)
            }
        ));
    }
}
