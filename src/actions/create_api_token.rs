use laravel::db::{self, values};
use sha2::{Digest, Sha256};

use crate::models::User;

/// The morph type Laravel's PHP app stored for users, which Sanctum matches tokens against.
const USER_MORPH_TYPE: &str = "App\\Models\\User";

/// Issues a Sanctum-compatible personal access token with every ability, and returns the
/// `{id}|{token}` value the client sends, which is shown only once.
pub async fn create_api_token(user: &User, name: &str) -> laravel::Result<String> {
    let entropy = laravel::str::random(40);
    let plain = format!("{entropy}{:08x}", crc32(entropy.as_bytes()));
    let now = laravel::now().timestamp();

    let id: i64 = db::table("personal_access_tokens")
        .insert_get_id(
            values! {
                tokenable_type: USER_MORPH_TYPE,
                tokenable_id: user.id,
                name: name,
                token: hex::encode(Sha256::digest(plain.as_bytes())),
                abilities: r#"["*"]"#,
                created_at: now,
                updated_at: now,
            },
            "id",
        )
        .await?;

    Ok(format!("{id}|{plain}"))
}

/// CRC-32 (IEEE), as PHP's `hash('crc32b', ..)` computes it.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;

    for &byte in bytes {
        crc ^= u32::from(byte);

        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }

    !crc
}

#[cfg(test)]
mod tests {
    use super::crc32;

    #[test]
    fn crc32_matches_php_crc32b() {
        assert_eq!(
            format!("{:08x}", crc32(b"The quick brown fox jumped over the lazy dog.")),
            "82a34642"
        );
        assert_eq!(format!("{:08x}", crc32(b"")), "00000000");
    }
}
