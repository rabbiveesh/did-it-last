//! Items the user bought, and how long each one lasted (or has lasted so far).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tsify::Tsify;

use crate::products::{canonical, Product};

/// Something the user bought and wants to watch.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    #[tsify(type = "string")]
    pub bought_on: NaiveDate,
    /// When it broke, wore out or ran out. `None` while it is still going.
    #[tsify(optional, type = "string")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_on: Option<NaiveDate>,
    /// The kind of thing this is a purchase of (a `Product` id). Items logged before
    /// products existed have none.
    #[tsify(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
}

/// An item as the list shows it.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemRow {
    pub item: Item,
    /// What the list calls it: its product's name, or its own name if it has no product.
    pub title: String,
    /// Its product, once merges are followed.
    #[tsify(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_id: Option<String>,
    /// How long the purchase of the same product before this one lasted, if it is done.
    #[tsify(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_lasted: Option<i64>,
    /// Whole days from purchase to its end, or to today while it is still going.
    pub days_lasted: i64,
    pub still_going: bool,
}

/// Why an item can't be saved as it is.
#[derive(Tsify, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ItemProblem {
    NoName,
    EndedBeforeBought,
}

pub fn item_problem(item: &Item) -> Option<ItemProblem> {
    if item.name.trim().is_empty() {
        Some(ItemProblem::NoName)
    } else if item.ended_on.is_some_and(|end| end < item.bought_on) {
        Some(ItemProblem::EndedBeforeBought)
    } else {
        None
    }
}

/// Whole days from purchase to its end, or to `today` while it is still going.
fn days_lasted(item: &Item, today: NaiveDate) -> i64 {
    (item.ended_on.unwrap_or(today) - item.bought_on)
        .num_days()
        .max(0)
}

/// The product `item` is a purchase of, once merges are followed.
fn product_of<'a>(products: &'a [Product], item: &Item) -> Option<&'a Product> {
    canonical(products, item.product.as_deref()?)
}

/// `item` as the list shows it, among all the `items` and `products` there are.
pub fn item_row(item: &Item, items: &[Item], products: &[Product], today: NaiveDate) -> ItemRow {
    let product = product_of(products, item);
    let previous_lasted = product.and_then(|product| {
        items
            .iter()
            .filter(|other| other.ended_on.is_some() && other.bought_on < item.bought_on)
            .filter(|other| product_of(products, other).is_some_and(|p| p.id == product.id))
            .max_by_key(|other| other.bought_on)
            .map(|other| days_lasted(other, today))
    });
    ItemRow {
        item: item.clone(),
        title: product.map_or(&item.name, |p| &p.name).clone(),
        product_id: product.map(|p| p.id.clone()),
        previous_lasted,
        days_lasted: days_lasted(item, today),
        still_going: item.ended_on.is_none(),
    }
}

/// Rows in list order: still-going ones first, then the most recently bought first.
pub fn sorted_rows(mut rows: Vec<ItemRow>) -> Vec<ItemRow> {
    rows.sort_by(|a, b| {
        b.still_going
            .cmp(&a.still_going)
            .then(b.item.bought_on.cmp(&a.item.bought_on))
            .then_with(|| a.title.cmp(&b.title))
    });
    rows
}

