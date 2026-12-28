use crate::lcu::client::{LcuClient, LcuError, LcuWsClient, MVP_LCU_EVENTS};
use crate::lcu::discovery::LockfileCredentials;
use serde_json::{json, Value};
use std::time::Duration;

const SENSITIVE_KEYS: &[&str] = &[
    "summonerId",
    "accountId",
    "puuid",
    "gameName",
    "tagLine",
    "summonerName",
    "displayName",
    "internalName",
    "obfuscatedPuuid",
    "obfuscatedSummonerId",
    "invitationId",
    "partyId",
];

/// Ejecuta una prueba aislada de lectura REST y escucha selectiva de eventos WebSocket.
/// No imprime identificadores personales ni tokens de autenticación.
pub async fn run_probe(
    creds: &LockfileCredentials,
    client: &LcuClient,
    listen_secs: u64,
) -> Result<(), String> {
    println!("Conexión LCU detectada: {:?}", creds);

    if let Ok(builds) = client.get_value("/system/v1/builds").await {
        let patch = builds
            .get("patchline")
            .and_then(Value::as_str)
            .unwrap_or("?");
        let version = builds
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("?");
        println!("Build LCU: patchline={patch}, version={version}");
    }

    match client.get_value("/lol-gameflow/v1/gameflow-phase").await {
        Ok(phase) => println!("Gameflow phase: {phase}"),
        Err(err) => println!("Aviso leyendo gameflow-phase: {err}"),
    }

    match client.get_value("/lol-perks/v1/currentpage").await {
        Ok(page) => {
            let id = page.get("id").and_then(Value::as_i64).unwrap_or(-1);
            let name = page.get("name").and_then(Value::as_str).unwrap_or("?");
            let primary = page
                .get("primaryStyleId")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            println!("Página de runas activa: id={id}, name={name:?}, primaryStyleId={primary}");
        }
        Err(err) => println!("Aviso leyendo currentpage de runas: {err}"),
    }

    match client.get_value("/lol-lobby/v2/lobby").await {
        Ok(lobby) => {
            let queue_id = lobby
                .pointer("/gameConfig/queueId")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            let game_mode = lobby
                .pointer("/gameConfig/gameMode")
                .and_then(Value::as_str)
                .unwrap_or("?");
            let member_count = lobby
                .get("members")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            let first = lobby
                .pointer("/localMember/firstPositionPreference")
                .and_then(Value::as_str)
                .unwrap_or("-");
            let second = lobby
                .pointer("/localMember/secondPositionPreference")
                .and_then(Value::as_str)
                .unwrap_or("-");
            println!(
                "Lobby activo: queueId={queue_id}, gameMode={game_mode}, miembros={member_count}, roles=({first}, {second})"
            );
        }
        Err(LcuError::HttpStatus { status, .. }) if status.as_u16() == 404 => {
            println!("Lobby activo: ninguno (404 esperado fuera de lobby)");
        }
        Err(err) => println!("Aviso leyendo lobby: {err}"),
    }

    if listen_secs == 0 {
        return Ok(());
    }

    println!(
        "\nConectando WebSocket selectivo ({} eventos MVP) durante {listen_secs}s...",
        MVP_LCU_EVENTS.len()
    );
    let mut ws = LcuWsClient::connect_and_subscribe(creds, MVP_LCU_EVENTS)
        .await
        .map_err(|e| e.to_string())?;

    let deadline = tokio::time::sleep(Duration::from_secs(listen_secs));
    tokio::pin!(deadline);

    let mut received = 0usize;
    loop {
        tokio::select! {
            _ = &mut deadline => {
                println!("Escucha finalizada ({received} eventos recibidos).");
                break;
            }
            next = ws.next_event() => {
                match next {
                    Ok(Some(ev)) => {
                        received += 1;
                        println!(
                            "  [WS #{received}] {} {} -> {}",
                            ev.event_type,
                            ev.uri,
                            summarize_json(&ev.data)
                        );
                    }
                    Ok(None) => {
                        println!("WebSocket cerrado por la LCU tras {received} eventos.");
                        break;
                    }
                    Err(e) => {
                        return Err(format!("error en WebSocket LCU: {e}"));
                    }
                }
            }
        }
    }

    ws.close().await;
    Ok(())
}

