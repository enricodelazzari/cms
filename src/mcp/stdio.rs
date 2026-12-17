//! stdio transport: newline-delimited JSON-RPC on stdin/stdout. Only protocol messages may be
//! written to stdout; everything else (logs, status) goes to stderr.

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

use crate::mcp::server;
use crate::models::User;

/// Serves messages from `input` until it closes, writing one response line per request.
pub async fn serve<R, W>(user: &User, input: R, mut output: W) -> std::io::Result<()>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut lines = input.lines();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = server::handle_text(user, &line).await {
            let mut text = serde_json::to_string(&response)?;
            text.push('\n');
            output.write_all(text.as_bytes()).await?;
            output.flush().await?;
        }
    }
    Ok(())
}
