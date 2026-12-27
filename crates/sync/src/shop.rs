//! Paid cosmetics. Payment happens on Stripe's own page through a Payment Link,
//! so no card data ever comes here. Stripe then sends a signed webhook, and only
//! a valid signature can change who owns what.

use rusting_core::cosmetics::{paid_bit, PAID};
use rusting_core::hash::sha256;
use rusting_core::json::Json;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;

/// Stripe's own libraries allow this much clock difference.
const TOLERANCE_SECS: u64 = 300;

struct Item {
    slug: String,
    pence: u32,
    url: String,
    link_id: String,
}

#[derive(Default)]
pub struct Shop {
    items: Vec<Item>,
    secret: String,
    /// player -> payment intent -> cosmetic bit
    owned: HashMap<String, HashMap<String, u16>>,
    refunded: HashSet<String>,
    log: Option<PathBuf>,
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()).collect()
}

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> String {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&unhex(&sha256(key)));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = block.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(message);
    let mut outer: Vec<u8> = block.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&unhex(&sha256(&inner)));
    sha256(&outer)
}

/// Compares without stopping at the first difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn word(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Shop {
    /// `listing` has one item per line: `slug pence payment-link-url plink_id`.
    pub fn new(listing: &str, secret: &str, log: Option<PathBuf>) -> Shop {
        let items = listing
            .lines()
            .filter_map(|line| {
                let mut w = line.split_whitespace();
                let item = Item {
                    slug: w.next()?.to_string(),
                    pence: w.next()?.parse().ok()?,
                    url: w.next()?.to_string(),
                    link_id: w.next()?.to_string(),
                };
                (paid_bit(&item.slug).is_some() && item.url.starts_with("https://buy.stripe.com/")).then_some(item)
            })
            .collect();
        let mut shop = Shop { items, secret: secret.to_string(), log: None, ..Shop::default() };
        if let Some(text) = log.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
            for line in text.lines() {
                match line.split_whitespace().collect::<Vec<_>>()[..] {
                    ["grant", player, slug, intent] => shop.apply_grant(player, slug, intent),
                    ["refund", intent] => shop.apply_refund(intent),
                    _ => {}
                }
            }
        }
        shop.log = log;
        shop
    }

    pub fn listing(&self) -> String {
        self.items.iter().map(|i| format!("{} {} {}\n", i.slug, i.pence, i.url)).collect()
    }

    pub fn owned_mask(&self, player: &str) -> u16 {
        self.owned.get(player).map_or(0, |o| o.values().fold(0, |m, bit| m | 1 << bit))
    }

    fn apply_grant(&mut self, player: &str, slug: &str, intent: &str) {
        if let Some(bit) = paid_bit(slug).filter(|_| !self.refunded.contains(intent)) {
            self.owned.entry(player.to_string()).or_default().insert(intent.to_string(), bit);
        }
    }

    fn apply_refund(&mut self, intent: &str) {
        self.refunded.insert(intent.to_string());
        self.owned.values_mut().for_each(|o| {
            o.remove(intent);
        });
    }

    fn record(&self, line: &str) -> bool {
        let Some(path) = &self.log else {
            return true;
        };
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .and_then(|mut f| writeln!(f, "{line}").and_then(|()| f.sync_data()))
            .is_ok()
    }

    fn genuine(&self, header: &str, body: &str, now: u64) -> bool {
        if self.secret.is_empty() {
            return false;
        }
        let mut time = None;
        let mut signatures = Vec::new();
        for (k, v) in header.split(',').filter_map(|p| p.trim().split_once('=')) {
            match k {
                "t" => time = v.parse::<u64>().ok(),
                "v1" => signatures.push(v),
                _ => {}
            }
        }
        let Some(t) = time.filter(|t| now.abs_diff(*t) <= TOLERANCE_SECS) else {
            return false;
        };
        let expected = hmac_sha256(self.secret.as_bytes(), format!("{t}.{body}").as_bytes());
        signatures.iter().any(|s| same(s, &expected))
    }

    /// Returns the HTTP status. Anything but 200 makes Stripe try again later.
    pub fn webhook(&mut self, header: &str, body: &str, now: u64) -> u16 {
        if !self.genuine(header, body, now) {
            return 400;
        }
        let Some(event) = Json::parse(body) else {
            return 400;
        };
        let object = event.get("data").and_then(|d| d.get("object"));
        let field = |name: &str| object.and_then(|o| o.get(name)).and_then(Json::str).unwrap_or("");
        match event.get("type").and_then(Json::str).unwrap_or("") {
            "checkout.session.completed" | "checkout.session.async_payment_succeeded" => {
                let (player, intent) = (field("client_reference_id"), field("payment_intent"));
                let link = field("payment_link");
                let Some(item) = self.items.iter().find(|i| i.link_id == link) else {
                    return 200;
                };
                if field("payment_status") != "paid" || !word(intent) {
                    return 200;
                }
                if !crate::valid_uuid(player) {
                    eprintln!("paid without a player id, refund or grant by hand: {intent}");
                    return 200;
                }
                let (player, slug) = (player.to_ascii_lowercase(), item.slug.clone());
                if !self.record(&format!("grant {player} {slug} {intent}")) {
                    return 500;
                }
                self.apply_grant(&player, &slug, intent);
            }
            kind @ ("charge.refunded" | "charge.dispute.created") => {
                let intent = field("payment_intent");
                // a partial refund keeps the item
                let full = kind != "charge.refunded"
                    || object.and_then(|o| o.get("refunded")).and_then(Json::bool) == Some(true);
                if full && word(intent) {
                    if !self.record(&format!("refund {intent}")) {
                        return 500;
                    }
                    self.apply_refund(intent);
                }
            }
            _ => {}
        }
        200
    }
}

