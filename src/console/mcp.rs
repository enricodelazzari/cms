use laravel::console::{Console, command};
use laravel::model::update;
use serde_json::json;

use crate::mcp::stdio;
use crate::models::{ApiToken, User};

/// Serve the MCP server over stdio for Claude Desktop or Claude Code (logs go to stderr).
#[command("mcp:serve")]
pub async fn serve(
    /// Plaintext API token from `mcp:token`; its user becomes the author of changes.
    #[arg(long)]
    token: Option<String>,
    /// Act as the user with this email instead of using a token (local use only).
    #[arg(long)]
    email: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let user = match (token, email) {
        (Some(plain), _) => match ApiToken::find_by_plain(&plain).await? {
            Some(mut token) => {
                update!(token {
                    last_used_at: laravel::now()
                })
                .await?;
                User::find(token.user_id).await?
            }
            None => None,
        },
        (None, Some(email)) => User::first_where(User::email.eq(email)).await?,
        (None, None) => {
            console.error("Pass --token=<token> (see mcp:token) or --email=<user email>.");
            return Ok(2);
        }
    };
    let Some(user) = user else {
        console.error("Unknown token or user.");
        return Ok(1);
    };

    console.info(format!("MCP server ready on stdio as {}.", user.email));
    stdio::serve(
        &user,
        tokio::io::BufReader::new(tokio::io::stdin()),
        tokio::io::stdout(),
    )
    .await?;
    Ok(0)
}

/// Issue an API token for the MCP server and print ready-to-paste Claude configuration.
#[command("mcp:token")]
pub async fn token(
    /// Email of the user the token acts as.
    #[arg(long, default_value = "admin@example.com")]
    email: String,
    /// A name to recognise the token by.
    #[arg(long, default_value = "Claude")]
    name: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(user) = User::first_where(User::email.eq(&email)).await? else {
        console.error(format!("No user with email {email}."));
        return Ok(1);
    };
    let (_, plain) = ApiToken::issue(&user, &name).await?;
    let url = format!("{}/api/mcp", laravel::config().app.url.trim_end_matches('/'));
    let binary = std::env::current_exe()?.display().to_string();
    let directory = std::env::current_dir()?.display().to_string();
    let desktop = json!({
        "mcpServers": {
            "cms": {
                "command": "sh",
                "args": ["-c", format!("cd '{directory}' && exec '{binary}' mcp:serve --token={plain}")],
            }
        }
    });

    console.success(format!("Token \"{name}\" issued for {email}. It is shown only once."));
    console.line(&plain);
    console.new_line();
    console.line("Claude Code (HTTP):");
    console.line(format!(
        "  claude mcp add --transport http cms {url} --header \"Authorization: Bearer {plain}\""
    ));
    console.new_line();
    console.line("Claude Desktop (stdio), in claude_desktop_config.json:");
    console.line(serde_json::to_string_pretty(&desktop).unwrap_or_default());
    Ok(0)
}
