//! A referral code kept from before the account existed is claimed by the first page it sees signed in
//! (`components/Providers.tsx`).

use serde_json::{Value, json};

use super::{api, storage};

const CODE: &str = "rmh-ref";

pub async fn claim() {
    let Some(code) = storage::read(CODE).filter(|code| !code.is_empty()) else { return };
    let answer = api::send::<Value>("POST", "/api/referrals/claim", &json!({ "code": code })).await;
    // Any answer but "slow down" settles the code; no answer keeps it for the next page.
    if answer.map_or_else(|error| error.status != 0 && error.status != 429, |_| true) {
        storage::remove(CODE);
    }
}
