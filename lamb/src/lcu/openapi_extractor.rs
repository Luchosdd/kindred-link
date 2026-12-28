use crate::lcu::client::LcuClient;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::path::Path;

pub const MVP_PATH_PREFIXES: &[&str] = &[
    "/lol-gameflow/v1/",
    "/lol-lobby/v1/",
    "/lol-lobby/v2/",
    "/lol-matchmaking/v1/",
    "/lol-champ-select/v1/",
    "/lol-perks/v1/",
    "/lol-summoner/v1/current-summoner",
    "/system/v1/builds",
];

pub const MVP_EVENT_PREFIXES: &[&str] = &[
    "OnJsonApiEvent_lol-gameflow",
    "OnJsonApiEvent_lol-lobby",
    "OnJsonApiEvent_lol-matchmaking",
    "OnJsonApiEvent_lol-champ-select",
    "OnJsonApiEvent_lol-perks",
];

#[derive(Debug, Clone)]
pub struct ExtractionSummary {
    pub spec_version: String,
    pub kept_paths: usize,
    pub kept_schemas: usize,
    pub kept_events: usize,
    pub has_position_preferences: bool,
    pub has_swiftplay_player_slots: bool,
}

/// Filtra un documento OpenAPI v3 o Swagger v2 reteniendo solo rutas MVP y los esquemas
/// referenciados transitivamente por `$ref`.
pub fn filter_openapi_document(doc: &Value) -> (Value, ExtractionSummary) {
    let mut out = Map::new();
    let spec_version = if let Some(v) = doc.get("openapi").and_then(Value::as_str) {
        out.insert("openapi".to_string(), Value::String(v.to_string()));
        format!("openapi:{v}")
    } else if let Some(v) = doc.get("swagger").and_then(Value::as_str) {
        out.insert("swagger".to_string(), Value::String(v.to_string()));
        format!("swagger:{v}")
    } else {
        "unknown".to_string()
    };

    if let Some(info) = doc.get("info") {
        out.insert("info".to_string(), info.clone());
    }

    let mut filtered_paths = Map::new();
    let mut has_position_preferences = false;
    let mut has_swiftplay_player_slots = false;

    if let Some(paths) = doc.get("paths").and_then(Value::as_object) {
        for (path, item) in paths {
            if is_mvp_path(path) {
                if path.contains("position-preferences") {
                    has_position_preferences = true;
                }
                if path.contains("player-slots") {
                    has_swiftplay_player_slots = true;
                }
                filtered_paths.insert(path.clone(), item.clone());
            }
        }
    }

    let kept_paths = filtered_paths.len();
    let paths_value = Value::Object(filtered_paths);

    // OpenAPI v3 (`components.schemas`) vs Swagger v2 (`definitions`)
    let kept_schemas = if let Some(all_schemas) = doc
        .get("components")
        .and_then(|c| c.get("schemas"))
        .and_then(Value::as_object)
    {
        let retained = collect_transitive_schemas(
            &paths_value,
            all_schemas,
            "#/components/schemas/",
        );
        let count = retained.len();
        let mut components = Map::new();
        components.insert("schemas".to_string(), Value::Object(retained));
        out.insert("components".to_string(), Value::Object(components));
        count
    } else if let Some(all_defs) = doc.get("definitions").and_then(Value::as_object) {
        let retained =
            collect_transitive_schemas(&paths_value, all_defs, "#/definitions/");
        let count = retained.len();
        out.insert("definitions".to_string(), Value::Object(retained));
        count
    } else {
        0
    };

    out.insert("paths".to_string(), paths_value);

    let summary = ExtractionSummary {
        spec_version,
        kept_paths,
        kept_schemas,
        kept_events: 0,
        has_position_preferences,
        has_swiftplay_player_slots,
    };

    (Value::Object(out), summary)
}

/// Filtra la respuesta de `POST /Help` conservando solo eventos, funciones y tipos de los dominios MVP.
pub fn filter_help_document(help_doc: &Value) -> Value {
    let mut out = Map::new();

    out.insert("events".to_string(), filter_help_events(help_doc));

    if let Some(functions) = help_doc.get("functions").and_then(Value::as_object) {
        let mut filtered_fns = Map::new();
        for (name, desc) in functions {
            let lower = name.to_ascii_lowercase();
            if lower.contains("gameflow")
                || lower.contains("lobby")
                || lower.contains("matchmaking")
                || lower.contains("champselect")
                || lower.contains("champ_select")
                || lower.contains("champ-select")
                || lower.contains("perks")
                || lower.contains("summoner")
                || lower.contains("builds")
            {
                filtered_fns.insert(name.clone(), desc.clone());
            }
        }
        out.insert("functions".to_string(), Value::Object(filtered_fns));
    }

    if let Some(types) = help_doc.get("types").and_then(Value::as_object) {
        let mut filtered_types = Map::new();
        for (name, desc) in types {
            let lower = name.to_ascii_lowercase();
            if lower.contains("gameflow")
                || lower.contains("lobby")
                || lower.contains("matchmaking")
                || lower.contains("champselect")
                || lower.contains("perks")
                || lower.contains("summoner")
            {
                filtered_types.insert(name.clone(), desc.clone());
            }
        }
        out.insert("types".to_string(), Value::Object(filtered_types));
    }

    Value::Object(out)
}

