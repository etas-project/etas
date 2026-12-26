use super::host_config::CliModelAdapter;
use etas_host::{HostError, ModelRequest, ModelResponse, model::observation::ModelObservation};
use serde_json::{Value, json};
use std::{sync::Arc, time::Instant};

/// Only created for an authorized request when a JSON report or trace is requested.
pub(super) struct Invocation {
    pub(super) transport: Arc<ModelObservation>,
    started: Instant,
    summary: Value,
}

impl Invocation {
    pub(super) fn start(request: &ModelRequest, adapter: &CliModelAdapter) -> Self {
        let started = Instant::now();
        let (name, transport) = match adapter {
            CliModelAdapter::OpenAi(a) => ("native-openai", &a.transport),
            CliModelAdapter::Anthropic(a) => ("native-anthropic", &a.transport),
        };
        let mut summary = request_summary(request, name);
        origin(&mut summary, transport);
        Self {
            transport: Arc::default(),
            started,
            summary,
        }
    }

    pub(super) fn finish(self, result: &Result<ModelResponse, HostError>) -> Value {
        let mut summary = self.summary;
        let elapsed = self.started.elapsed();
        if let Some((bytes, hash)) = self.transport.request() {
            summary["request_bytes"] = json!(bytes);
            summary["request_fingerprint"] = json!(hash.to_hex().as_str());
        }
        summary["http_status"] = json!(self.transport.http_status());
        if let Some(usage) = self.transport.provider_usage() {
            summary["provider_usage"] = counters(usage);
        }
        summary["elapsed_ms"] = json!(elapsed.as_secs_f64() * 1000.0);
        match result {
            Ok(response) => {
                summary["usage"] = response.usage.as_ref().map(|usage| json!({
                    "input_tokens": usage.input_tokens, "output_tokens": usage.output_tokens,
                })).unwrap_or(Value::Null);
                match &response.result {
                    Ok(output) => {
                        let termination = match output.termination {
                            etas_host::ModelTermination::Complete => None,
                            etas_host::ModelTermination::Truncated => Some("IncompleteResponse"),
                            etas_host::ModelTermination::Refused(_) => Some("Refused"),
                            etas_host::ModelTermination::InvalidToolCall(_) => {
                                Some("InvalidToolCall")
                            }
                            etas_host::ModelTermination::InvalidOutput(_) => Some("InvalidOutput"),
                        };
                        summary["succeeded"] = json!(termination.is_none());
                        if let Some(reason) = termination {
                            summary["error_code"] = json!(reason);
                        }
                        summary["tool_calls"] = json!(output.message.tool_calls.iter().map(|call| {
                            let args = etas_host::host_value_to_json(&call.args).ok();
                            json!({"name":call.tool,"arguments_fingerprint":args.map(|args| {
                                blake3::hash(args.to_string().as_bytes()).to_hex().to_string()
                            })})
                        }).collect::<Vec<_>>());
                    }
                    Err(error) => record_error(&mut summary, error),
                }
            }
            Err(error) => record_error(&mut summary, error),
        }
        summary
    }
}

// Provider-specific usage details may include arbitrary strings. Only publish
// numeric counters and nested counter groups in the public execution trace.
fn counters(value: &Value) -> Value {
    let mut fields = serde_json::Map::new();
    for (name, v) in value.as_object().unwrap() {
        if v.is_number() {
            fields.insert(name.clone(), v.clone());
        } else if v.is_object() {
            let nested = counters(v);
            if nested.as_object().is_some_and(|m| !m.is_empty()) {
                fields.insert(name.clone(), nested);
            }
        }
    }
    Value::Object(fields)
}

fn request_summary(request: &ModelRequest, adapter: &str) -> Value {
    json!({
        "request_id":request.id.0,"adapter":adapter,"model":request.model.0,
        "message_count":request.messages.len(),
        "tool_result_messages":request.messages.iter().filter(|message| message.role == etas_host::ModelRole::Tool).count(),
        "tool_names":request.tools.iter().map(|tool| &tool.tool.name).collect::<Vec<_>>(),
        "tool_calls":[],"usage":null,"provider_usage":null,
        "provider_origin":null,"http_status":null,"request_bytes":null,"request_fingerprint":null,
        "succeeded":false,
    })
}

fn origin(summary: &mut Value, transport: &etas_host::HttpTransport) {
    // TransportEndpointAuthority has parsed this URL and removed query/fragment.
    // Keep scheme and authority while excluding any credential userinfo.
    let origin = transport
        .base_url()
        .split_once("://")
        .and_then(|(scheme, rest)| {
            rest.split('/')
                .next()?
                .rsplit('@')
                .next()
                .map(|host| format!("{scheme}://{host}"))
        });
    summary["provider_origin"] = json!(origin);
}

fn record_error(summary: &mut Value, error: &HostError) {
    summary["succeeded"] = json!(false);
    summary["error_code"] = json!(format!("{:?}", error.code));
    if let Some(detail) = error.details.iter().find(|detail| detail.key == "status") {
        summary["http_status"] = json!(detail.value.parse::<u16>().ok());
    }
}
