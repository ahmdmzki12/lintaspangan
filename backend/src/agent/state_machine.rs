use serde::{Deserialize, Serialize};

/// Which agent mode owns the run. Set once when the run is created; never mutated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "arbitrage_mode", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ArbitrageMode {
    PreDispatch,
    InTransitRescue,
}

/// Lifecycle of one agent run, shared by both modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "agent_state", rename_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgentState {
    Idle,
    Monitoring,
    Decomposing,
    ToolCalling,
    PolicyCheck,
    AwaitingHumanApproval,
    ExecutingAction,
    Settled,
    Rejected,
    Expired,
    Failed,
}

impl AgentState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Settled | Self::Rejected | Self::Expired | Self::Failed
        )
    }

    /// Exactly PRD §4.3. A failed run may come from any state; everything else is listed.
    pub fn can_transition(self, to: AgentState, mode: ArbitrageMode) -> bool {
        use AgentState::*;
        use ArbitrageMode::*;
        match (mode, self, to) {
            // Entry points per mode.
            (PreDispatch, Idle, Decomposing) => true,
            (InTransitRescue, Idle, Monitoring) => true,
            (InTransitRescue, Monitoring, Idle) => true,
            (InTransitRescue, Monitoring, Decomposing) => true,
            // Shared loop.
            (_, Decomposing, ToolCalling)
            | (_, ToolCalling, ToolCalling)
            | (_, ToolCalling, Decomposing)
            | (_, ToolCalling, PolicyCheck)
            | (_, PolicyCheck, ToolCalling)
            | (_, PolicyCheck, AwaitingHumanApproval)
            | (_, AwaitingHumanApproval, ExecutingAction)
            | (_, AwaitingHumanApproval, ToolCalling)
            | (_, AwaitingHumanApproval, Rejected)
            | (_, AwaitingHumanApproval, Expired)
            | (_, ExecutingAction, Settled) => true,
            (_, _, Failed) => true,
            _ => false,
        }
    }

    /// Mode guard from PRD §4.3 rule 4: Mode 1 never calls weather tools;
    /// Mode 2 may read prices only for SPOT_SALE comparison.
    pub fn allows_tool(self, mode: ArbitrageMode, tool: &str) -> bool {
        match (mode, tool) {
            (ArbitrageMode::PreDispatch, "get_marine_weather" | "get_bmkg_warning") => false,
            (ArbitrageMode::InTransitRescue, "fetch_regional_commodity_prices") => {
                self == AgentState::PolicyCheck || self == AgentState::ToolCalling
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AgentState::*;
    use super::ArbitrageMode::*;

    #[test]
    fn pre_dispatch_cannot_start_monitoring() {
        assert!(!Idle.can_transition(Monitoring, PreDispatch));
        assert!(Idle.can_transition(Decomposing, PreDispatch));
    }

    #[test]
    fn in_transit_can_idle_out_or_escalate() {
        assert!(Idle.can_transition(Monitoring, InTransitRescue));
        assert!(Monitoring.can_transition(Idle, InTransitRescue));
        assert!(Monitoring.can_transition(Decomposing, InTransitRescue));
        assert!(!Monitoring.can_transition(ExecutingAction, InTransitRescue));
    }

    #[test]
    fn approval_gate_is_the_only_way_to_execute() {
        assert!(AwaitingHumanApproval.can_transition(ExecutingAction, PreDispatch));
        assert!(AwaitingHumanApproval.can_transition(ExecutingAction, InTransitRescue));
        assert!(!PolicyCheck.can_transition(ExecutingAction, PreDispatch));
        assert!(!ToolCalling.can_transition(ExecutingAction, InTransitRescue));
        assert!(!Decomposing.can_transition(ExecutingAction, PreDispatch));
    }

    #[test]
    fn adjust_returns_to_tool_loop_and_reject_is_terminal() {
        assert!(AwaitingHumanApproval.can_transition(ToolCalling, PreDispatch));
        assert!(AwaitingHumanApproval.can_transition(Rejected, PreDispatch));
        assert!(Rejected.can_transition(Failed, PreDispatch));
        assert!(!Rejected.can_transition(ToolCalling, PreDispatch));
        assert!(Rejected.is_terminal());
    }

    #[test]
    fn settle_requires_executing_action() {
        assert!(ExecutingAction.can_transition(Settled, PreDispatch));
        assert!(!AwaitingHumanApproval.can_transition(Settled, PreDispatch));
        assert!(!Settled.can_transition(Decomposing, PreDispatch));
    }

    #[test]
    fn failure_is_always_reachable_and_terminal() {
        for state in [
            Idle,
            Monitoring,
            Decomposing,
            ToolCalling,
            PolicyCheck,
            AwaitingHumanApproval,
            ExecutingAction,
        ] {
            assert!(state.can_transition(Failed, PreDispatch));
        }
        assert!(Failed.is_terminal());
        assert!(!Failed.can_transition(Decomposing, PreDispatch));
    }

    #[test]
    fn tool_mode_guards_hold() {
        assert!(!ToolCalling.allows_tool(PreDispatch, "get_marine_weather"));
        assert!(ToolCalling.allows_tool(InTransitRescue, "get_marine_weather"));
        assert!(ToolCalling.allows_tool(InTransitRescue, "fetch_regional_commodity_prices"));
        assert!(
            !AwaitingHumanApproval.allows_tool(InTransitRescue, "fetch_regional_commodity_prices")
        );
        assert!(PolicyCheck.allows_tool(InTransitRescue, "fetch_regional_commodity_prices"));
        assert!(ToolCalling.allows_tool(PreDispatch, "calculate_net_arbitrage_margin"));
    }
}
