//! Sowas currency: catalog, local wallet fallback, earn/spend rules.
//! Server truth lives in Supabase (see sowa-backend migration
//! `currency.sql`): RPCs validate balance/ownership server-side, so a
//! tampered client can't mint Sowas. Until the owner pastes that
//! migration, the client runs on this local wallet and shows a banner.
//! No real-money purchases anywhere.

use crate::avatar::HatStyle;
use crate::model::sowa_dir;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DAILY_CLAIM: i64 = 50;
pub const PLAY_REWARD: i64 = 5; // per game session started
pub const WIN_REWARD: i64 = 25;
pub const PUBLISH_REWARD: i64 = 100;
pub const STARTING_BALANCE: i64 = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Hat,
    ShirtColor,
    Trail,
}

#[derive(Clone, Copy, Debug)]
pub struct ShopItem {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ItemKind,
    pub price: i64,
    pub color: [u8; 3],
    pub hat: Option<HatStyle>,
}

pub const CATALOG: &[ShopItem] = &[
    ShopItem { id: "hat_cap_indigo", name: "Pistachio Cap", kind: ItemKind::Hat, price: 60, color: [196, 232, 168], hat: Some(HatStyle::Cap) },
    ShopItem { id: "hat_crown_gold", name: "Golden Crown", kind: ItemKind::Hat, price: 500, color: [250, 204, 21], hat: Some(HatStyle::Crown) },
    ShopItem { id: "hat_party_pink", name: "Party Hat", kind: ItemKind::Hat, price: 120, color: [236, 72, 153], hat: Some(HatStyle::Party) },
    ShopItem { id: "hat_crown_void", name: "Void Crown", kind: ItemKind::Hat, price: 900, color: [30, 27, 75], hat: Some(HatStyle::Crown) },
    ShopItem { id: "shirt_indigo", name: "Pistachio Shirt", kind: ItemKind::ShirtColor, price: 40, color: [196, 232, 168], hat: None },
    ShopItem { id: "shirt_mint", name: "Mint Shirt", kind: ItemKind::ShirtColor, price: 40, color: [45, 212, 191], hat: None },
    ShopItem { id: "shirt_sunset", name: "Sunset Shirt", kind: ItemKind::ShirtColor, price: 80, color: [249, 115, 22], hat: None },
    ShopItem { id: "shirt_galaxy", name: "Galaxy Shirt", kind: ItemKind::ShirtColor, price: 250, color: [88, 28, 135], hat: None },
    ShopItem { id: "trail_spark", name: "Spark Trail", kind: ItemKind::Trail, price: 150, color: [250, 204, 21], hat: None },
    ShopItem { id: "trail_indigo", name: "Pistachio Trail", kind: ItemKind::Trail, price: 200, color: [220, 244, 202], hat: None },
    ShopItem { id: "trail_rainbow", name: "Rainbow Trail", kind: ItemKind::Trail, price: 600, color: [236, 72, 153], hat: None },
];

pub fn item(id: &str) -> Option<&'static ShopItem> {
    CATALOG.iter().find(|i| i.id == id)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wallet {
    pub balance: i64,
    #[serde(default)]
    pub owned: Vec<String>,
    #[serde(default)]
    pub equipped_trail: Option<String>,
    /// unix day number of last daily claim (local fallback rule)
    #[serde(default)]
    pub last_daily_day: i64,
    #[serde(default)]
    pub history: Vec<String>,
}

impl Default for Wallet {
    fn default() -> Self {
        Wallet {
            balance: STARTING_BALANCE,
            owned: Vec::new(),
            equipped_trail: None,
            last_daily_day: 0,
            history: vec![format!("+{STARTING_BALANCE} welcome bonus")],
        }
    }
}

impl Wallet {
    pub fn owns(&self, id: &str) -> bool {
        self.owned.iter().any(|o| o == id)
    }
    pub fn earn(&mut self, amount: i64, why: &str) {
        if amount <= 0 {
            return;
        }
        self.balance = self.balance.saturating_add(amount.clamp(0, 100_000));
        self.history.insert(0, format!("+{amount} {why}"));
        self.history.truncate(30);
    }
    /// Local buy (server RPC is the authority when migration is live).
    pub fn buy(&mut self, id: &str) -> Result<&'static ShopItem, String> {
        let it = item(id).ok_or("Unknown item.")?;
        if self.owns(id) {
            return Ok(it);
        }
        if self.balance < it.price {
            return Err(format!(
                "Need {} Sowas, you have {}. Claim your daily +{DAILY_CLAIM}!",
                it.price, self.balance
            ));
        }
        self.balance -= it.price;
        self.owned.push(id.to_string());
        self.history.insert(0, format!("-{} {}", it.price, it.name));
        self.history.truncate(30);
        Ok(it)
    }
    pub fn claim_daily(&mut self, today_day: i64) -> Result<i64, String> {
        if self.last_daily_day == today_day {
            return Err("Daily Sowas already claimed - come back tomorrow!".into());
        }
        self.last_daily_day = today_day;
        self.earn(DAILY_CLAIM, "daily claim");
        Ok(DAILY_CLAIM)
    }
    pub fn trail_color(&self) -> Option<[u8; 3]> {
        self.equipped_trail
            .as_deref()
            .and_then(item)
            .map(|i| i.color)
    }
}

pub fn today_day() -> i64 {
    crate::supabase::now_unix() / 86400
}

pub fn wallet_path() -> PathBuf {
    sowa_dir().join("wallet.json")
}
pub fn load_wallet() -> Wallet {
    // Cap everything: a corrupt/huge wallet file must not blow up layout
    // (history[0] is drawn) or mint absurd balances locally.
    let mut w: Wallet = std::fs::read_to_string(wallet_path())
        .ok()
        .filter(|t| t.len() < 256 * 1024)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    w.balance = w.balance.clamp(0, 10_000_000);
    w.owned.retain(|id| item(id).is_some());
    w.owned.dedup();
    if w.equipped_trail.as_deref().map(|id| item(id).is_none()).unwrap_or(false) {
        w.equipped_trail = None;
    }
    w.history = w.history.iter().take(30)
        .map(|h| crate::model::sanitize_text(h, 80)).collect();
    w
}
pub fn save_wallet(w: &Wallet) {
    let _ = std::fs::create_dir_all(sowa_dir());
    if let Ok(j) = serde_json::to_string_pretty(w) {
        let _ = std::fs::write(wallet_path(), j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buy_and_insufficient() {
        let mut w = Wallet::default();
        assert_eq!(w.balance, STARTING_BALANCE);
        assert!(w.buy("hat_crown_gold").is_err());
        let it = w.buy("shirt_indigo").unwrap();
        assert_eq!(it.price, 40);
        assert_eq!(w.balance, 60);
        assert!(w.owns("shirt_indigo"));
        // re-buy owned = free no-op
        w.buy("shirt_indigo").unwrap();
        assert_eq!(w.balance, 60);
    }

    #[test]
    fn daily_once_per_day() {
        let mut w = Wallet::default();
        assert_eq!(w.claim_daily(20000).unwrap(), DAILY_CLAIM);
        assert!(w.claim_daily(20000).is_err());
        assert!(w.claim_daily(20001).is_ok());
    }

    #[test]
    fn catalog_ids_unique() {
        let mut ids: Vec<_> = CATALOG.iter().map(|i| i.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CATALOG.len());
    }
}
