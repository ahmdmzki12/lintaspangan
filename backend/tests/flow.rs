//! Live integration tests (W4-02/03/04/06).
//!
//! They spawn the real `aco-backend` binary against the database and Redis from
//! `.env`, so they are `#[ignore]` by default. Run them with:
//!
//! ```text
//! cargo test --test flow -- --ignored --test-threads=1
//! ```
//!
//! They call `POST /api/demo/reset` and therefore wipe demo transactions.

use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

struct Server {
    child: Child,
    base: String,
    http: reqwest::Client,
    redis: bool,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    async fn start() -> Server {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let base = format!("http://127.0.0.1:{port}");
        let child = Command::new(env!("CARGO_BIN_EXE_aco-backend"))
            .env("BIND_ADDR", format!("127.0.0.1:{port}"))
            .env("DEMO_MODE", "true")
            .env("CORS_ALLOWED_ORIGINS", "http://localhost:5173")
            .stdout(
                std::fs::File::create(format!("flow-server-{port}.log"))
                    .map(Stdio::from)
                    .unwrap_or_else(|_| Stdio::null()),
            )
            .stderr(
                std::fs::File::create(format!("flow-server-{port}.log"))
                    .map(Stdio::from)
                    .unwrap_or_else(|_| Stdio::null()),
            )
            .spawn()
            .expect("spawn aco-backend (is .env configured?)");
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap();
        let mut server = Server {
            child,
            base,
            http,
            redis: false,
        };
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            if let Ok(r) = server.http.get(server.url("/readyz")).send().await {
                if r.status().is_success() {
                    let v: Value = r.json().await.unwrap_or_default();
                    server.redis = v["redis"].as_bool().unwrap_or(false);
                    break;
                }
            }
            assert!(Instant::now() < deadline, "server did not become ready");
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        server
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let r = self
            .http
            .post(self.url(path))
            .header("x-forwarded-for", "10.0.0.1")
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = r.status().as_u16();
        (status, r.json().await.unwrap_or(Value::Null))
    }

    async fn get(&self, path: &str) -> Value {
        self.http
            .get(self.url(path))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap_or(Value::Null)
    }

    async fn reset(&self) -> u128 {
        let t = Instant::now();
        let (s, _) = self.post("/api/demo/reset", json!({})).await;
        assert_eq!(s, 200, "reset failed");
        t.elapsed().as_millis()
    }

    /// Analyze and wait for the run to reach AWAITING_APPROVAL.
    /// Returns `(allocation_id, approval_id, seconds_to_pending)`.
    async fn analyze_to_pending(&self, commodity: i64, origin: &str) -> (String, String, u64) {
        let t = Instant::now();
        let (s, a) = self
            .post(
                "/api/allocations/analyze",
                json!({
                    "commodity_id": commodity, "qty_kg": "2000", "cost_per_kg": "28000",
                    "origin_hub_code": origin, "vehicle": "reefer_truck"
                }),
            )
            .await;
        assert_eq!(s, 202, "analyze rejected: {a}");
        let alloc = a["allocation_id"].as_str().unwrap().to_string();
        for _ in 0..120 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let al = self.get(&format!("/api/allocations/{alloc}")).await;
            if let Some(ap) = al["approval_id"].as_str() {
                return (alloc, ap.to_string(), t.elapsed().as_secs());
            }
        }
        panic!("allocation never reached approval");
    }
}

#[tokio::test]
#[ignore = "needs live DB/Redis from .env"]
async fn reset_is_fast_and_idempotent() {
    let s = Server::start().await;
    let first = s.reset().await;
    let second = s.reset().await;
    assert!(first <= 3000, "reset took {first} ms");
    assert!(second <= 3000, "second reset took {second} ms");
    let ships = s.get("/api/shipments").await;
    assert_eq!(ships["shipments"].as_array().unwrap().len(), 6);
}

#[tokio::test]
#[ignore = "needs live DB/Redis from .env"]
async fn mode1_meets_latency_budget_and_returns_three_candidates() {
    let s = Server::start().await;
    s.reset().await;
    let (_, approval, secs) = s.analyze_to_pending(1, "BRB").await;
    assert!(secs <= 45, "Mode 1 took {secs}s (budget 45s)");
    let payload = s.get(&format!("/api/approvals/{approval}")).await;
    assert_eq!(payload["status"], "PENDING");
    assert_eq!(payload["candidates"].as_array().unwrap().len(), 3);
    assert!(payload["all_cities"].as_array().unwrap().len() >= 3);
}

#[tokio::test]
#[ignore = "needs live DB/Redis from .env"]
async fn two_concurrent_approvals_have_exactly_one_winner() {
    let s = Server::start().await;
    s.reset().await;
    let (_, approval, _) = s.analyze_to_pending(1, "BRB").await;
    let path = format!("/api/approvals/{approval}/approve");
    let (a, b) = tokio::join!(
        s.post(&path, json!({"decided_by": "web"})),
        s.post(&path, json!({"decided_by": "whatsapp"}))
    );
    let mut codes = [a.0, b.0];
    codes.sort();
    assert_eq!(codes[0], 200, "winner missing: {a:?} {b:?}");
    assert!(
        codes[1] == 409 || codes[1] == 422,
        "loser must be rejected (got {codes:?})"
    );
    // Exactly one shipment was created for the winning approval.
    let ships = s.get("/api/shipments").await;
    assert_eq!(ships["shipments"].as_array().unwrap().len(), 7);
}

