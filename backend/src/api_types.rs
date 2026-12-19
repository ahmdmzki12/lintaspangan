use ts_rs::TS;

/// Minimal wire shapes exported to TypeScript by `cargo test` (W3-22).
/// Decimal fields are strings on the wire, so the generated types are strings.
#[derive(TS)]
#[ts(export, export_to = "../../frontend/src/types/generated/")]
#[ts(rename_all = "snake_case")]
pub struct ApprovalOutcomeTs {
    pub approval_id: String,
    pub run_id: String,
    pub status: String,
    pub shipment_id: Option<String>,
    pub contract_id: Option<String>,
    pub order_id: Option<String>,
    pub redirect_url: Option<String>,
    pub simulated_payment: bool,
    pub notification_id: Option<String>,
}

#[derive(TS)]
#[ts(export, export_to = "../../frontend/src/types/generated/")]
#[ts(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ShipmentStatusTs {
    Planned,
    InTransit,
    AtRisk,
    Diverted,
    Delivered,
    Salvaged,
    Lost,
}

#[derive(TS)]
#[ts(export, export_to = "../../frontend/src/types/generated/")]
#[ts(rename_all = "snake_case")]
pub struct ShipmentSummaryTs {
    pub id: String,
    pub ref_code: String,
    pub commodity: String,
    pub origin_city: String,
    pub dest_city: String,
    pub qty_kg: String,
    pub status: ShipmentStatusTs,
    pub risk_score: String,
    pub remaining_shelf_h: Option<String>,
    pub eta: String,
}
