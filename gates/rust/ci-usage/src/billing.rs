//! GitHub's own billing usage for the repository: the number the budget is
//! charged against, and the check on the job-level attribution.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::fetch::Request;
use crate::time::{civil_from_days, day_of};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    date: String,
    sku: String,
    quantity: f64,
    price_per_unit: f64,
    net_amount: f64,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SkuTotal {
    pub quantity: f64,
    pub price: f64,
    pub net: f64,
}

#[derive(Debug, Default)]
pub struct Billing {
    pub by_sku: BTreeMap<String, SkuTotal>,
    pub unreadable: Vec<String>,
}

/// One request per calendar month the window touches.
pub fn requests(org: &str, repo_name: &str, since: i64, until: i64, cache: &Path) -> Vec<Request> {
    months(since, until)
        .into_iter()
        .map(|(year, month)| Request {
            args: vec![
                "api".into(),
                format!("/organizations/{org}/settings/billing/usage?year={year}&month={month}"),
                "--jq".into(),
                format!(
                    ".usageItems[] | select(.product == \"actions\" and .repositoryName == \"{repo_name}\") | {{date, sku, quantity, pricePerUnit, netAmount}}"
                ),
            ],
            out: cache.join(format!("billing-{year:04}-{month:02}.ndjson")),
        })
        .collect()
}

pub fn read(since: i64, until: i64, cache: &Path) -> Billing {
    let mut billing = Billing::default();
    for (year, month) in months(since, until) {
        let path = cache.join(format!("billing-{year:04}-{month:02}.ndjson"));
        let Ok(text) = fs::read_to_string(&path) else {
            billing
                .unreadable
                .push(format!("{year:04}-{month:02}: usage report not readable"));
            continue;
        };
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let Ok(item) = serde_json::from_str::<Item>(line) else {
                continue;
            };
            let Some(day) = day_of(&item.date) else {
                continue;
            };
            if day < since || day > until {
                continue;
            }
            let total = billing.by_sku.entry(item.sku).or_default();
            total.quantity += item.quantity;
            total.net += item.net_amount;
            total.price = item.price_per_unit;
        }
    }
    billing
}

fn months(since: i64, until: i64) -> Vec<(i64, u32)> {
    let mut months: Vec<(i64, u32)> = Vec::new();
    for day in since..=until {
        let (year, month, _) = civil_from_days(day);
        if months.last() != Some(&(year, month)) {
            months.push((year, month));
        }
    }
    months
}