/// The text to put in `shop.txt` before the real links are filled in.
pub fn example() -> String {
    PAID.iter().map(|(slug, _)| format!("{slug} 149 https://buy.stripe.com/REPLACE plink_REPLACE\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYER: &str = "0123456789abcdef0123456789abcdef";

    fn signed(body: &str, secret: &str, t: u64) -> String {
        format!("t={t},v1={}", hmac_sha256(secret.as_bytes(), format!("{t}.{body}").as_bytes()))
    }

    #[test]
    fn hmac_matches_rfc_4231() {
        assert_eq!(
            hmac_sha256(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn only_signed_payments_unlock_and_refunds_lock() {
        let mut shop = Shop::new("tophat 149 https://buy.stripe.com/abc plink_1", "whsec_test", None);
        let paid = format!(
            r#"{{"type":"checkout.session.completed","data":{{"object":{{"client_reference_id":"{PLAYER}","payment_intent":"pi_1","payment_link":"plink_1","payment_status":"paid"}}}}}}"#
        );
        assert_eq!(shop.webhook(&signed(&paid, "wrong", 1000), &paid, 1000), 400);
        assert_eq!(shop.webhook(&signed(&paid, "whsec_test", 1000), &paid, 2000), 400);
        assert_eq!(shop.owned_mask(PLAYER), 0);
        assert_eq!(shop.webhook(&signed(&paid, "whsec_test", 1000), &paid, 1000), 200);
        assert_eq!(shop.owned_mask(PLAYER), 1 << paid_bit("tophat").unwrap());

        let refund = r#"{"type":"charge.refunded","data":{"object":{"payment_intent":"pi_1","refunded":true}}}"#;
        assert_eq!(shop.webhook(&signed(refund, "whsec_test", 1000), refund, 1000), 200);
        assert_eq!(shop.owned_mask(PLAYER), 0);
        // a late retry of the old event must not bring it back
        assert_eq!(shop.webhook(&signed(&paid, "whsec_test", 1000), &paid, 1000), 200);
        assert_eq!(shop.owned_mask(PLAYER), 0);
    }
}
