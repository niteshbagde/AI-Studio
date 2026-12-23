use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use hub_agents::{run, Budget, Completion, Message, ModelClient, ModelFailure, Role, StopReason};
use hub_core::CancellationToken;

/// Replies from a script, then repeats "work".
struct Mock(Mutex<VecDeque<&'static str>>);

impl Mock {
    fn new(replies: &[&'static str]) -> Self {
        Mock(Mutex::new(replies.iter().copied().collect()))
    }
}

#[async_trait]
impl ModelClient for Mock {
    async fn complete(&self, _: Role, _: &[Message], _: u64) -> Result<Completion, ModelFailure> {
        let text = self.0.lock().unwrap().pop_front().unwrap_or("work");
        if text == "FAIL" {
            return Err(ModelFailure("boom".into()));
        }
        Ok(Completion { text: text.into(), tokens: 10 })
    }
}

async fn go(replies: &[&'static str], budget: Budget) -> hub_agents::RunOutcome {
    run(&Mock::new(replies), "task", budget, &CancellationToken::new()).await
}

#[tokio::test]
async fn consults_helper_revises_and_completes() {
    let replies = ["plan", "CONSULT: summarize", "summary", "draft", "fix it", "draft 2", "APPROVE", "done"];
    let out = go(&replies, Budget::default()).await;
    use Role::*;
    let roles: Vec<_> = out.transcript.iter().filter_map(|m| m.role).collect();
    assert_eq!(roles, [Planner, Executor, LocalHelper, Executor, Critic, Executor, Critic, HeadChef]);
    assert_eq!((out.stop, out.turns, out.tokens), (StopReason::Completed, 8, 80));
}

#[tokio::test]
async fn budgets_stop_the_run() {
    let base = Budget { max_turns: 50, max_tokens: 10_000, max_loop: 50 };
    let out = go(&[], Budget { max_turns: 4, ..base }).await;
    assert_eq!((out.stop, out.turns), (StopReason::MaxTurns, 4));
    let out = go(&[], Budget { max_tokens: 25, ..base }).await;
    assert_eq!((out.stop, out.turns), (StopReason::MaxTokens, 3));
    // planner, executor, critic, executor, critic: the second rejection is over the cap.
    let out = go(&[], Budget { max_loop: 1, ..base }).await;
    assert_eq!((out.stop, out.turns), (StopReason::MaxLoop, 5));
}

#[tokio::test]
async fn disapproval_is_not_approval() {
    let out = go(&["plan", "draft", "APPROVAL denied"], Budget { max_loop: 0, ..Budget::default() }).await;
    assert_eq!(out.stop, StopReason::MaxLoop);
}

#[tokio::test]
async fn model_error_and_cancel_are_reported() {
    let out = go(&["plan", "FAIL"], Budget::default()).await;
    assert_eq!(out.stop, StopReason::ModelError);
    assert!(out.error.unwrap().contains("boom"));
    assert_eq!(out.transcript.len(), 2);

    let cancel = CancellationToken::new();
    cancel.cancel();
    let out = run(&Mock::new(&[]), "task", Budget::default(), &cancel).await;
    assert_eq!((out.stop, out.turns), (StopReason::Cancelled, 0));
}
