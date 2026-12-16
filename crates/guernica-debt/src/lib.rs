//! # guernica-debt: the quantum debt engine
//!
//! This crate answers the question no existing tool answers automatically:
//!
//! > **"How much damage does a Q-Day do to this exact codebase, in what order,
//! > and by when?"**
//!
//! Existing harvest-now-decrypt-later (HNDL) tools are questionnaires: a human
//! types in how long each data type must stay secret. This crate *reads it out
//! of the code* (retention configs, TTLs, log/backup policies, ciphertext
//! persistence) and scores each asset with **Mosca's inequality**:
//!
//! ```text
//!   X + Y > Z   →   exposed
//!
//!   X = years the data must stay confidential (inferred, with confidence)
//!   Y = years to complete migration (org input)
//!   Z = years until a CRQC exists (scenario input)
//! ```
//!
//! ## Honesty rules (from AGENTS.md §3)
//!
//! - Every inference carries a `confidence` and `evidence` (what file/line
//!   justified it). **Unknown is a valid answer; fabricated certainty is not.**
//! - Inference failures degrade to `Confidence::Unknown`, never to a guess.

// Tests may unwrap freely; production paths may not (AGENTS.md §2).
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod inference;
pub mod mosca;
pub mod pipeline;
pub mod score;

pub use mosca::{MoscaInputs, MoscaVerdict};
pub use pipeline::{join, report_for_repo, DebtScenario};
pub use score::{DebtReport, QuantumDebt};
