use async_trait::async_trait;
use hub_core::CancellationToken;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    HeadChef,
    Planner,
    Executor,
    LocalHelper,
    Critic,
}

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    /// `None` for the user's task.
    pub role: Option<Role>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Completion {
    pub text: String,
    /// Tokens used by this call, prompt and reply together.
    pub tokens: u64,
}

#[derive(Debug, thiserror::Error)]
#[error("model call failed: {0}")]
pub struct ModelFailure(pub String);

#[async_trait]
pub trait ModelClient: Send + Sync {
    async fn complete(
        &self,
        role: Role,
        history: &[Message],
        tokens_left: u64,
    ) -> Result<Completion, ModelFailure>;
}

#[derive(Debug, Clone, Copy)]
pub struct Budget {
    /// Model calls per run.
    pub max_turns: u32,
    /// Checked before each call, so the last call may overshoot.
    pub max_tokens: u64,
    /// Critic revisions plus helper consults.
    pub max_loop: u32,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            max_turns: 12,
            max_tokens: 32_000,
            max_loop: 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Completed,
    MaxTurns,
    MaxTokens,
    MaxLoop,
    Cancelled,
    ModelError,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunOutcome {
    pub stop: StopReason,
    pub transcript: Vec<Message>,
    pub turns: u32,
    pub tokens: u64,
    pub error: Option<String>,
}

/// Planner -> executor -> critic, repeated until the critic approves,
/// then the head chef signs off. An executor reply starting with `CONSULT:`
/// goes to the local helper first.
pub async fn run(
    client: &dyn ModelClient,
    task: &str,
    budget: Budget,
    cancel: &CancellationToken,
) -> RunOutcome {
    let mut out = RunOutcome {
        stop: StopReason::Completed,
        transcript: vec![Message {
            role: None,
            text: task.into(),
        }],
        turns: 0,
        tokens: 0,
        error: None,
    };
    let mut next = Role::Planner;
    let mut loops = 0;

    out.stop = loop {
        if cancel.is_cancelled() {
            break StopReason::Cancelled;
        }
        if out.turns >= budget.max_turns {
            break StopReason::MaxTurns;
        }
        if out.tokens >= budget.max_tokens {
            break StopReason::MaxTokens;
        }
        let left = budget.max_tokens - out.tokens;
        let reply = tokio::select! {
            biased;
            _ = cancel.cancelled() => break StopReason::Cancelled,
            reply = client.complete(next, &out.transcript, left) => reply,
        };
        out.turns += 1;
        let reply = match reply {
            Ok(reply) => reply,
            Err(e) => {
                out.error = Some(e.to_string());
                break StopReason::ModelError;
            }
        };
        out.tokens = out.tokens.saturating_add(reply.tokens);
        let text = reply.text.trim();
        let consult = next == Role::Executor && text.starts_with("CONSULT:");
        let approved = next == Role::Critic
            && text
                .split(|c: char| !c.is_ascii_alphabetic())
                .next()
                .is_some_and(|w| w == "APPROVE" || w == "APPROVED");
        let finished = next == Role::HeadChef;
        out.transcript.push(Message {
            role: Some(next),
            text: reply.text,
        });
        if finished {
            break StopReason::Completed;
        }
        if consult || (next == Role::Critic && !approved) {
            if loops >= budget.max_loop {
                break StopReason::MaxLoop;
            }
            loops += 1;
        }
        next = match next {
            Role::Planner | Role::LocalHelper => Role::Executor,
            Role::Executor if consult => Role::LocalHelper,
            Role::Executor => Role::Critic,
            Role::Critic if approved => Role::HeadChef,
            Role::Critic => Role::Executor,
            Role::HeadChef => unreachable!("handled above"),
        };
    };
    out
}
