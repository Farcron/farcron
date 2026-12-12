use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

const OPENAI_RESPONSES_URL: &str = "https://api.openai.com/v1/responses";

const REQUEST_TIMEOUT_SECONDS: u64 = 90;
const MAX_OUTPUT_TOKENS: u32 = 8192;

// ============================================================
// 1. MODEL ROLES
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModelRole {
    System,
    User,
    Assistant,
}

// ============================================================
// 2. MODEL MESSAGE
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelMessage {
    pub role: ModelRole,
    pub content: String,
}

// ============================================================
// 3. MODEL REQUEST
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRequest {
    pub system_instruction: String,
    pub messages: Vec<ModelMessage>,
    pub max_output_tokens: Option<u32>,
}

impl ModelRequest {
    pub fn validate(&self) -> Result<(), ModelError> {
        if self.messages.is_empty() {
            return Err(ModelError::InvalidRequest(
                "At least one message is required.".to_string(),
            ));
        }

        let has_user_message = self
            .messages
            .iter()
            .any(|message| message.role == ModelRole::User && !message.content.trim().is_empty());

        if !has_user_message {
            return Err(ModelError::InvalidRequest(
                "A non-empty user message is required.".to_string(),
            ));
        }

        if let Some(limit) = self.max_output_tokens
            && !(1..=MAX_OUTPUT_TOKENS).contains(&limit)
        {
            return Err(ModelError::InvalidRequest(format!(
                "Output token limit must be between 1 and {}.",
                MAX_OUTPUT_TOKENS
            )));
        }

        Ok(())
    }
}

// ============================================================
// 4. MODEL RESPONSE
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelResponse {
    pub content: String,
    pub provider: String,
    pub model: String,
}

// ============================================================
// 5. MODEL ERRORS
// ============================================================

#[derive(Debug)]
pub enum ModelError {
    InvalidRequest(String),
    ProviderUnavailable(String),
    GenerationFailed(String),
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRequest(message) => {
                write!(formatter, "Invalid model request: {message}")
            }

            Self::ProviderUnavailable(message) => {
                write!(formatter, "Provider unavailable: {message}")
            }

            Self::GenerationFailed(message) => {
                write!(formatter, "Generation failed: {message}")
            }
        }
    }
}

impl std::error::Error for ModelError {}

// ============================================================
// 6. MODEL PROVIDER CONTRACT
// ============================================================

#[async_trait]
pub trait ModelProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;

    fn model_name(&self) -> &str;

    async fn generate(&self, request: ModelRequest) -> Result<ModelResponse, ModelError>;
}

// ============================================================
// 7. MOCK PROVIDER
// Development provider. Does not use an actual AI model.
// ============================================================

pub struct MockProvider;

#[async_trait]
impl ModelProvider for MockProvider {
    fn provider_name(&self) -> &'static str {
        "mock"
    }

    fn model_name(&self) -> &str {
        "mock-v0.1"
    }

    async fn generate(&self, request: ModelRequest) -> Result<ModelResponse, ModelError> {
        request.validate()?;

        let latest_user_message = request
            .messages
            .iter()
            .rev()
            .find(|message| message.role == ModelRole::User && !message.content.trim().is_empty())
            .ok_or_else(|| {
                ModelError::InvalidRequest("No non-empty user message was provided.".to_string())
            })?;

        let preview: String = latest_user_message
            .content
            .trim()
            .chars()
            .take(500)
            .collect();

        let response = format!(
            "This is Farcron's development Mock Provider.\n\n\
             I received your message:\n\
             \"{preview}\"\n\n\
             I also received {} messages as context.\n\n\
             A real AI model has not been connected yet.",
            request.messages.len()
        );

        Ok(ModelResponse {
            content: response,
            provider: self.provider_name().to_string(),
            model: self.model_name().to_string(),
        })
    }
}

// ============================================================
// 8. OPENAI PROVIDER
// Uses the OpenAI Responses API.
// ============================================================

pub struct OpenAIProvider {
    client: Client,
    api_key: String,
    model: String,
}