/// Filtra la respuesta de `POST /Help` conservando solo eventos de los dominios MVP.
pub fn filter_help_events(help_doc: &Value) -> Value {
    let mut filtered = Map::new();

    if let Some(events) = help_doc.get("events").and_then(Value::as_object) {
        for (event_name, description) in events {
            if MVP_EVENT_PREFIXES
                .iter()
                .any(|prefix| event_name.starts_with(prefix))
            {
                filtered.insert(event_name.clone(), description.clone());
            }
        }
    }

    Value::Object(filtered)
}

fn is_mvp_path(path: &str) -> bool {
    MVP_PATH_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
}

fn collect_transitive_schemas(
    paths_value: &Value,
    all_schemas: &Map<String, Value>,
    ref_prefix: &str,
) -> Map<String, Value> {
    let mut queue = VecDeque::new();
    let mut visited = BTreeSet::new();

    let mut initial_refs = Vec::new();
    collect_refs(paths_value, ref_prefix, &mut initial_refs);
    for name in initial_refs {
        if visited.insert(name.clone()) {
            queue.push_back(name);
        }
    }

    let mut retained = Map::new();
    while let Some(name) = queue.pop_front() {
        if let Some(schema) = all_schemas.get(&name) {
            retained.insert(name, schema.clone());
            let mut nested_refs = Vec::new();
            collect_refs(schema, ref_prefix, &mut nested_refs);
            for next in nested_refs {
                if visited.insert(next.clone()) {
                    queue.push_back(next);
                }
            }
        }
    }

    retained
}

fn collect_refs(value: &Value, ref_prefix: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(ref_str)) = map.get("$ref") {
                if let Some(name) = ref_str.strip_prefix(ref_prefix) {
                    out.push(name.to_string());
                }
            }
            for child in map.values() {
                collect_refs(child, ref_prefix, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_refs(item, ref_prefix, out);
            }
        }
        _ => {}
    }
}

