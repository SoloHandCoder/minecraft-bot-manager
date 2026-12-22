//! Microsoft sign-in with a code the user types into Microsoft's own page, so
//! this app never sees a password.

use azalea::{
    auth::{self, AccessTokenResponse, DeviceCodeResponse, cache::ExpiringValue},
    prelude::Account,
};
use serde::{Deserialize, Serialize};

use crate::{
    store::Store,
    types::{Error, Result},
};

const FILE: &str = "accounts.json";
/// Serialises reads and writes of the accounts file.
static LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

#[derive(Clone, Serialize, Deserialize)]
struct SavedAccount {
    uuid: String,
    username: String,
    token: ExpiringValue<AccessTokenResponse>,
}

/// The part of an account that is safe to show.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AccountView {
    pub uuid: String,
    pub username: String,
}

/// A sign-in waiting for the user to enter `code` at `url`.
pub struct PendingSignIn {
    pub code: String,
    pub url: String,
    response: DeviceCodeResponse,
    client: reqwest::Client,
}

/// Azalea leaves choosing the TLS implementation to the application, and
/// anything that contacts Mojang or Microsoft panics without one.
pub(crate) fn install_tls() {
    // Deprecated for lacking post-quantum algorithms, but the alternative needs a
    // C compiler and CMake on Windows, and Azalea itself uses this one.
    #[allow(deprecated)]
    // This only fails when one is already installed, which is just as good.
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn sign_in_error(e: impl std::fmt::Display) -> Error {
    Error::SignIn(e.to_string())
}

pub fn list(store: &Store) -> Result<Vec<AccountView>> {
    let saved: Vec<SavedAccount> = store.load(FILE)?;
    Ok(saved
        .into_iter()
        .map(|a| AccountView {
            uuid: a.uuid,
            username: a.username,
        })
        .collect())
}

pub fn remove(store: &Store, uuid: &str) -> Result<()> {
    let _guard = LOCK.lock();
    let mut saved: Vec<SavedAccount> = store.load(FILE)?;
    saved.retain(|a| a.uuid != uuid);
    store.save(FILE, &saved, true)
}

pub async fn begin() -> Result<PendingSignIn> {
    let client = reqwest::Client::new();
    let response = auth::get_ms_link_code(&client, None, None)
        .await
        .map_err(sign_in_error)?;
    Ok(PendingSignIn {
        code: response.user_code.clone(),
        url: response.verification_uri.clone(),
        response,
        client,
    })
}

impl PendingSignIn {
    /// Waits until the user has finished signing in, then saves the account.
    pub async fn finish(self, store: &Store) -> Result<AccountView> {
        let token = auth::get_ms_auth_token(&self.client, self.response, None)
            .await
            .map_err(sign_in_error)?;
        let minecraft = auth::get_minecraft_token(&self.client, &token.data.access_token)
            .await
            .map_err(sign_in_error)?;
        let profile = auth::get_profile(&self.client, &minecraft.minecraft_access_token)
            .await
            .map_err(sign_in_error)?;
        let account = SavedAccount {
            uuid: profile.id.to_string(),
            username: profile.name,
            token,
        };
        upsert(store, account.clone())?;
        Ok(AccountView {
            uuid: account.uuid,
            username: account.username,
        })
    }
}

fn upsert(store: &Store, account: SavedAccount) -> Result<()> {
    let _guard = LOCK.lock();
    let mut saved: Vec<SavedAccount> = store.load(FILE)?;
    saved.retain(|a| a.uuid != account.uuid);
    saved.push(account);
    store.save(FILE, &saved, true)
}

/// Turns a saved account into one that can join servers.
pub(crate) async fn log_in(store: &Store, uuid: &str) -> Result<Account> {
    let saved: Vec<SavedAccount> = store.load(FILE)?;
    let mut account = saved
        .into_iter()
        .find(|a| a.uuid == uuid)
        .ok_or_else(|| Error::SignIn("this account is no longer signed in".into()))?;
    if account.token.is_expired() {
        account.token = auth::refresh_ms_auth_token(
            &reqwest::Client::new(),
            &account.token.data.refresh_token,
            None,
            None,
        )
        .await
        .map_err(|e| Error::SignIn(format!("sign in to {} again ({e})", account.username)))?;
        // Microsoft replaces the refresh token each time, so keep the new one.
        upsert(store, account.clone())?;
    }
    Account::with_microsoft_access_token(account.token)
        .await
        .map_err(sign_in_error)
}
