//! FlowAgent's own agent: any model behind an OpenAI-style address becomes an
//! agent that works on this computer, with the same rules a Claude step has.

mod agent;
mod any;
pub mod cli;
pub mod mcp;
pub mod memory;
pub mod permit;
pub mod price;
pub mod probe;
pub mod repair;
pub mod tools;
pub mod wire;

pub use agent::{AgentEngine, Keys};
pub use any::AnyEngine;
pub use memory::Memory;
pub use price::{Price, Prices};