impl OpenAIProvider {
    pub fn new(api_key: String, model: String) -> Result<Self, ModelError> {
        let api_key = api_key.trim().to_string();
        let model = model.trim().to_string();

        if api_key.is_empty() {
            return Err(ModelError::ProviderUnavailable(
                "OPENAI_API_KEY is empty.".to_string(),
            ));
        }

        if model.is_empty() {
            return Err(ModelError::ProviderUnavailable(
                "OpenAI model name is empty.".to_string(),
            ));
        }

        let client = Client::builder()
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECONDS))
            .build()
            .map_err(|error| {
                ModelError::ProviderUnavailable(format!(
                    "Unable to initialize HTTP client: {error}"
                ))
            })?;

        Ok(Self {
            client,
            api_key,
            model,
        })
    }

    // Load credentials and model selection from environment variables.
    pub fn from_env() -> Result<Self, ModelError> {
        let api_key = std::env::var("OPENAI_API_KEY").map_err(|_| {
            ModelError::ProviderUnavailable("OPENAI_API_KEY is not configured.".to_string())
        })?;

        let model = std::env::var("FARCRON_OPENAI_MODEL").map_err(|_| {
            ModelError::ProviderUnavailable(
                "FARCRON_OPENAI_MODEL is not configured. \
                     Set a model ID available to your API project."
                    .to_string(),
            )
        })?;

        Self::new(api_key, model)
    }
}

// ============================================================
// 9. OPENAI RESPONSE PARSER
// ============================================================

fn extract_openai_text(body: &Value) -> Result<String, ModelError> {
    let output = body
        .get("output")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            ModelError::GenerationFailed(
                "OpenAI response did not contain an output array.".to_string(),
            )
        })?;

    let mut text_parts: Vec<String> = Vec::new();

    for item in output {
        // Ignore reasoning, tool calls and other output item types.
        if item.get("type").and_then(Value::as_str) != Some("message") {
            continue;
        }

        // Only extract assistant messages.
        if item.get("role").and_then(Value::as_str) != Some("assistant") {
            continue;
        }

        let Some(contents) = item.get("content").and_then(Value::as_array) else {
            continue;
        };

        for content in contents {
            let content_type = content.get("type").and_then(Value::as_str);

            let text = match content_type {
                Some("output_text") => content.get("text").and_then(Value::as_str),

                Some("refusal") => content.get("refusal").and_then(Value::as_str),

                _ => None,
            };

            if let Some(text) = text {
                let text = text.trim();

                if !text.is_empty() {
                    text_parts.push(text.to_string());
                }
            }
        }
    }

    let result = text_parts.join("\n");

    if result.is_empty() {
        return Err(ModelError::GenerationFailed(
            "OpenAI returned no assistant text.".to_string(),
        ));
    }

    Ok(result)
}

// ============================================================
// 10. OPENAI PROVIDER IMPLEMENTATION
// ============================================================

#[async_trait]
impl ModelProvider for OpenAIProvider {
    fn provider_name(&self) -> &'static str {
        "openai"
    }

    fn model_name(&self) -> &str {
        &self.model
    }

    async fn generate(&self, request: ModelRequest) -> Result<ModelResponse, ModelError> {
        request.validate()?;

        // Convert Farcron's messages into Responses API input items.
        let input: Vec<Value> = request
            .messages
            .iter()
            .map(|message| {
                let role = match &message.role {
                    ModelRole::System => "system",
                    ModelRole::User => "user",
                    ModelRole::Assistant => "assistant",
                };

                json!({
                    "role": role,
                    "content": message.content
                })
            })
            .collect();

        let mut payload = json!({
            "model": self.model.clone(),
            "instructions": request.system_instruction,
            "input": input,

            // Farcron maintains its own local conversation history.
            "store": false
        });

        if let Some(max_output_tokens) = request.max_output_tokens {
            payload["max_output_tokens"] = json!(max_output_tokens);
        }

        // Submit the request to OpenAI.
        let response = self
            .client
            .post(OPENAI_RESPONSES_URL)
            .bearer_auth(&self.api_key)
            .json(&payload)
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    ModelError::ProviderUnavailable("OpenAI request timed out.".to_string())
                } else {
                    ModelError::ProviderUnavailable(format!("Unable to reach OpenAI: {error}"))
                }
            })?;

        let http_status = response.status();

        let response_body = response.text().await.map_err(|error| {
            ModelError::GenerationFailed(format!("Unable to read OpenAI response: {error}"))
        })?;

        // Parse the HTTP response.
        let body: Value = serde_json::from_str(&response_body).map_err(|_| {
            ModelError::GenerationFailed(format!(
                "OpenAI returned an unreadable response (HTTP {}).",
                http_status.as_u16()
            ))
        })?;

        // Handle API errors.
        if !http_status.is_success() {
            let api_message = body
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or("No error details were provided.");

            if http_status.as_u16() == 401
                || http_status.as_u16() == 403
                || http_status.as_u16() == 429
            {
                return Err(ModelError::ProviderUnavailable(format!(
                    "OpenAI rejected the request (HTTP {}): {}",
                    http_status.as_u16(),
                    api_message
                )));
            }

            return Err(ModelError::GenerationFailed(format!(
                "OpenAI request failed (HTTP {}): {}",
                http_status.as_u16(),
                api_message
            )));
        }

        // Ensure the response completed successfully.
        let response_status = body.get("status").and_then(Value::as_str).unwrap_or("");

        if response_status != "completed" {
            let reason = body
                .pointer("/incomplete_details/reason")
                .and_then(Value::as_str)
                .unwrap_or("No completion details provided.");

            return Err(ModelError::GenerationFailed(format!(
                "OpenAI response was not completed. \
                 Status: {response_status}. Reason: {reason}"
            )));
        }

        // Extract assistant text.
        let content = extract_openai_text(&body)?;

        // Use the model name returned by the API where available.
        let actual_model = body
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(&self.model)
            .to_string();

        Ok(ModelResponse {
            content,
            provider: self.provider_name().to_string(),
            model: actual_model,
        })
    }
}

