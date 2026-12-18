use serde::Serialize;
use serde_json::{Map, Value};

const MAX_METADATA_BYTES: usize = 256 * 1024;
const MAX_MODIFIERS_PER_GROUP: usize = 100;
const MAX_TEXT_CHARS: usize = 4_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketItemAttributes {
    pub item_id: String,
    pub item_name: String,
    pub base_type: Option<String>,
    pub category_id: String,
    pub league_id: String,
    pub variant: Option<Value>,
    pub item_category: Option<Value>,
    pub corrupted: Option<bool>,
    pub level_required: Option<Value>,
    pub implicit_modifiers: Option<Value>,
    pub explicit_modifiers: Option<Value>,
    pub granted_skill_modifiers: Option<Value>,
    pub property_modifiers: Option<Value>,
    pub requirement_modifiers: Option<Value>,
    pub utility_modifiers: Option<Value>,
    pub spark_line: Option<Value>,
    pub limited_to: Option<Value>,
    pub radius: Option<Value>,
    pub flavour_text: Option<String>,
    pub icon_url: Option<String>,
    pub metadata_available: bool,
    pub metadata_status: String,
    pub source_id: Option<String>,
    pub source_name: &'static str,
    pub observed_at: Option<String>,
    pub freshness: String,
}

impl MarketItemAttributes {
    pub(super) fn from_stored(
        item_id: String,
        item_name: String,
        base_type: Option<String>,
        category_id: String,
        league_id: String,
        source_id: Option<String>,
        metadata: Option<&str>,
        observed_at: Option<String>,
        freshness: String,
    ) -> Self {
        let mut result = Self {
            item_id,
            item_name,
            base_type,
            category_id,
            league_id,
            variant: None,
            item_category: None,
            corrupted: None,
            level_required: None,
            implicit_modifiers: None,
            explicit_modifiers: None,
            granted_skill_modifiers: None,
            property_modifiers: None,
            requirement_modifiers: None,
            utility_modifiers: None,
            spark_line: None,
            limited_to: None,
            radius: None,
            flavour_text: None,
            icon_url: None,
            metadata_available: false,
            metadata_status: "unavailable".into(),
            source_id,
            source_name: "poe.ninja public market API",
            observed_at,
            freshness,
        };
        let Some(raw) = metadata.filter(|v| !v.trim().is_empty()) else {
            return result;
        };
        if raw.len() > MAX_METADATA_BYTES {
            result.metadata_status = "invalid_oversized".into();
            return result;
        }
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            result.metadata_status = "invalid_json".into();
            return result;
        };
        let Some(object) = value.as_object() else {
            result.metadata_status = "invalid_shape".into();
            return result;
        };
        result.metadata_available = true;
        result.metadata_status = "available".into();
        result.variant = bounded_value(object.get("variant"));
        result.item_category = bounded_value(object.get("category"));
        result.corrupted = object.get("corrupted").and_then(Value::as_bool);
        result.level_required = bounded_value(object.get("levelRequired"));
        result.implicit_modifiers = modifier_group(object.get("implicitModifiers"));
        result.explicit_modifiers = modifier_group(object.get("explicitModifiers"));
        result.granted_skill_modifiers = modifier_group(object.get("grantedSkillModifiers"));
        result.property_modifiers = modifier_group(object.get("propertyModifiers"));
        result.requirement_modifiers = modifier_group(object.get("requirementModifiers"));
        result.utility_modifiers = modifier_group(object.get("utilityModifiers"));
        result.spark_line = bounded_value(object.get("sparkLine"));
        result.limited_to = bounded_value(object.get("limitedTo"));
        result.radius = bounded_value(object.get("radius"));
        result.flavour_text = object
            .get("flavourText")
            .and_then(Value::as_str)
            .map(bounded_text);
        result.icon_url = object
            .get("icon")
            .and_then(Value::as_str)
            .filter(|url| trusted_icon_url(url))
            .map(bounded_text);
        result
    }
}

fn modifier_group(value: Option<&Value>) -> Option<Value> {
    let value = value?;
    if value.is_null() {
        return None;
    }
    match value {
        Value::Array(values) => Some(Value::Array(
            values
                .iter()
                .take(MAX_MODIFIERS_PER_GROUP)
                .map(sanitize_value)
                .collect(),
        )),
        other => Some(sanitize_value(other)),
    }
}

fn bounded_value(value: Option<&Value>) -> Option<Value> {
    value.filter(|v| !v.is_null()).map(sanitize_value)
}

