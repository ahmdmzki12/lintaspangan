use serde::{Deserialize, Serialize};

use crate::agent::state_machine::ArbitrageMode;

/// Initial call plus at most two retries (PRD §5.1 P11).
pub const MAX_ATTEMPTS: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanProposal {
    pub action: String,
    #[serde(default)]
    pub hub_code: Option<String>,
    #[serde(default)]
    pub rationale: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanSource {
    Llm,
    Fallback,
}

#[derive(Debug, Clone)]
pub struct PlannerOutcome {
    pub proposal: PlanProposal,
    pub source: PlanSource,
    pub attempts: u8,
    pub last_error: Option<String>,
}

/// The live planner will implement this with an HTTP client; tests use a mock.
pub trait PlannerLlm {
    fn complete(&self, prompt: &str) -> Result<String, String>;
}

pub fn prompt_for(mode: ArbitrageMode) -> &'static str {
    match mode {
        ArbitrageMode::PreDispatch => {
            "Mode 1 PRE_DISPATCH. Pilih kota tujuan dari kandidat yang sudah dihitung Rust. \
             Jangan menghitung uang, susut, atau shelf-life sendiri. Balas JSON \
             {\"action\":\"rank_candidates\",\"hub_code\":\"...\",\"rationale\":\"...\"}."
        }
        ArbitrageMode::InTransitRescue => {
            "Mode 2 IN_TRANSIT_RESCUE. Pilih opsi salvage dari hasil simulate_options Rust. \
             Jangan mengarang angka. Balas JSON \
             {\"action\":\"choose_option\",\"rationale\":\"...\"}."
        }
    }
}

pub fn parse_plan(raw: &str) -> Result<PlanProposal, String> {
    let proposal: PlanProposal =
        serde_json::from_str(raw).map_err(|e| format!("plan JSON tidak valid: {e}"))?;
    if proposal.action.trim().is_empty() {
        return Err("plan.action kosong".into());
    }
    Ok(proposal)
}

/// Deterministic resilience path: try the LLM up to three times, then hand the
/// decision to the rule-based fallback. A dead LLM must never fail the run when
/// the Rust ranker already has a feasible candidate.
pub fn plan_with_fallback(
    llm: Option<&dyn PlannerLlm>,
    mode: ArbitrageMode,
    fallback: impl FnOnce() -> Option<PlanProposal>,
) -> Result<PlannerOutcome, String> {
    let mut last_error = None;

    if let Some(llm) = llm {
        let prompt = prompt_for(mode);
        for attempt in 1..=MAX_ATTEMPTS {
            match llm.complete(prompt) {
                Ok(raw) => match parse_plan(&raw) {
                    Ok(proposal) => {
                        return Ok(PlannerOutcome {
                            proposal,
                            source: PlanSource::Llm,
                            attempts: attempt,
                            last_error: None,
                        })
                    }
                    Err(err) => last_error = Some(err),
                },
                Err(err) => last_error = Some(format!("LLM error: {err}")),
            }
        }
    }

    match fallback() {
        Some(proposal) => Ok(PlannerOutcome {
            proposal,
            source: PlanSource::Fallback,
            attempts: if llm.is_some() { MAX_ATTEMPTS } else { 0 },
            last_error,
        }),
        None => Err(format!(
            "LLM gagal dan fallback tidak menemukan kandidat: {}",
            last_error.unwrap_or_else(|| "tanpa error LLM".into())
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Mock {
        replies: Vec<Result<String, String>>,
        calls: Cell<usize>,
    }

    impl Mock {
        fn new(replies: Vec<Result<String, String>>) -> Self {
            Self {
                replies,
                calls: Cell::new(0),
            }
        }
    }

    impl PlannerLlm for Mock {
        fn complete(&self, _prompt: &str) -> Result<String, String> {
            let i = self.calls.get();
            self.calls.set(i + 1);
            self.replies
                .get(i)
                .cloned()
                .unwrap_or_else(|| Err("habis".into()))
        }
    }

    fn fallback() -> Option<PlanProposal> {
        Some(PlanProposal {
            action: "rank_candidates".into(),
            hub_code: Some("SUB".into()),
            rationale: Some("fallback deterministik".into()),
        })
    }

    #[test]
    fn parses_valid_plan() {
        let p = parse_plan(r#"{"action":"rank_candidates","hub_code":"SUB"}"#).unwrap();
        assert_eq!(p.hub_code.as_deref(), Some("SUB"));
        assert!(parse_plan("{}").is_err());
        assert!(parse_plan("bukan json").is_err());
    }

    #[test]
    fn retries_twice_then_uses_valid_reply() {
        let mock = Mock::new(vec![
            Err("timeout".into()),
            Ok("rusak".into()),
            Ok(r#"{"action":"rank_candidates","hub_code":"MKS"}"#.into()),
        ]);
        let out = plan_with_fallback(Some(&mock), ArbitrageMode::PreDispatch, fallback).unwrap();
        assert_eq!(out.source, PlanSource::Llm);
        assert_eq!(out.attempts, 3);
        assert_eq!(out.proposal.hub_code.as_deref(), Some("MKS"));
    }

    #[test]
    fn dead_llm_still_finishes_via_fallback() {
        let mock = Mock::new(vec![
            Err("down".into()),
            Err("down".into()),
            Err("down".into()),
        ]);
        let out = plan_with_fallback(Some(&mock), ArbitrageMode::PreDispatch, fallback).unwrap();
        assert_eq!(out.source, PlanSource::Fallback);
        assert_eq!(out.attempts, MAX_ATTEMPTS);
        assert_eq!(out.proposal.hub_code.as_deref(), Some("SUB"));
        assert!(out.last_error.unwrap().contains("down"));
        assert_eq!(mock.calls.get(), 3);
    }

    #[test]
    fn no_llm_and_no_fallback_is_an_error() {
        let err = plan_with_fallback(None, ArbitrageMode::PreDispatch, || None).unwrap_err();
        assert!(err.contains("fallback tidak menemukan kandidat"));
    }

    #[test]
    fn prompts_are_mode_specific() {
        assert!(prompt_for(ArbitrageMode::PreDispatch).contains("Mode 1"));
        assert!(prompt_for(ArbitrageMode::InTransitRescue).contains("Mode 2"));
    }
}
