//! Model Context Protocol server: the primary interface, used by Claude to manage content.
//!
//! One dispatcher (`server`) serves two transports: Streamable HTTP at `POST /api/mcp`
//! (`http`) and newline-delimited stdio via `mcp:serve` (`stdio`). Every change made through
//! a tool is recorded in the activity log (`audit`) with the token's user as causer.

pub mod audit;
pub mod http;
pub mod prompts;
pub mod protocol;
pub mod resources;
pub mod server;
pub mod stdio;
pub mod tools;

pub use server::{handle, handle_text};
