pub mod result;
pub mod trace_id;

pub use result::{Failure, ToolResult};
pub use trace_id::generate_trace_id;
