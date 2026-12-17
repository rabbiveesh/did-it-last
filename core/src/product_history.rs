//! A product across all its purchases: how long each one lasted, and on average.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tsify::Tsify;

use crate::items::{item_row, sorted_rows, Item, ItemRow};
use crate::products::{canonical, Product};

#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProductHistory {
    /// The product, once merges are followed.
    pub product: Product,
    /// The products merged into this one, directly or through others.
    pub merged: Vec<Product>,
    /// Every purchase of it, in list order.
    pub purchases: Vec<ItemRow>,
    /// The average of how long the finished purchases lasted, in whole days.
    #[tsify(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub average_lasted: Option<i64>,
}

/// Everything bought of the product `id` (or of the product it was merged into).
pub fn product_history(
    id: &str,
    products: &[Product],
    items: &[Item],
    today: NaiveDate,
) -> Option<ProductHistory> {
    let product = canonical(products, id)?;
    let is_this = |other: &str| canonical(products, other).is_some_and(|p| p.id == product.id);
    let purchases = sorted_rows(
        items
            .iter()
            .filter(|item| item.product.as_deref().is_some_and(is_this))
            .map(|item| item_row(item, items, products, today))
            .collect(),
    );
    let finished: Vec<i64> = purchases
        .iter()
        .filter(|row| !row.still_going)
        .map(|row| row.days_lasted)
        .collect();
    let average_lasted =
        (!finished.is_empty()).then(|| finished.iter().sum::<i64>() / finished.len() as i64);
    Some(ProductHistory {
        product: product.clone(),
        merged: products
            .iter()
            .filter(|p| p.id != product.id && is_this(&p.id))
            .cloned()
            .collect(),
        purchases,
        average_lasted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn product(id: &str, name: &str, merged_into: Option<&str>) -> Product {
        Product {
            id: id.into(),
            name: name.into(),
            merged_into: merged_into.map(Into::into),
        }
    }

    fn bought(product: &str, bought: &str, ended: Option<&str>) -> Item {
        Item {
            id: format!("{product} {bought}"),
            name: product.into(),
            bought_on: date(bought),
            ended_on: ended.map(date),
            product: Some(product.into()),
        }
    }

    #[test]
    fn a_product_lists_every_purchase_and_the_average_of_the_finished_ones() {
        let products = [product("k", "Kettle", None), product("t", "Toaster", None)];
        let items = [
            bought("k", "2024-01-01", Some("2024-01-11")),
            bought("k", "2024-02-01", Some("2024-02-21")),
            bought("k", "2024-03-01", None),
            bought("t", "2024-01-01", Some("2024-12-31")),
        ];
        let history = product_history("k", &products, &items, date("2026-10-23")).unwrap();
        assert_eq!(history.purchases.len(), 3);
        assert_eq!(history.purchases[0].item.bought_on, date("2024-03-01"));
        assert_eq!(history.average_lasted, Some(15));
    }

    #[test]
    fn nothing_finished_yet_means_no_average() {
        let products = [product("k", "Kettle", None)];
        let items = [bought("k", "2024-03-01", None)];
        let history = product_history("k", &products, &items, date("2026-10-23")).unwrap();
        assert_eq!(history.average_lasted, None);
    }

    #[test]
    fn opening_a_merged_product_shows_the_one_it_was_merged_into_with_both_purchases() {
        let products = [
            product("a", "kettle", Some("b")),
            product("b", "Breville kettle", None),
        ];
        let items = [
            bought("a", "2024-01-01", Some("2024-01-31")),
            bought("b", "2024-02-01", None),
        ];
        let history = product_history("a", &products, &items, date("2026-10-23")).unwrap();
        assert_eq!(history.product.id, "b");
        assert_eq!(history.merged, [products[0].clone()]);
        assert_eq!(history.purchases.len(), 2);
    }

    #[test]
    fn an_unknown_product_has_no_history() {
        assert_eq!(product_history("x", &[], &[], date("2026-10-23")), None);
    }
}
