use crate::lcu::discovery::LockfileCredentials;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use futures_util::{SinkExt, StreamExt};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use reqwest::{Client, Method, StatusCode};
use serde_json::Value;
use thiserror::Error;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async_tls_with_config, Connector, MaybeTlsStream, WebSocketStream};

/// Suscripción WebSocket selectiva: solo dominios requeridos por el MVP.
/// Nunca usar `OnJsonApiEvent` global para minimizar el uso de CPU y ruido.
pub const MVP_LCU_EVENTS: &[&str] = &[
    "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase",
    "OnJsonApiEvent_lol-gameflow_v1_availability",
    "OnJsonApiEvent_lol-gameflow_v1_session",
    "OnJsonApiEvent_lol-game-queues_v1_queues",
    "OnJsonApiEvent_lol-summoner_v1_current-summoner",
    "OnJsonApiEvent_lol-lobby_v2_lobby",
    "OnJsonApiEvent_lol-lobby_v1_parties",
    "OnJsonApiEvent_lol-lobby_v2_party",
    "OnJsonApiEvent_lol-lobby_v2_received-invitations",
    "OnJsonApiEvent_lol-matchmaking_v1_ready-check",
    "OnJsonApiEvent_lol-matchmaking_v1_search",
    "OnJsonApiEvent_lol-champ-select_v1_session",
    "OnJsonApiEvent_lol-perks_v1_currentpage",
    "OnJsonApiEvent_lol-perks_v1_pages",
];

#[derive(Debug, Clone, PartialEq)]
pub struct LcuWsEvent {
    pub event_name: String,
    pub uri: String,
    pub event_type: String,
    pub data: Value,
}

#[derive(Debug, Error)]
pub enum LcuError {
    #[error("error construyendo cliente HTTP/TLS local: {0}")]
    ClientBuild(String),
    #[error("ruta LCU inválida (debe iniciar con '/'): {0}")]
    InvalidPath(String),
    #[error("error de red al consultar LCU {method} {path}: {source}")]
    Request {
        method: String,
        path: String,
        source: reqwest::Error,
    },
    #[error("LCU respondió HTTP {status} en {method} {path}: {body}")]
    HttpStatus {
        method: String,
        path: String,
        status: StatusCode,
        body: String,
    },
    #[error("error decodificando JSON de LCU en {method} {path}: {source}")]
    JsonDecode {
        method: String,
        path: String,
        source: serde_json::Error,
    },
    #[error("error conectando al WebSocket de la LCU: {0}")]
    WebSocket(String),
}

/// Cliente REST HTTPS restringido exclusivamente a `https://127.0.0.1:<puerto>`.
#[derive(Clone)]
pub struct LcuClient {
    base_url: String,
    http: Client,
}

impl LcuClient {
    pub fn from_credentials(creds: &LockfileCredentials) -> Result<Self, LcuError> {
        let auth_header = build_basic_auth_header(&creds.password)?;

        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, auth_header);

        // TLS autofirmado local de Riot: se acepta exclusivamente porque base_url
        // está fijada a loopback `127.0.0.1`.
        let http = Client::builder()
            .danger_accept_invalid_certs(true)
            .no_proxy()
            .default_headers(headers)
            .build()
            .map_err(|e| LcuError::ClientBuild(e.to_string()))?;

        Ok(Self {
            base_url: format!("https://127.0.0.1:{}", creds.port),
            http,
        })
    }

    pub async fn get_value(&self, path: &str) -> Result<Value, LcuError> {
        self.send_json(Method::GET, path, None).await
    }

    pub async fn post_value(&self, path: &str, body: Option<&Value>) -> Result<Value, LcuError> {
        self.send_json(Method::POST, path, body).await
    }

    pub async fn put_value(&self, path: &str, body: Option<&Value>) -> Result<Value, LcuError> {
        self.send_json(Method::PUT, path, body).await
    }

    pub async fn patch_value(&self, path: &str, body: Option<&Value>) -> Result<Value, LcuError> {
        self.send_json(Method::PATCH, path, body).await
    }

    pub async fn delete_value(&self, path: &str) -> Result<Value, LcuError> {
        self.send_json(Method::DELETE, path, None).await
    }

    async fn send_json(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, LcuError> {
        if !path.starts_with('/') {
            return Err(LcuError::InvalidPath(path.to_string()));
        }

        let url = format!("{}{}", self.base_url, path);
        let method_name = method.as_str().to_string();
        let mut req = self.http.request(method, url);
        if let Some(payload) = body {
            req = req.json(payload);
        }

        let resp = req.send().await.map_err(|source| LcuError::Request {
            method: method_name.clone(),
            path: path.to_string(),
            source,
        })?;

        let status = resp.status();
        let text = resp.text().await.map_err(|source| LcuError::Request {
            method: method_name.clone(),
            path: path.to_string(),
            source,
        })?;

        if !status.is_success() {
            return Err(LcuError::HttpStatus {
                method: method_name,
                path: path.to_string(),
                status,
                body: truncate_body(&text, 300),
            });
        }

        if text.trim().is_empty() {
            return Ok(Value::Null);
        }

        serde_json::from_str::<Value>(&text).map_err(|source| LcuError::JsonDecode {
            method: method_name,
            path: path.to_string(),
            source,
        })
    }
}

