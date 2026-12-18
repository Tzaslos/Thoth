use super::{
    context, model_provider::validate_endpoint, service::validate_wav, tool_registry,
    AssistantService,
};

#[test]
fn only_numeric_http_loopback_endpoints_are_accepted() {
    assert!(validate_endpoint("http://127.0.0.1:13305").is_ok());
    assert!(validate_endpoint("http://[::1]:13305").is_ok());
    for endpoint in [
        "http://example.com:13305",
        "https://127.0.0.1:13305",
        "http://localhost:13305",
        "http://127.0.0.1:13305/path",
        "http://user:pass@127.0.0.1:13305",
    ] {
        assert!(validate_endpoint(endpoint).is_err(), "accepted {endpoint}");
    }
}

#[test]
fn assistant_registry_contains_only_approved_read_tools() {
    let definitions = tool_registry::definitions();
    assert_eq!(definitions.len(), 19);
    assert!(definitions.iter().all(|tool| tool
        .pointer("/function/name")
        .and_then(serde_json::Value::as_str)
        != Some("refresh_market")));
    assert!(definitions.iter().all(|tool| tool
        .pointer("/function/parameters/additionalProperties")
        .and_then(serde_json::Value::as_bool)
        == Some(false)));
}

#[test]
fn assistant_context_is_bounded_and_omits_tool_hidden_fields() {
    let messages = Vec::new();
    let context = context::build_messages(&messages, 16_000, true);
    assert_eq!(context.len(), 1);
    assert_eq!(context[0]["role"], "system");
    assert!(context[0]["content"]
        .as_str()
        .unwrap()
        .contains("Never invent missing values"));
}

#[test]
fn text_only_context_explains_unverified_tools_without_claiming_they_do_not_exist() {
    let context = context::build_messages(&[], 16_000, false);
    let prompt = context[0]["content"].as_str().unwrap();
    assert!(prompt.contains("has not passed THOTH's tool-calling compatibility test"));
    assert!(prompt.contains("Do not claim THOTH has no market-data tools"));
    assert!(prompt.contains("Never guess or invent current or historical market data"));
}

#[test]
fn transcription_accepts_only_nonempty_mono_16khz_pcm16_wav() {
    let mut wav = vec![0u8; 46];
    wav[0..4].copy_from_slice(b"RIFF");
    wav[4..8].copy_from_slice(&38u32.to_le_bytes());
    wav[8..12].copy_from_slice(b"WAVE");
    wav[12..16].copy_from_slice(b"fmt ");
    wav[16..20].copy_from_slice(&16u32.to_le_bytes());
    wav[20..22].copy_from_slice(&1u16.to_le_bytes());
    wav[22..24].copy_from_slice(&1u16.to_le_bytes());
    wav[24..28].copy_from_slice(&16_000u32.to_le_bytes());
    wav[28..32].copy_from_slice(&32_000u32.to_le_bytes());
    wav[32..34].copy_from_slice(&2u16.to_le_bytes());
    wav[34..36].copy_from_slice(&16u16.to_le_bytes());
    wav[36..40].copy_from_slice(b"data");
    wav[40..44].copy_from_slice(&2u32.to_le_bytes());
    assert!(validate_wav(&wav).is_ok());
    let mut stereo = wav.clone();
    stereo[22..24].copy_from_slice(&2u16.to_le_bytes());
    assert!(validate_wav(&stereo).is_err());
    let mut empty = wav.clone();
    empty.truncate(44);
    empty[4..8].copy_from_slice(&36u32.to_le_bytes());
    empty[40..44].copy_from_slice(&0u32.to_le_bytes());
    assert!(validate_wav(&empty).is_err());
}

#[test]
fn retained_audio_paths_cannot_escape_the_application_audio_folder() {
    let directory = std::path::Path::new("C:/thoth/audio");
    let safe = format!("{}.wav", uuid::Uuid::new_v4());
    assert!(super::service::retained_audio_path(directory, &safe).is_some());
    assert!(super::service::retained_audio_path(directory, "../../outside.wav").is_none());
    assert!(super::service::retained_audio_path(directory, "not-a-uuid.wav").is_none());
}

#[tokio::test]
async fn cloud_speech_cannot_be_enabled_without_explicit_privacy_consent() {
    let path =
        std::env::temp_dir().join(format!("thoth-assistant-{}.sqlite3", uuid::Uuid::new_v4()));
    let database = crate::db::Database::connect(&path).await.unwrap();
    let service = AssistantService::new(
        database.clone(),
        std::env::temp_dir().join("thoth-test-audio"),
    )
    .unwrap();
    assert!(service
        .update_setting("assistant_elevenlabs_enabled", "true")
        .await
        .is_err());
    assert!(service
        .update_setting("ai_network_mode", "approved_sources")
        .await
        .is_err());
    service
        .update_setting("assistant_elevenlabs_consent", "true")
        .await
        .unwrap();
    assert!(service
        .update_setting("assistant_elevenlabs_enabled", "true")
        .await
        .is_ok());
    drop(service);
    drop(database);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
}