/// Every item, in list order.
pub fn item_rows(items: &[Item], products: &[Product], today: NaiveDate) -> Vec<ItemRow> {
    sorted_rows(
        items
            .iter()
            .map(|i| item_row(i, items, products, today))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn item(name: &str, bought: &str, ended: Option<&str>) -> Item {
        Item {
            id: name.to_string(),
            name: name.to_string(),
            bought_on: date(bought),
            ended_on: ended.map(date),
            product: None,
        }
    }

    fn bought(product: &str, bought: &str, ended: Option<&str>) -> Item {
        Item {
            id: format!("{product} {bought}"),
            product: Some(product.to_string()),
            ..item("as typed", bought, ended)
        }
    }

    fn product(id: &str, name: &str, merged_into: Option<&str>) -> Product {
        Product {
            id: id.into(),
            name: name.into(),
            merged_into: merged_into.map(Into::into),
        }
    }

    fn row(item: &Item) -> ItemRow {
        item_row(item, std::slice::from_ref(item), &[], date("2026-10-23"))
    }

    #[test]
    fn an_item_still_going_counts_the_days_up_to_today() {
        let row = row(&item("Kettle", "2026-10-01", None));
        assert_eq!(row.days_lasted, 22);
        assert!(row.still_going);
    }

    #[test]
    fn a_finished_item_shows_how_long_it_lasted() {
        let row = row(&item("Shoes", "2025-03-01", Some("2026-03-01")));
        assert_eq!(row.days_lasted, 365);
        assert!(!row.still_going);
    }

    #[test]
    fn an_item_bought_today_has_lasted_zero_days() {
        let row = row(&item("Pan", "2026-10-23", None));
        assert_eq!(row.days_lasted, 0);
    }

    #[test]
    fn a_purchase_dated_in_the_future_never_shows_negative_days() {
        let row = row(&item("Pan", "2026-11-01", None));
        assert_eq!(row.days_lasted, 0);
    }

    #[test]
    fn the_list_shows_items_still_going_first_and_newest_purchases_first() {
        let rows = item_rows(
            &[
                item("Old shoes", "2025-01-01", Some("2026-01-01")),
                item("Kettle", "2026-01-01", None),
                item("Vacuum", "2026-06-01", None),
            ],
            &[],
            date("2026-10-23"),
        );
        let names: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(names, ["Vacuum", "Kettle", "Old shoes"]);
    }

    #[test]
    fn a_purchase_shows_its_products_name() {
        let products = [product("k", "Breville kettle", None)];
        let kettle = bought("k", "2026-10-01", None);
        let row = item_row(
            &kettle,
            std::slice::from_ref(&kettle),
            &products,
            date("2026-10-23"),
        );
        assert_eq!(row.title, "Breville kettle");
        assert_eq!(row.product_id.as_deref(), Some("k"));
    }

    #[test]
    fn a_purchase_of_a_product_that_is_gone_shows_its_own_name() {
        let kettle = bought("missing", "2026-10-01", None);
        let row = item_row(
            &kettle,
            std::slice::from_ref(&kettle),
            &[],
            date("2026-10-23"),
        );
        assert_eq!(row.title, "as typed");
        assert_eq!(row.product_id, None);
    }

    #[test]
    fn a_new_purchase_shows_how_long_the_last_one_of_the_same_thing_lasted() {
        let products = [product("k", "Kettle", None), product("t", "Toaster", None)];
        let items = [
            bought("k", "2023-01-01", Some("2024-01-01")),
            bought("k", "2024-01-01", Some("2025-01-11")),
            bought("t", "2025-01-01", Some("2025-01-02")),
            bought("k", "2025-01-11", None),
        ];
        let row = item_row(&items[3], &items, &products, date("2026-10-23"));
        assert_eq!(row.previous_lasted, Some(376));
    }

    #[test]
    fn the_first_purchase_of_something_has_no_previous_one() {
        let products = [product("k", "Kettle", None)];
        let items = [
            bought("k", "2025-01-11", None),
            bought("k", "2026-01-11", None),
        ];
        assert_eq!(
            item_row(&items[0], &items, &products, date("2026-10-23")).previous_lasted,
            None
        );
        // The one before it is still going, so it hasn't lasted any set time yet.
        assert_eq!(
            item_row(&items[1], &items, &products, date("2026-10-23")).previous_lasted,
            None
        );
    }

    #[test]
    fn purchases_of_merged_products_count_as_the_same_thing() {
        let products = [
            product("a", "kettle", Some("b")),
            product("b", "Breville kettle", None),
        ];
        let items = [
            bought("a", "2024-01-01", Some("2024-01-31")),
            bought("b", "2024-02-01", None),
        ];
        let row = item_row(&items[1], &items, &products, date("2026-10-23"));
        assert_eq!(row.previous_lasted, Some(30));
        let old = item_row(&items[0], &items, &products, date("2026-10-23"));
        assert_eq!(old.title, "Breville kettle");
    }

    #[test]
    fn an_item_needs_a_name() {
        assert_eq!(
            item_problem(&item("  ", "2026-10-01", None)),
            Some(ItemProblem::NoName)
        );
    }

    #[test]
    fn an_item_cannot_end_before_it_was_bought() {
        assert_eq!(
            item_problem(&item("Pan", "2026-10-01", Some("2026-09-30"))),
            Some(ItemProblem::EndedBeforeBought)
        );
        assert_eq!(
            item_problem(&item("Pan", "2026-10-01", Some("2026-10-01"))),
            None
        );
    }
}