/// Cliente WebSocket WAMP local con suscripción selectiva a `MVP_LCU_EVENTS`.
pub struct LcuWsClient {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl LcuWsClient {
    pub async fn connect_and_subscribe(
        creds: &LockfileCredentials,
        events: &[&str],
    ) -> Result<Self, LcuError> {
        let ws_url = format!("wss://127.0.0.1:{}/", creds.port);
        let mut request = ws_url
            .into_client_request()
            .map_err(|e| LcuError::WebSocket(e.to_string()))?;

        let auth_header = build_basic_auth_header(&creds.password)?;
        request.headers_mut().insert(AUTHORIZATION, auth_header);

        let tls = native_tls::TlsConnector::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .map_err(|e| LcuError::ClientBuild(e.to_string()))?;

        let (mut stream, _) = connect_async_tls_with_config(
            request,
            None,
            false,
            Some(Connector::NativeTls(tls)),
        )
        .await
        .map_err(|e| LcuError::WebSocket(e.to_string()))?;

        for event in events {
            let subscribe_frame = serde_json::json!([5, event]).to_string();
            stream
                .send(Message::Text(subscribe_frame.into()))
                .await
                .map_err(|e| LcuError::WebSocket(e.to_string()))?;
        }

        Ok(Self { stream })
    }

    pub async fn next_event(&mut self) -> Result<Option<LcuWsEvent>, LcuError> {
        loop {
            match self.stream.next().await {
                Some(Ok(Message::Text(text))) => {
                    if let Some(event) = parse_wamp_event_frame(&text) {
                        return Ok(Some(event));
                    }
                }
                Some(Ok(Message::Ping(payload))) => {
                    let _ = self.stream.send(Message::Pong(payload)).await;
                }
                Some(Ok(Message::Close(_))) | None => return Ok(None),
                Some(Ok(_)) => continue,
                Some(Err(e)) => return Err(LcuError::WebSocket(e.to_string())),
            }
        }
    }

    pub async fn close(&mut self) {
        let _ = self.stream.close(None).await;
    }
}

/// Parsea una trama WAMP de la LCU con formato `[8, "<event_name>", { "uri": ..., "eventType": ..., "data": ... }]`.
pub fn parse_wamp_event_frame(raw: &str) -> Option<LcuWsEvent> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let value: Value = serde_json::from_str(trimmed).ok()?;
    let arr = value.as_array()?;
    if arr.len() < 3 || arr[0].as_u64()? != 8 {
        return None;
    }

    let event_name = arr[1].as_str()?.to_string();
    let payload = arr[2].as_object()?;
    let uri = payload
        .get("uri")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let event_type = payload
        .get("eventType")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let data = payload.get("data").cloned().unwrap_or(Value::Null);

    Some(LcuWsEvent {
        event_name,
        uri,
        event_type,
        data,
    })
}

fn build_basic_auth_header(password: &str) -> Result<HeaderValue, LcuError> {
    let token = BASE64.encode(format!("riot:{password}"));
    HeaderValue::from_str(&format!("Basic {token}"))
        .map_err(|e| LcuError::ClientBuild(e.to_string()))
}

fn truncate_body(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selective_events_never_subscribe_to_global_firehose() {
        assert!(!MVP_LCU_EVENTS.is_empty());
        assert!(!MVP_LCU_EVENTS.contains(&"OnJsonApiEvent"));
    }

    #[test]
    fn parses_wamp_event_frame() {
        let raw = r#"[8,"OnJsonApiEvent_lol-gameflow_v1_gameflow-phase",{"data":"Lobby","eventType":"Update","uri":"/lol-gameflow/v1/gameflow-phase"}]"#;
        let event = parse_wamp_event_frame(raw).expect("debe parsear evento WAMP válido");
        assert_eq!(event.event_name, "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase");
        assert_eq!(event.uri, "/lol-gameflow/v1/gameflow-phase");
        assert_eq!(event.event_type, "Update");
        assert_eq!(event.data, Value::String("Lobby".to_string()));
    }

    #[test]
    fn ignores_non_event_wamp_frames() {
        assert!(parse_wamp_event_frame("").is_none());
        assert!(parse_wamp_event_frame(r#"[5,"OnJsonApiEvent_lol-gameflow_v1_session"]"#).is_none());
        assert!(parse_wamp_event_frame(r#"{"not":"array"}"#).is_none());
    }
}
