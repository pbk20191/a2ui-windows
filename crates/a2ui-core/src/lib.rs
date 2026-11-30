//! UI-independent A2UI v1.0 renderer core: protocol parsing, surface state, data model,
//! data binding, and basic-catalog functions. The WinUI layer (`a2ui-winui`) builds controls
//! from this state.

pub mod agent;
pub mod document;
pub mod eval;
pub mod functions;
pub mod markdown;
pub mod pointer;
pub mod protocol;
pub mod regex_subset;
pub mod schema;

pub use document::{ActionEffect, Change, Document, Outcome, Surface};
pub use eval::Scope;
pub use protocol::{Component, ServerMessage};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod conformance;
