use serde_json::Value;

use crate::agent::state_machine::ArbitrageMode;

pub const MAX_TOOL_ATTEMPTS: u8 = 3;

#[derive(Debug, Clone)]
pub struct ToolRequest {
    pub name: String,
    pub args: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchError {
    pub code: &'static str,
    pub message: String,
    pub attempts: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedCall {
    pub args: Value,
    pub attempts: u8,
}

const MODE1: &[&str] = &[
    "fetch_regional_commodity_prices",
    "get_distance_matrix",
    "calculate_net_arbitrage_margin",
    "rank_wholesale_buyers",
    "draft_contract",
    "create_payment_link",
    "lock_shipment",
    "send_whatsapp_summary",
];

const MODE2: &[&str] = &[
    "get_marine_weather",
    "get_bmkg_warning",
    "compute_shelf_life",
    "get_alternative_route",
    "find_spot_buyers",
    "simulate_options",
    "draft_contract",
    "create_payment_link",
    "update_route_and_recontract",
    "send_whatsapp_summary",
];

pub fn allowed_in(mode: ArbitrageMode, name: &str) -> bool {
    match mode {
        ArbitrageMode::PreDispatch => MODE1.contains(&name),
        ArbitrageMode::InTransitRescue => MODE2.contains(&name),
    }
}

/// Validate LLM arguments before any side effect. Errors are structured so the
/// planner can retry with feedback (max two retries) and the UI can log them.
pub fn validate(mode: ArbitrageMode, req: &ToolRequest) -> Result<(), (&'static str, String)> {
    if !MODE1.contains(&req.name.as_str()) && !MODE2.contains(&req.name.as_str()) {
        return Err(("UNKNOWN_TOOL", format!("tool tidak dikenal: {}", req.name)));
    }
    if !allowed_in(mode, &req.name) {
        return Err((
            "TOOL_NOT_ALLOWED_IN_MODE",
            format!("{} tidak boleh dipanggil pada mode {:?}", req.name, mode),
        ));
    }
    if !req.args.is_object() {
        return Err(("INVALID_ARGS", "argumen harus berupa objek JSON".into()));
    }
    let args = &req.args;

    match req.name.as_str() {
        "fetch_regional_commodity_prices" => {
            require_u64(args, "commodity_id", 1, u64::MAX)?;
            require_codes(args, "hub_codes", 1, 12)?;
        }
        "get_distance_matrix" => {
            require_str(args, "origin_hub_code")?;
            require_codes(args, "dest_hub_codes", 1, 12)?;
            let vehicle = require_str(args, "vehicle")?;
            if ![
                "auto",
                "reefer_truck",
                "pickup_box",
                "reefer_ship",
                "multimodal",
            ]
            .contains(&vehicle.as_str())
            {
                return Err(("INVALID_ARGS", "vehicle tidak dikenal".into()));
            }
        }
        "rank_wholesale_buyers" => {
            require_str(args, "allocation_id")?;
            require_codes(args, "hub_codes", 1, 12)?;
            if args.get("per_hub_limit").is_some() {
                require_u64(args, "per_hub_limit", 1, 8)?;
            }
        }
        "lock_shipment" => {
            require_str(args, "approval_id")?;
            require_str(args, "candidate_id")?;
        }
        "create_payment_link" => {
            require_str(args, "approval_id")?;
            require_str(args, "subject_id")?;
            require_u64(args, "amount_idr", 1, u64::MAX)?;
        }
        _ => {}
    }
    Ok(())
}

/// Validated dispatch with the PRD retry budget. The executor is only called
/// with arguments that passed validation; repeated failures surface structured.
pub fn dispatch<F>(
    mode: ArbitrageMode,
    req: &ToolRequest,
    mut execute: F,
) -> Result<ValidatedCall, DispatchError>
where
    F: FnMut(&Value) -> Result<(), String>,
{
    let mut last = String::new();
    for attempt in 1..=MAX_TOOL_ATTEMPTS {
        match validate(mode, req) {
            Ok(()) => match execute(&req.args) {
                Ok(()) => {
                    return Ok(ValidatedCall {
                        args: req.args.clone(),
                        attempts: attempt,
                    })
                }
                Err(err) => last = format!("eksekusi gagal: {err}"),
            },
            Err((code, message)) => {
                return Err(DispatchError {
                    code,
                    message,
                    attempts: attempt,
                })
            }
        }
    }
    Err(DispatchError {
        code: "TOOL_EXECUTION_FAILED",
        message: last,
        attempts: MAX_TOOL_ATTEMPTS,
    })
}

fn require_str(args: &Value, key: &str) -> Result<String, (&'static str, String)> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| ("INVALID_ARGS", format!("{key} wajib berupa teks")))
}

fn require_u64(args: &Value, key: &str, min: u64, max: u64) -> Result<u64, (&'static str, String)> {
    let n = args
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| ("INVALID_ARGS", format!("{key} wajib berupa integer")))?;
    if n < min || n > max {
        return Err((
            "INVALID_ARGS",
            format!("{key} harus di antara {min} dan {max}"),
        ));
    }
    Ok(n)
}

fn require_codes(
    args: &Value,
    key: &str,
    min: usize,
    max: usize,
) -> Result<(), (&'static str, String)> {
    let arr = args
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| ("INVALID_ARGS", format!("{key} wajib berupa array")))?;
    if arr.len() < min || arr.len() > max {
        return Err((
            "INVALID_ARGS",
            format!("{key} harus berisi {min}–{max} kode"),
        ));
    }
    for item in arr {
        let code = item
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 8)
            .ok_or_else(|| ("INVALID_ARGS", format!("{key} berisi kode tidak valid")))?;
        if !code.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(("INVALID_ARGS", format!("{key} berisi kode tidak valid")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn req(name: &str, args: Value) -> ToolRequest {
        ToolRequest {
            name: name.into(),
            args,
        }
    }

    #[test]
    fn accepts_valid_mode1_tool() {
        let r = req(
            "rank_wholesale_buyers",
            json!({"allocation_id":"a-1","hub_codes":["SUB","MKS"],"per_hub_limit":3}),
        );
        assert!(validate(ArbitrageMode::PreDispatch, &r).is_ok());
    }

    #[test]
    fn rejects_unknown_tool_and_wrong_mode() {
        let unknown = req("drop_tables", json!({}));
        assert_eq!(
            validate(ArbitrageMode::PreDispatch, &unknown)
                .unwrap_err()
                .0,
            "UNKNOWN_TOOL"
        );

        let weather = req("get_marine_weather", json!({}));
        assert_eq!(
            validate(ArbitrageMode::PreDispatch, &weather)
                .unwrap_err()
                .0,
            "TOOL_NOT_ALLOWED_IN_MODE"
        );
        assert!(validate(ArbitrageMode::InTransitRescue, &weather).is_ok());
    }

    #[test]
    fn rejects_bad_ranges_and_codes() {
        let bad_limit = req(
            "rank_wholesale_buyers",
            json!({"allocation_id":"a-1","hub_codes":["SUB"],"per_hub_limit":9}),
        );
        assert_eq!(
            validate(ArbitrageMode::PreDispatch, &bad_limit)
                .unwrap_err()
                .0,
            "INVALID_ARGS"
        );

        let bad_code = req(
            "fetch_regional_commodity_prices",
            json!({"commodity_id":1,"hub_codes":["SURABAYA-X"]}),
        );
        assert!(validate(ArbitrageMode::PreDispatch, &bad_code).is_err());
    }

    #[test]
    fn execution_retries_twice_then_succeeds() {
        let r = req(
            "fetch_regional_commodity_prices",
            json!({"commodity_id":1,"hub_codes":["SUB"]}),
        );
        let mut calls = 0;
        let out = dispatch(ArbitrageMode::PreDispatch, &r, |_| {
            calls += 1;
            if calls < 3 {
                Err("timeout".into())
            } else {
                Ok(())
            }
        })
        .unwrap();
        assert_eq!(out.attempts, 3);
        assert_eq!(calls, 3);
    }

    #[test]
    fn invalid_args_do_not_execute() {
        let r = req("get_distance_matrix", json!({"origin_hub_code":"SUB"}));
        let mut called = false;
        let err = dispatch(ArbitrageMode::PreDispatch, &r, |_| {
            called = true;
            Ok(())
        })
        .unwrap_err();
        assert_eq!(err.code, "INVALID_ARGS");
        assert!(!called);
    }
}