/// Descarga el esquema en vivo desde la LCU local, lo filtra y lo persiste en `output_dir`.
/// Si Swagger v3 y v2 no están habilitados (404 en builds actuales), usa `POST /Help` como fallback.
pub async fn extract_and_save_contracts(
    client: &LcuClient,
    output_dir: &Path,
) -> Result<ExtractionSummary, String> {
    fs::create_dir_all(output_dir)
        .map_err(|e| format!("no se pudo crear {}: {e}", output_dir.display()))?;

    let swagger_opt = match client.get_value("/swagger/v3/openapi.json").await {
        Ok(spec) => Some(spec),
        Err(v3_err) => {
            eprintln!("Aviso: /swagger/v3/openapi.json falló ({v3_err}); probando Swagger v2...");
            match client.get_value("/swagger/v2/swagger.json").await {
                Ok(spec) => Some(spec),
                Err(v2_err) => {
                    eprintln!(
                        "Aviso: /swagger/v2/swagger.json falló ({v2_err}); usando fallback POST /Help..."
                    );
                    None
                }
            }
        }
    };

    let help_raw = client.post_value("/Help", None).await.ok();
    let filtered_events = help_raw
        .as_ref()
        .map(filter_help_events)
        .unwrap_or_else(|| Value::Object(Map::new()));
    let kept_events = filtered_events.as_object().map(Map::len).unwrap_or(0);

    let events_path = output_dir.join("lcu-events.json");
    let events_json = serde_json::to_string_pretty(&filtered_events)
        .map_err(|e| format!("error serializando eventos filtrados: {e}"))?;
    fs::write(&events_path, events_json)
        .map_err(|e| format!("error escribiendo {}: {e}", events_path.display()))?;

    if let Some(raw_spec) = swagger_opt {
        let (filtered_spec, mut summary) = filter_openapi_document(&raw_spec);
        summary.kept_events = kept_events;

        let openapi_path = output_dir.join("lcu-subset.openapi.json");
        let openapi_json = serde_json::to_string_pretty(&filtered_spec)
            .map_err(|e| format!("error serializando OpenAPI filtrado: {e}"))?;
        fs::write(&openapi_path, openapi_json)
            .map_err(|e| format!("error escribiendo {}: {e}", openapi_path.display()))?;

        return Ok(summary);
    }

    let help_doc = help_raw
        .ok_or_else(|| "no se pudo obtener OpenAPI v3, Swagger v2 ni POST /Help".to_string())?;
    let filtered_help = filter_help_document(&help_doc);

    let kept_paths = filtered_help
        .get("functions")
        .and_then(Value::as_object)
        .map(Map::len)
        .unwrap_or(0);
    let kept_schemas = filtered_help
        .get("types")
        .and_then(Value::as_object)
        .map(Map::len)
        .unwrap_or(0);

    let help_json = serde_json::to_string_pretty(&filtered_help)
        .map_err(|e| format!("error serializando fallback /Help filtrado: {e}"))?;
    let has_position_preferences = help_json.contains("PositionPreference")
        || help_json.contains("position-preferences");
    let has_swiftplay_player_slots = help_json.contains("PlayerSlot")
        || help_json.contains("player-slots")
        || help_json.contains("playerSlots");

    let help_path = output_dir.join("lcu-help-subset.json");
    fs::write(&help_path, help_json)
        .map_err(|e| format!("error escribiendo {}: {e}", help_path.display()))?;

    Ok(ExtractionSummary {
        spec_version: "help-fallback".to_string(),
        kept_paths,
        kept_schemas,
        kept_events,
        has_position_preferences,
        has_swiftplay_player_slots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn filters_mvp_paths_and_transitive_refs_only() {
        let doc = json!({
            "openapi": "3.0.1",
            "info": { "title": "LCU", "version": "1.0" },
            "paths": {
                "/lol-lobby/v2/lobby/members/localMember/position-preferences": {
                    "put": {
                        "requestBody": {
                            "content": {
                                "application/json": {
                                    "schema": { "$ref": "#/components/schemas/PositionPrefs" }
                                }
                            }
                        }
                    }
                },
                "/lol-lobby/v1/lobby/members/localMember/player-slots": {
                    "put": {}
                },
                "/lol-store/v1/catalog": {
                    "get": {
                        "responses": {
                            "200": {
                                "content": {
                                    "application/json": {
                                        "schema": { "$ref": "#/components/schemas/Unrelated" }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "components": {
                "schemas": {
                    "PositionPrefs": {
                        "type": "object",
                        "properties": {
                            "role": { "$ref": "#/components/schemas/RoleEnum" }
                        }
                    },
                    "RoleEnum": {
                        "type": "string",
                        "enum": ["TOP", "MIDDLE"]
                    },
                    "Unrelated": {
                        "type": "object"
                    }
                }
            }
        });

        let (filtered, summary) = filter_openapi_document(&doc);
        assert_eq!(summary.spec_version, "openapi:3.0.1");
        assert_eq!(summary.kept_paths, 2);
        assert_eq!(summary.kept_schemas, 2);
        assert!(summary.has_position_preferences);
        assert!(summary.has_swiftplay_player_slots);

        let paths = filtered["paths"].as_object().unwrap();
        assert!(!paths.contains_key("/lol-store/v1/catalog"));

        let schemas = filtered["components"]["schemas"].as_object().unwrap();
        assert!(schemas.contains_key("PositionPrefs"));
        assert!(schemas.contains_key("RoleEnum"));
        assert!(!schemas.contains_key("Unrelated"));
    }

    #[test]
    fn filters_help_events_to_mvp_domains() {
        let help = json!({
            "events": {
                "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase": "Phase updates",
                "OnJsonApiEvent_lol-lobby_v2_lobby": "Lobby updates",
                "OnJsonApiEvent_lol-store_v1_wallet": "Unrelated"
            }
        });

        let filtered = filter_help_events(&help);
        let obj = filtered.as_object().unwrap();
        assert_eq!(obj.len(), 2);
        assert!(obj.contains_key("OnJsonApiEvent_lol-gameflow_v1_gameflow-phase"));
        assert!(obj.contains_key("OnJsonApiEvent_lol-lobby_v2_lobby"));
        assert!(!obj.contains_key("OnJsonApiEvent_lol-store_v1_wallet"));
    }

    #[test]
    fn filters_help_document_fallback_sections() {
        let help = json!({
            "events": {
                "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase": "Phase updates",
                "OnJsonApiEvent_lol-store_v1_wallet": "Unrelated"
            },
            "functions": {
                "GetLolLobbyV2Lobby": "Read lobby",
                "GetLolStoreV1Catalog": "Unrelated"
            },
            "types": {
                "LolLobbyLobbyDto": "Lobby DTO",
                "LolStoreCatalogItem": "Unrelated"
            }
        });

        let filtered = filter_help_document(&help);
        assert_eq!(filtered["events"].as_object().unwrap().len(), 1);
        assert_eq!(filtered["functions"].as_object().unwrap().len(), 1);
        assert!(filtered["functions"]
            .as_object()
            .unwrap()
            .contains_key("GetLolLobbyV2Lobby"));
        assert_eq!(filtered["types"].as_object().unwrap().len(), 1);
        assert!(filtered["types"]
            .as_object()
            .unwrap()
            .contains_key("LolLobbyLobbyDto"));
    }
}
