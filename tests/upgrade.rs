//! Compatibility checks for databases that started life under the PHP app.

use laravel::crypt;
use laravel::hash;
use laravel::testing::prelude::*;

#[laravel::test]
async fn php_compatible_app_key_round_trips_ciphertext(_app: Application) -> laravel::Result<()> {
    let plain = "ops@example.com";
    let cipher = crypt::encrypt_string(plain)?;
    let decoded = crypt::decrypt_string(&cipher)?;

    assert_eq!(decoded, plain);
    assert_ne!(cipher, plain);

    Ok(())
}

#[laravel::test]
async fn php_style_bcrypt_hashes_verify(_app: Application) -> laravel::Result<()> {
    let fresh = hash::make("secret").await?;
    let hash = fresh.as_str();

    assert!(hash::check("secret", hash).await);
    assert!(!hash::check("wrong", hash).await);
    assert!(
        hash.starts_with("$2y$") || hash.starts_with("$2b$") || hash.starts_with("$2a$"),
        "expected a bcrypt hash, got {hash}"
    );

    Ok(())
}