// ============================================================
// 11. MODEL GATEWAY
// The central interface used by Farcron Core.
// ============================================================

#[derive(Clone)]
pub struct ModelGateway {
    provider: Arc<dyn ModelProvider>,
}

impl ModelGateway {
    pub fn new(provider: Arc<dyn ModelProvider>) -> Self {
        Self { provider }
    }

    pub async fn generate(&self, request: ModelRequest) -> Result<ModelResponse, ModelError> {
        request.validate()?;

        self.provider.generate(request).await
    }

    pub fn provider_name(&self) -> &'static str {
        self.provider.provider_name()
    }

    pub fn model_name(&self) -> &str {
        self.provider.model_name()
    }
}

// ============================================================
// 12. UNIT TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_message_list() {
        let request = ModelRequest {
            system_instruction: "You are Farcron.".to_string(),
            messages: vec![],
            max_output_tokens: Some(500),
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn rejects_request_without_user_message() {
        let request = ModelRequest {
            system_instruction: "You are Farcron.".to_string(),
            messages: vec![ModelMessage {
                role: ModelRole::System,
                content: "System instruction".to_string(),
            }],
            max_output_tokens: Some(500),
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn accepts_valid_request() {
        let request = ModelRequest {
            system_instruction: "You are Farcron.".to_string(),
            messages: vec![ModelMessage {
                role: ModelRole::User,
                content: "Hello Farcron".to_string(),
            }],
            max_output_tokens: Some(500),
        };

        assert!(request.validate().is_ok());
    }

    #[test]
    fn rejects_invalid_output_token_limit() {
        let request = ModelRequest {
            system_instruction: "You are Farcron.".to_string(),
            messages: vec![ModelMessage {
                role: ModelRole::User,
                content: "Hello Farcron".to_string(),
            }],
            max_output_tokens: Some(9000),
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn extracts_openai_response_text() {
        let response = json!({
            "status": "completed",
            "output": [
                {
                    "type": "message",
                    "role": "assistant",
                    "content": [
                        {
                            "type": "output_text",
                            "text": "Hello from OpenAI."
                        }
                    ]
                }
            ]
        });

        let result = extract_openai_text(&response).unwrap();

        assert_eq!(result, "Hello from OpenAI.");
    }

    #[test]
    fn extracts_openai_refusal_text() {
        let response = json!({
            "output": [
                {
                    "type": "message",
                    "role": "assistant",
                    "content": [
                        {
                            "type": "refusal",
                            "refusal": "I cannot help with that request."
                        }
                    ]
                }
            ]
        });

        let result = extract_openai_text(&response).unwrap();

        assert_eq!(result, "I cannot help with that request.");
    }

    #[test]
    fn rejects_openai_response_without_text() {
        let response = json!({
            "output": []
        });

        assert!(extract_openai_text(&response).is_err());
    }
}
