use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct InteractionResponse {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub created: String,
    pub modified: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub freeze_time: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_internal: Option<bool>,
    pub rules: Vec<InteractionRule>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
    #[serde(flatten, default)]
    pub extra: HashMap<String, Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Details {}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(untagged)]
pub enum FieldValue {
    StringValue(String),
    BooleanValue(bool),
    IntegerValue(i32),
    FloatValue(f32),
    /// Before `Struct`, which would take the items of a list for its fields.
    List(Vec<Value>),
    Struct(Details),
    /// Whatever else a driver reports; without it, one such value would spoil the whole answer.
    Other(Value),
}

/// A rule as the controller sent it. The gateway does not look inside triggers, constraints and
/// actions: they are nested functions of any depth, and whatever is lost here is lost for good as
/// soon as somebody saves the scenario.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct InteractionRule {
    #[serde(flatten)]
    fields: serde_json::Map<String, Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ValueItem {
    pub r#type: String,
    pub value: Option<FieldValue>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_rule_keeps_its_conditions_its_delay_and_what_the_gateway_does_not_know() {
        let state = |property: &str| {
            json!({
                "type": "GetEntityStateProperty",
                "params": {
                    "entityId": {"type": "Constant", "value": "/capability/window"},
                    "targetPropertyName": {"type": "Constant", "value": property}
                }
            })
        };
        let interaction = json!({
            "id": "i", "created": "2026-01-01T00:00:00Z", "modified": "2026-01-01T00:00:00Z",
            "freezeTime": 60,
            "rules": [{
                "id": "r",
                "conditionsEvaluationDelay": 120,
                "triggers": [{
                    "type": "Event", "eventType": "StateChanged", "source": "/capability/temp",
                    "conditions": [{"type": "Less", "params": {
                        "leftOp": {"type": "GetEventProperty", "params": {"eventPropertyName": {"type": "Constant", "value": "temperature"}}},
                        "rightOp": {"type": "Constant", "value": 17.3}
                    }}]
                }],
                "constraints": [{"type": "Equal", "params": {
                    "leftOp": state("isOpen"), "rightOp": {"type": "Constant", "value": false}
                }, "tags": {"groupedUid": "g"}}],
                "actions": [{"type": "Toggle", "target": "/capability/lamp", "somethingNew": [1, 2]}],
                "tags": {"templateRuleId": "1"}
            }]
        });
        let parsed: InteractionResponse = serde_json::from_value(interaction.clone()).unwrap();
        assert_eq!(serde_json::to_value(parsed).unwrap(), interaction);
    }
}
