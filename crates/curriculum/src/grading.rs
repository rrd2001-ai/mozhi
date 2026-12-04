//! Deterministic grading. No LLM is involved: exercises whose answers can be
//! checked by rules are graded here, so lessons keep working when AI
//! providers are down. Open-ended kinds return `None` and go to the
//! AI-assisted or speech grader.
//!
//! Exercise `content` shapes (validated on publish by the content portal):
//! * multiple_choice / listen_select: `{"options":[...], "answer_index": n}`
//! * translate_*, listen_type, fill_blank: `{"accepted": ["...", "..."]}`
//! * reorder_words: `{"tokens":[...], "answer":["...", ...]}`
//! * match_pairs: `{"pairs":[["a","b"], ...]}`

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Grade {
    pub is_correct: bool,
    /// 0–1. Partial credit where the kind allows it.
    pub score: f32,
    /// The canonical answer to show after a wrong response.
    pub expected: Option<String>,
}

pub fn grade(kind: &str, content: &Value, response: &Value) -> Option<Grade> {
    match kind {
        "introduce_word" => Some(Grade {
            is_correct: true,
            score: 1.0,
            expected: None,
        }),
        "multiple_choice" | "listen_select" => {
            let answer = content.get("answer_index")?.as_u64()?;
            let chosen = response.get("choice_index")?.as_u64()?;
            let expected = content
                .get("options")
                .and_then(|o| o.get(answer as usize))
                .and_then(Value::as_str)
                .map(str::to_owned);
            Some(binary(chosen == answer, expected))
        }
        "translate_to_target" | "translate_to_source" | "listen_type" | "fill_blank" => {
            let accepted: Vec<&str> = content
                .get("accepted")?
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let text = response.get("text")?.as_str()?;
            let given = normalize(text);
            let ok = accepted.iter().any(|a| normalize(a) == given);
            Some(binary(ok, accepted.first().map(|s| s.to_string())))
        }
        "reorder_words" => {
            let answer: Vec<&str> = str_array(content.get("answer")?)?;
            let given: Vec<&str> = str_array(response.get("tokens")?)?;
            Some(binary(answer == given, Some(answer.join(" "))))
        }
        "match_pairs" => {
            let pairs = content.get("pairs")?.as_array()?;
            let given = response.get("pairs")?.as_array()?;
            if pairs.is_empty() {
                return None;
            }
            let correct = given.iter().filter(|g| pairs.contains(g)).count();
            let score = correct as f32 / pairs.len() as f32;
            Some(Grade {
                is_correct: correct == pairs.len() && given.len() == pairs.len(),
                score,
                expected: None,
            })
        }
        // speak_phrase, free_write, ai_dialogue: graded elsewhere.
        _ => None,
    }
}

fn binary(ok: bool, expected: Option<String>) -> Grade {
    Grade {
        is_correct: ok,
        score: if ok { 1.0 } else { 0.0 },
        expected: if ok { None } else { expected },
    }
}

fn str_array(v: &Value) -> Option<Vec<&str>> {
    v.as_array()?.iter().map(Value::as_str).collect()
}

/// Case-fold, trim, collapse whitespace and drop sentence punctuation.
/// Indic scripts have no case; danda (।) is treated as punctuation.
fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| {
            !matches!(
                c,
                '.' | ',' | '!' | '?' | ';' | ':' | '"' | '\'' | '।' | '॥'
            )
        })
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn translation_accepts_alternatives_and_ignores_punctuation() {
        let content =
            json!({"accepted": ["I'd like a coffee, please.", "I would like a coffee please"]});
        let g = grade(
            "translate_to_target",
            &content,
            &json!({"text": "i would like a  coffee please"}),
        )
        .unwrap();
        assert!(g.is_correct);
        let g = grade(
            "translate_to_target",
            &content,
            &json!({"text": "I want coffee"}),
        )
        .unwrap();
        assert!(!g.is_correct);
        assert_eq!(g.expected.as_deref(), Some("I'd like a coffee, please."));
    }

    #[test]
    fn indic_text_matches_with_danda() {
        let content = json!({"accepted": ["मुझे एक कॉफ़ी चाहिए।"]});
        let g = grade(
            "translate_to_target",
            &content,
            &json!({"text": "मुझे एक कॉफ़ी चाहिए"}),
        )
        .unwrap();
        assert!(g.is_correct);
    }

    #[test]
    fn multiple_choice() {
        let content = json!({"options": ["வணக்கம்", "நன்றி"], "answer_index": 0});
        assert!(
            grade("multiple_choice", &content, &json!({"choice_index": 0}))
                .unwrap()
                .is_correct
        );
        let wrong = grade("multiple_choice", &content, &json!({"choice_index": 1})).unwrap();
        assert_eq!(wrong.expected.as_deref(), Some("வணக்கம்"));
    }

    #[test]
    fn match_pairs_gives_partial_credit() {
        let content = json!({"pairs": [["hello", "నమస్కారం"], ["thanks", "ధన్యవాదాలు"]]});
        let g = grade(
            "match_pairs",
            &content,
            &json!({"pairs": [["hello", "నమస్కారం"], ["thanks", "x"]]}),
        )
        .unwrap();
        assert!(!g.is_correct);
        assert!((g.score - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn open_ended_kinds_are_not_graded_here() {
        assert!(grade("free_write", &json!({}), &json!({"text": "hi"})).is_none());
    }

    #[test]
    fn malformed_response_is_none() {
        assert!(grade(
            "multiple_choice",
            &json!({"answer_index": 0}),
            &json!({"text": "a"})
        )
        .is_none());
    }
}