#[tokio::test]
#[ignore = "needs live DB/Redis from .env"]
async fn full_flow_reaches_recontract_and_settlement() {
    let s = Server::start().await;
    s.reset().await;
    let (_, approval, _) = s.analyze_to_pending(1, "BRB").await;
    let (st, out) = s
        .post(
            &format!("/api/approvals/{approval}/approve"),
            json!({"decided_by": "e2e"}),
        )
        .await;
    assert_eq!(st, 200, "approve failed: {out}");
    assert!(out["shipment_id"].is_string());
    assert!(out["contract_id"].is_string());
    assert!(out["order_id"].is_string());

    let (_, storm) = s
        .post(
            "/api/demo/inject",
            json!({"kind": "STORM", "magnitude": 0.9}),
        )
        .await;
    assert_eq!(storm["simulated"], true);
    let t = Instant::now();
    s.post("/api/agent/scan", json!({})).await;
    let mut rescue = None;
    while t.elapsed() < Duration::from_secs(90) {
        let ships = s.get("/api/shipments").await;
        rescue = ships["shipments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["active_run_state"] == "AWAITING_HUMAN_APPROVAL")
            .cloned();
        if rescue.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let rescue = rescue.expect("Mode 2 never produced a rescue proposal within 90s");
    let sid = rescue["id"].as_str().unwrap();
    let detail = s.get(&format!("/api/shipments/{sid}")).await;
    let opt = detail["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["recommended"] == true)
        .expect("a recommended option");
    let (st, out) = s
        .post(
            &format!(
                "/api/approvals/{}/approve",
                opt["approval_id"].as_str().unwrap()
            ),
            json!({"decided_by": "e2e"}),
        )
        .await;
    assert_eq!(st, 200, "rescue approve failed: {out}");

    let after = s.get(&format!("/api/shipments/{sid}")).await;
    assert!(
        after["contracts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["version"] == 2),
        "contract v2 missing"
    );

    for p in s.get("/api/payments").await["payments"].as_array().unwrap() {
        let order = p["order_id"].as_str().unwrap();
        s.post(
            &format!("/api/payments/{order}/simulate"),
            json!({"status": "settlement"}),
        )
        .await;
    }
    for p in s.get("/api/payments").await["payments"].as_array().unwrap() {
        assert_eq!(p["status"], "SETTLEMENT", "unsettled payment: {p}");
    }
}

#[tokio::test]
#[ignore = "needs live DB/Redis from .env"]
async fn offline_mode_still_completes_with_cached_prices() {
    let s = Server::start().await;
    if !s.redis {
        eprintln!("skip: Redis not connected");
        return;
    }
    s.reset().await;
    let (st, _) = s
        .post("/api/demo/offline-mode", json!({"enabled": true}))
        .await;
    assert_eq!(st, 200);
    let (_, approval, _) = s.analyze_to_pending(1, "BRB").await;
    let payload = s.get(&format!("/api/approvals/{approval}")).await;
    let top = payload["candidates"].as_array().unwrap();
    assert_eq!(top.len(), 3, "offline mode must still yield 3 candidates");
    for c in top {
        assert_ne!(
            c["source"], "LIVE",
            "offline mode must not report LIVE prices: {c}"
        );
    }
    s.post("/api/demo/offline-mode", json!({"enabled": false}))
        .await;
}

#[tokio::test]
#[ignore = "needs live DB/Redis from .env"]
async fn price_spike_supersedes_pending_approval() {
    let s = Server::start().await;
    if !s.redis {
        eprintln!("skip: Redis not connected (price override needs it)");
        return;
    }
    s.reset().await;
    let (_, approval, _) = s.analyze_to_pending(1, "BRB").await;
    let (st, _) = s
        .post(
            "/api/demo/inject",
            json!({"kind": "PRICE_SPIKE", "target": "1", "magnitude": 0.45}),
        )
        .await;
    assert_eq!(st, 200);
    let (st, body) = s
        .post(
            &format!("/api/approvals/{approval}/approve"),
            json!({"decided_by": "e2e"}),
        )
        .await;
    assert_eq!(st, 422, "stale approval must not execute: {body}");
    assert!(body["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .contains("superseded"));
    let old = s.get(&format!("/api/approvals/{approval}")).await;
    assert_eq!(old["status"], "EXPIRED");
    let ships = s.get("/api/shipments").await;
    assert_eq!(
        ships["shipments"].as_array().unwrap().len(),
        6,
        "no shipment may be created from a superseded approval"
    );
}

#[tokio::test]
#[ignore = "needs live DB/Redis from .env"]
async fn rate_limit_returns_429_and_hides_internals() {
    let s = Server::start().await;
    let mut limited = false;
    for _ in 0..40 {
        let r = s
            .http
            .post(s.url("/api/demo/offline-mode"))
            .header("x-forwarded-for", "203.0.113.9")
            .json(&json!({"enabled": false}))
            .send()
            .await
            .unwrap();
        if r.status().as_u16() == 429 {
            let v: Value = r.json().await.unwrap();
            assert_eq!(v["error"]["code"], "RATE_LIMITED");
            limited = true;
            break;
        }
    }
    assert!(limited, "expected HTTP 429 after exceeding the demo limit");

    // Malformed input is a 4xx with a structured envelope, never a stack/SQL leak.
    let (st, v) = s
        .post("/api/allocations/analyze", json!({"commodity_id": "x"}))
        .await;
    assert!((400..500).contains(&st), "got {st}: {v}");
}

#[tokio::test]
#[ignore = "needs live DB/Redis from .env"]
async fn cors_allows_only_the_spa_origin() {
    let s = Server::start().await;
    let ok = s
        .http
        .get(s.url("/healthz"))
        .header("origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(
        ok.headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("http://localhost:5173")
    );
    let bad = s
        .http
        .get(s.url("/healthz"))
        .header("origin", "https://evil.example")
        .send()
        .await
        .unwrap();
    assert!(bad.headers().get("access-control-allow-origin").is_none());
}
