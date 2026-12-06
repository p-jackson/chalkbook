//! Password hashing: Argon2id with 19 MiB, 2 iterations and 1 lane, off the
//! async runtime in `spawn_blocking` (Auth and sign-up, #14).
//!
//! The PHC string carries its own parameters, so verifying works whatever a
//! hash was made with. `test-support` builds make new hashes with the cheapest
//! parameters, so tests can sign up and log in hundreds of times a run.

use std::sync::OnceLock;

use argon2::{
    Algorithm, Argon2, Params, PasswordHash, PasswordHasher as _, PasswordVerifier as _, Version,
    password_hash::{self, SaltString},
};

/// Production's parameters: OWASP's first recommendation for Argon2id.
#[cfg(not(feature = "test-support"))]
const PARAMS: (u32, u32, u32) = (19 * 1024, 2, 1);

/// The cheapest parameters Argon2 allows: 8 KiB, 1 iteration, 1 lane.
#[cfg(feature = "test-support")]
const PARAMS: (u32, u32, u32) = (Params::MIN_M_COST, Params::MIN_T_COST, Params::MIN_P_COST);

fn argon2() -> Result<Argon2<'static>, password_hash::Error> {
    let (memory, iterations, lanes) = PARAMS;
    let params = Params::new(memory, iterations, lanes, None)?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

/// Hashes `password` into a PHC string with a fresh random salt.
pub(crate) async fn hash(password: String) -> topcoat::Result<String> {
    tokio::task::spawn_blocking(move || hash_blocking(&password)).await?
}

/// Whether `password` matches `hash`. A malformed hash matches nothing.
pub(crate) async fn verify(password: String, hash: String) -> topcoat::Result<bool> {
    Ok(tokio::task::spawn_blocking(move || verify_blocking(&password, &hash)).await?)
}

/// Does the work of [`verify`] against a hash nobody has, and returns false.
/// Logging in with an unknown email calls this, so it takes as long as a wrong
/// password and doesn't reveal which emails are registered.
pub(crate) async fn verify_nobody(password: String) -> topcoat::Result<bool> {
    static DUMMY: OnceLock<String> = OnceLock::new();
    tokio::task::spawn_blocking(move || {
        let dummy = if let Some(dummy) = DUMMY.get() {
            dummy
        } else {
            let made = hash_blocking("not anyone's password")?;
            DUMMY.get_or_init(|| made)
        };
        verify_blocking(&password, dummy);
        Ok(false)
    })
    .await?
}

fn hash_blocking(password: &str) -> topcoat::Result<String> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt)?;
    let salt = SaltString::encode_b64(&salt).map_err(hashing_failed)?;
    let hash = argon2()
        .map_err(hashing_failed)?
        .hash_password(password.as_bytes(), &salt)
        .map_err(hashing_failed)?;
    Ok(hash.to_string())
}

fn hashing_failed(error: password_hash::Error) -> topcoat::Error {
    topcoat::Error::msg(format!("couldn't hash a password: {error}"))
}

fn verify_blocking(password: &str, hash: &str) -> bool {
    let Ok(hash) = PasswordHash::new(hash) else {
        return false;
    };
    // `verify_password` takes the algorithm and parameters from the hash.
    Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_hash_verifies_its_password_only() {
        let hash = hash("correct horse".to_owned()).await.unwrap();

        assert!(hash.starts_with("$argon2id$v=19$"), "{hash}");
        assert!(
            verify("correct horse".to_owned(), hash.clone())
                .await
                .unwrap()
        );
        assert!(!verify("Correct horse".to_owned(), hash).await.unwrap());
    }

    #[tokio::test]
    async fn every_hash_has_its_own_salt() {
        let first = hash("same".to_owned()).await.unwrap();
        let second = hash("same".to_owned()).await.unwrap();

        assert_ne!(first, second);
    }

    #[cfg(feature = "test-support")]
    #[tokio::test]
    async fn test_builds_hash_with_the_cheapest_parameters() {
        let hash = hash("password".to_owned()).await.unwrap();

        assert!(hash.starts_with("$argon2id$v=19$m=8,t=1,p=1$"), "{hash}");
    }

    #[cfg(not(feature = "test-support"))]
    #[tokio::test]
    async fn production_hashes_with_19_mib_2_iterations_1_lane() {
        let hash = hash("password".to_owned()).await.unwrap();

        assert!(
            hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{hash}"
        );
    }

    #[tokio::test]
    async fn hashes_from_other_parameters_still_verify() {
        let production = Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(19 * 1024, 2, 1, None).unwrap(),
        )
        .hash_password(
            b"password",
            &SaltString::encode_b64(b"0123456789abcdef").unwrap(),
        )
        .unwrap()
        .to_string();

        assert!(verify("password".to_owned(), production).await.unwrap());
    }

    #[tokio::test]
    async fn malformed_hashes_match_nothing() {
        assert!(!verify(String::new(), String::new()).await.unwrap());
        assert!(
            !verify("x".to_owned(), "$argon2id$nope".to_owned())
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn nobody_matches_nothing() {
        assert!(
            !verify_nobody("not anyone's password".to_owned())
                .await
                .unwrap()
        );
        assert!(!verify_nobody(String::new()).await.unwrap());
    }

    #[cfg(feature = "test-support")]
    #[tokio::test]
    async fn the_fixture_password_hash_verifies() {
        assert!(
            verify(
                fixtures::PASSWORD.to_owned(),
                fixtures::PASSWORD_HASH.to_owned()
            )
            .await
            .unwrap()
        );
    }

    /// How `fixtures::PASSWORD_HASH` was made: the cheapest parameters and a
    /// fixed salt, so it's reproducible.
    #[cfg(feature = "test-support")]
    #[test]
    fn the_fixture_password_hash_is_reproducible() {
        let salt = SaltString::encode_b64(b"fixture-salt-16b").unwrap();
        let hash = Argon2::new(
            Algorithm::Argon2id,
            Version::V0x13,
            Params::new(8, 1, 1, None).unwrap(),
        )
        .hash_password(fixtures::PASSWORD.as_bytes(), &salt)
        .unwrap()
        .to_string();

        assert_eq!(hash, fixtures::PASSWORD_HASH);
    }
}