fn sanitize_value(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(bounded_text(text)),
        Value::Array(values) => Value::Array(values.iter().take(100).map(sanitize_value).collect()),
        Value::Object(values) => {
            let safe: Map<String, Value> = values
                .iter()
                .take(100)
                .map(|(key, value)| (bounded_text(key), sanitize_value(value)))
                .collect();
            Value::Object(safe)
        }
        _ => value.clone(),
    }
}

fn bounded_text(value: &str) -> String {
    value.chars().take(MAX_TEXT_CHARS).collect()
}

fn trusted_icon_url(value: &str) -> bool {
    url::Url::parse(value).ok().is_some_and(|url| {
        url.scheme() == "https"
            && url.host_str().is_some_and(|host| {
                host == "poe.ninja" || host.ends_with(".poe.ninja") || host == "web.poecdn.com"
            })
            && url.username().is_empty()
            && url.password().is_none()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: Option<&str>) -> MarketItemAttributes {
        MarketItemAttributes::from_stored(
            "item-1".into(),
            "Sample item".into(),
            Some("Base".into()),
            "unique_weapons".into(),
            "League".into(),
            Some("poe_ninja".into()),
            raw,
            Some("2026-12-18T10:00:00Z".into()),
            "available".into(),
        )
    }

    #[test]
    fn parses_full_structured_metadata_and_preserves_unknown_fields() {
        let value = parse(Some(
            r#"{"variant":"Dusk","category":"weapon","corrupted":true,"levelRequired":82,"implicitModifiers":[{"text":"Implicit","range":[1,2],"futureField":9}],"explicitModifiers":[{"text":"Explicit"}],"grantedSkillModifiers":[{"text":"Skill"}],"propertyModifiers":[{"text":"Damage","values":[[10,20]]}],"requirementModifiers":[{"text":"Level","value":82}],"utilityModifiers":[{"text":"Quality"}],"flavourText":"Lore","icon":"https://web.poecdn.com/test.png"}"#,
        ));
        assert!(value.metadata_available);
        assert_eq!(
            value.explicit_modifiers.as_ref().unwrap()[0]["text"],
            "Explicit"
        );
        assert_eq!(
            value.implicit_modifiers.as_ref().unwrap()[0]["futureField"],
            9
        );
        assert_eq!(
            value.property_modifiers.as_ref().unwrap()[0]["values"][0][1],
            20
        );
        assert_eq!(
            value.icon_url.as_deref(),
            Some("https://web.poecdn.com/test.png")
        );
    }

    #[test]
    fn distinguishes_absent_empty_partial_null_and_corrupt_metadata() {
        assert_eq!(parse(None).metadata_status, "unavailable");
        let empty = parse(Some("{}"));
        assert!(empty.metadata_available);
        assert_eq!(empty.implicit_modifiers, None);
        let partial = parse(Some(r#"{"explicitModifiers":[]}"#));
        assert_eq!(partial.explicit_modifiers, Some(Value::Array(vec![])));
        assert_eq!(parse(Some("null")).metadata_status, "invalid_shape");
        assert_eq!(parse(Some("{broken")).metadata_status, "invalid_json");
    }

    #[test]
    fn oversized_metadata_and_untrusted_icons_are_rejected() {
        assert_eq!(
            parse(Some(&"x".repeat(MAX_METADATA_BYTES + 1))).metadata_status,
            "invalid_oversized"
        );
        let value = parse(Some(r#"{"icon":"http://web.poecdn.com/bad"}"#));
        assert!(value.metadata_available);
        assert_eq!(value.icon_url, None);
    }

    #[test]
    fn modifier_counts_and_text_are_bounded() {
        let modifiers = (0..(MAX_MODIFIERS_PER_GROUP + 5))
            .map(|_| serde_json::json!({"text": "x".repeat(100)}))
            .collect::<Vec<_>>();
        let stored = serde_json::json!({"explicitModifiers": modifiers}).to_string();
        let parsed = parse(Some(&stored));
        let rows = parsed.explicit_modifiers.unwrap();
        assert_eq!(rows.as_array().unwrap().len(), MAX_MODIFIERS_PER_GROUP);
        assert_eq!(rows[0]["text"].as_str().unwrap().chars().count(), 100);
        let long_text = serde_json::json!({
            "explicitModifiers": [{"text": "x".repeat(MAX_TEXT_CHARS + 50)}]
        })
        .to_string();
        let long_text = parse(Some(&long_text));
        assert_eq!(
            long_text.explicit_modifiers.unwrap()[0]["text"]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            MAX_TEXT_CHARS
        );
    }
}
