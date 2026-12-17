use laravel::model::{BelongsTo, create, model};
use laravel::time::Timestamp;
use rand::RngExt;
use sha2::{Digest, Sha256};

use crate::models::User;

/// Personal access token for the MCP endpoint. Only the SHA-256 hash is stored.
#[model]
pub struct ApiToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl ApiToken {
    pub fn hash(plain: &str) -> String {
        hex::encode(Sha256::digest(plain.as_bytes()))
    }

    /// Creates a token and returns it with the plaintext, which is shown once and never stored.
    pub async fn issue(user: &User, name: &str) -> laravel::Result<(ApiToken, String)> {
        let bytes: [u8; 32] = rand::rng().random();
        let plain = format!("cms_{}", hex::encode(bytes));
        let token = create!(ApiToken {
            user: user,
            name,
            token_hash: Self::hash(&plain)
        })
        .await?;
        Ok((token, plain))
    }

    pub async fn find_by_plain(plain: &str) -> laravel::Result<Option<ApiToken>> {
        ApiToken::query()
            .filter(ApiToken::token_hash.eq(Self::hash(plain)))
            .first()
            .await
    }
}