/// Prueba reversible de lectura/escritura sobre `position-preferences` en un lobby Draft/Ranked.
pub async fn run_role_write_test(
    client: &LcuClient,
    first_role: &str,
    second_role: &str,
    restore: bool,
) -> Result<(), String> {
    let lobby = client
        .get_value("/lol-lobby/v2/lobby")
        .await
        .map_err(|e| format!("necesitás estar dentro de un lobby Draft/Ranked: {e}"))?;

    let original_first = lobby
        .pointer("/localMember/firstPositionPreference")
        .and_then(Value::as_str)
        .unwrap_or("UNSELECTED")
        .to_string();
    let original_second = lobby
        .pointer("/localMember/secondPositionPreference")
        .and_then(Value::as_str)
        .unwrap_or("UNSELECTED")
        .to_string();

    println!("Roles actuales: ({original_first}, {original_second})");

    let target = json!({
        "firstPreference": first_role.to_uppercase(),
        "secondPreference": second_role.to_uppercase(),
    });
    println!("Escribiendo nuevos roles: {target}");
    client
        .put_value(
            "/lol-lobby/v2/lobby/members/localMember/position-preferences",
            Some(&target),
        )
        .await
        .map_err(|e| format!("falló PUT position-preferences: {e}"))?;

    let updated = client
        .get_value("/lol-lobby/v2/lobby")
        .await
        .map_err(|e| format!("falló re-lectura del lobby: {e}"))?;
    let updated_first = updated
        .pointer("/localMember/firstPositionPreference")
        .and_then(Value::as_str)
        .unwrap_or("?");
    let updated_second = updated
        .pointer("/localMember/secondPositionPreference")
        .and_then(Value::as_str)
        .unwrap_or("?");
    println!("Roles confirmados tras escritura: ({updated_first}, {updated_second})");

    if restore {
        let restore_payload = json!({
            "firstPreference": original_first,
            "secondPreference": original_second,
        });
        client
            .put_value(
                "/lol-lobby/v2/lobby/members/localMember/position-preferences",
                Some(&restore_payload),
            )
            .await
            .map_err(|e| format!("falló restauración de roles originales: {e}"))?;
        println!("Roles originales restaurados: ({original_first}, {original_second})");
    }

    Ok(())
}

/// Lee la estructura de slots de Partida Rápida (Swiftplay) omitiendo identificadores personales.
pub async fn run_swiftplay_read(client: &LcuClient) -> Result<(), String> {
    match client.get_value("/lol-lobby/v2/lobby").await {
        Ok(lobby) => {
            let queue_id = lobby
                .pointer("/gameConfig/queueId")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            let game_mode = lobby
                .pointer("/gameConfig/gameMode")
                .and_then(Value::as_str)
                .unwrap_or("?");
            println!("Lobby actual: queueId={queue_id}, gameMode={game_mode}");
            if let Some(local_member) = lobby.get("localMember") {
                let redacted = redact_sensitive(local_member);
                println!(
                    "localMember (redactado):\n{}",
                    serde_json::to_string_pretty(&redacted).unwrap_or_default()
                );
            }
        }
        Err(e) => return Err(format!("no se pudo leer /lol-lobby/v2/lobby: {e}")),
    }

    match client
        .get_value("/lol-lobby/v1/lobby/members/localMember/player-slots")
        .await
    {
        Ok(slots) => {
            let redacted = redact_sensitive(&slots);
            println!(
                "GET player-slots (redactado):\n{}",
                serde_json::to_string_pretty(&redacted).unwrap_or_default()
            );
        }
        Err(e) => {
            println!("GET /lol-lobby/v1/lobby/members/localMember/player-slots respondió: {e}");
        }
    }

    Ok(())
}

fn redact_sensitive(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if SENSITIVE_KEYS.iter().any(|s| s == k) {
                    out.insert(k.clone(), Value::String("[REDACTED]".to_string()));
                } else {
                    out.insert(k.clone(), redact_sensitive(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_sensitive).collect()),
        other => other.clone(),
    }
}

fn summarize_json(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&str> = map.keys().take(6).map(String::as_str).collect();
            if map.len() > 6 {
                keys.push("...");
            }
            format!("object({} keys: [{}])", map.len(), keys.join(", "))
        }
        Value::Array(arr) => format!("array(len={})", arr.len()),
        Value::String(s) => format!("{s:?}"),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_personal_identifiers_recursively() {
        let input = json!({
            "summonerId": 123456,
            "puuid": "abc-def",
            "gameName": "Player",
            "tagLine": "LAS",
            "firstPositionPreference": "MIDDLE",
            "playerSlots": [
                {
                    "championId": 203,
                    "positionPreference": "JUNGLE",
                    "displayName": "Hidden"
                }
            ]
        });

        let out = redact_sensitive(&input);
        assert_eq!(out["summonerId"], "[REDACTED]");
        assert_eq!(out["puuid"], "[REDACTED]");
        assert_eq!(out["gameName"], "[REDACTED]");
        assert_eq!(out["tagLine"], "[REDACTED]");
        assert_eq!(out["firstPositionPreference"], "MIDDLE");
        assert_eq!(out["playerSlots"][0]["championId"], 203);
        assert_eq!(out["playerSlots"][0]["positionPreference"], "JUNGLE");
        assert_eq!(out["playerSlots"][0]["displayName"], "[REDACTED]");
    }
}
