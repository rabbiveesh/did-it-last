//! Products: the kinds of thing the user buys, each with any number of purchases (items).
//! Two products that turn out to be the same thing are merged by pointing one at the other,
//! so nothing already logged is rewritten and a merge can be undone.

use serde::{Deserialize, Serialize};
use tsify::Tsify;

use crate::conflicts::{conflicts, Conflict};
use change_graph::{Change, Edit, Record};

/// A kind of thing the user buys.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: String,
    pub name: String,
    /// The product this one turned out to be the same as. Its purchases count as that one's.
    #[tsify(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged_into: Option<String>,
}

/// One field of a product, set to a new value.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "field", content = "value", rename_all = "camelCase")]
pub enum ProductEdit {
    Name(String),
    /// `None` separates it again.
    MergedInto(#[tsify(type = "string | null")] Option<String>),
}

#[derive(Tsify, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum ProductField {
    Name,
    MergedInto,
}

/// A change to a product, as the app and storage see it.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(transparent)]
pub struct ProductChange(pub Change<ProductEdit>);

/// An edit to a product: one field, or deleting it.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(transparent)]
pub struct ProductOp(pub Edit<ProductEdit>);

/// A product part-way through the log; it exists once it has a name.
#[derive(Default, Debug, PartialEq)]
pub struct ProductDraft {
    name: Option<String>,
    merged_into: Option<String>,
}

impl Record for ProductDraft {
    type Edit = ProductEdit;
    type Field = ProductField;

    fn field(edit: &ProductEdit) -> ProductField {
        match edit {
            ProductEdit::Name(_) => ProductField::Name,
            ProductEdit::MergedInto(_) => ProductField::MergedInto,
        }
    }

    fn apply(&mut self, edit: &ProductEdit) {
        match edit {
            ProductEdit::Name(name) => self.name = Some(name.clone()),
            ProductEdit::MergedInto(id) => self.merged_into = id.clone(),
        }
    }
}

impl ProductDraft {
    fn finish(self, id: &str) -> Option<Product> {
        Some(Product {
            id: id.to_string(),
            name: self.name?,
            merged_into: self.merged_into,
        })
    }
}

/// Every product as the change log says it is now, merged ones included.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProductLedger {
    pub products: Vec<Product>,
    pub conflicts: Vec<Conflict<ProductChange>>,
}

/// Replays the product log into the current products and the conflicts waiting for the user.
pub fn product_ledger(changes: &[Change<ProductEdit>]) -> ProductLedger {
    let mut ledger = ProductLedger {
        products: Vec::new(),
        conflicts: Vec::new(),
    };
    for merged in change_graph::merge::<ProductDraft>(changes) {
        let id = merged.id.clone();
        let (draft, conflicts, shown) = conflicts(merged, ProductChange);
        ledger.conflicts.extend(conflicts);
        if shown {
            ledger.products.extend(draft.finish(&id));
        }
    }
    ledger
}

/// The edits that turn `before` (none for a new product) into `after`.
pub fn product_edits(before: Option<&Product>, after: &Product) -> Vec<Edit<ProductEdit>> {
    let mut edits = Vec::new();
    if before.map(|b| &b.name) != Some(&after.name) {
        edits.push(ProductEdit::Name(after.name.clone()));
    }
    if before.map_or(&None, |b| &b.merged_into) != &after.merged_into {
        edits.push(ProductEdit::MergedInto(after.merged_into.clone()));
    }
    edits.into_iter().map(Edit::Set).collect()
}

/// The product that `id` counts as once merges are followed, or `None` if there is no such
/// product. Two devices merging two products into each other at once makes a loop; the
/// loop counts as one product, the one with the smallest id, so every device agrees.
pub fn canonical<'a>(products: &'a [Product], id: &str) -> Option<&'a Product> {
    let find = |id: &str| products.iter().find(|p| p.id == id);
    let mut path: Vec<&Product> = vec![find(id)?];
    loop {
        let current = path[path.len() - 1];
        let Some(next) = current.merged_into.as_deref().and_then(find) else {
            return Some(current);
        };
        if let Some(start) = path.iter().position(|p| p.id == next.id) {
            return path[start..].iter().copied().min_by(|a, b| a.id.cmp(&b.id));
        }
        path.push(next);
    }
}

/// The products to pick from: one per real-world thing (merged ones count as the one they
/// were merged into), by name.
pub fn product_choices(products: &[Product]) -> Vec<Product> {
    let mut choices: Vec<Product> = products
        .iter()
        .filter(|p| canonical(products, &p.id).is_some_and(|c| c.id == p.id))
        .cloned()
        .collect();
    choices.sort_by_key(|p| p.name.to_lowercase());
    choices
}

/// The product already called `name`, ignoring case and spacing, if there is one. A merged
/// product's name still finds the product it was merged into.
pub fn product_named(products: &[Product], name: &str) -> Option<String> {
    let key = name_key(name);
    if key.is_empty() {
        return None;
    }
    let named = |p: &&Product| name_key(&p.name) == key;
    let choices = product_choices(products);
    let found = choices
        .iter()
        .find(named)
        .or_else(|| products.iter().find(named))?;
    canonical(products, &found.id).map(|p| p.id.clone())
}

fn name_key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Why a product can't be saved as it is.
#[derive(Tsify, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ProductProblem {
    NoName,
    /// It would be merged into itself, directly or through other merges.
    MergedIntoItself,
}

/// What stops `product` being saved among `products`, if anything.
pub fn product_problem(products: &[Product], product: &Product) -> Option<ProductProblem> {
    if product.name.trim().is_empty() {
        return Some(ProductProblem::NoName);
    }
    let target = product.merged_into.as_deref()?;
    let others: Vec<Product> = products
        .iter()
        .filter(|p| p.id != product.id)
        .cloned()
        .chain([product.clone()])
        .collect();
    let reaches_itself =
        canonical(&others, target).is_some_and(|c| c.id == product.id) || target == product.id;
    reaches_itself.then_some(ProductProblem::MergedIntoItself)
}

#[cfg(test)]
mod tests {
    use super::*;
    use change_graph::{record, Stamp};

    fn product(id: &str, name: &str, merged_into: Option<&str>) -> Product {
        Product {
            id: id.into(),
            name: name.into(),
            merged_into: merged_into.map(Into::into),
        }
    }

    fn stamp(device: &str, at: f64) -> Stamp {
        Stamp {
            at,
            device: device.into(),
        }
    }

    #[test]
    fn a_new_product_appears_with_its_name() {
        let kettle = product("k", "Kettle", None);
        let log = record(&[], "k", product_edits(None, &kettle), &stamp("phone", 1.0));
        let ledger = product_ledger(&log);
        assert_eq!(ledger.products, vec![kettle]);
        assert!(ledger.conflicts.is_empty());
    }

    #[test]
    fn renaming_a_product_on_two_devices_at_once_asks_the_user() {
        let log = record(
            &[],
            "k",
            product_edits(None, &product("k", "Kettle", None)),
            &stamp("phone", 1.0),
        );
        let mut all = log.clone();
        for (name, device, at) in [("Red kettle", "phone", 2.0), ("Blue kettle", "laptop", 3.0)] {
            all.extend(record(
                &log,
                "k",
                vec![Edit::Set(ProductEdit::Name(name.into()))],
                &stamp(device, at),
            ));
        }
        let ledger = product_ledger(&all);
        assert_eq!(ledger.products[0].name, "Blue kettle");
        assert!(matches!(
            ledger.conflicts.as_slice(),
            [Conflict::Field { record_id, .. }] if record_id == "k"
        ));
    }

    #[test]
    fn a_merged_product_counts_as_the_one_it_was_merged_into() {
        let products = [
            product("a", "kettle", Some("b")),
            product("b", "Kettle (Breville)", None),
        ];
        assert_eq!(canonical(&products, "a").unwrap().id, "b");
        assert_eq!(canonical(&products, "b").unwrap().id, "b");
    }

    #[test]
    fn merges_are_followed_through_a_chain() {
        let products = [
            product("a", "kettle", Some("b")),
            product("b", "Kettle", Some("c")),
            product("c", "Breville kettle", None),
        ];
        assert_eq!(canonical(&products, "a").unwrap().id, "c");
    }

    #[test]
    fn two_products_merged_into_each_other_on_two_devices_become_one() {
        let products = [
            product("b", "Kettle", Some("a")),
            product("a", "kettle", Some("b")),
        ];
        assert_eq!(canonical(&products, "a").unwrap().id, "a");
        assert_eq!(canonical(&products, "b").unwrap().id, "a");
        assert_eq!(product_choices(&products).len(), 1);
    }

    #[test]
    fn merging_into_a_product_that_is_gone_leaves_it_as_it_was() {
        let products = [product("a", "Kettle", Some("missing"))];
        assert_eq!(canonical(&products, "a").unwrap().id, "a");
    }

    #[test]
    fn separating_a_merged_product_brings_it_back() {
        let merged = product("a", "Kettle", Some("b"));
        let separated = product("a", "Kettle", None);
        assert_eq!(
            product_edits(Some(&merged), &separated),
            [Edit::Set(ProductEdit::MergedInto(None))]
        );
    }

    #[test]
    fn the_choices_leave_out_merged_products_and_go_by_name() {
        let products = [
            product("1", "toaster", None),
            product("2", "Kettle", None),
            product("3", "kettle", Some("2")),
        ];
        let names: Vec<String> = product_choices(&products)
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["Kettle", "toaster"]);
    }

    #[test]
    fn typing_a_known_name_finds_it_whatever_the_case_or_spacing() {
        let products = [product("k", "Kettle  Breville", None)];
        assert_eq!(
            product_named(&products, " kettle breville"),
            Some("k".into())
        );
        assert_eq!(product_named(&products, "toaster"), None);
        assert_eq!(product_named(&products, "  "), None);
    }

    #[test]
    fn typing_the_name_of_a_merged_product_finds_the_one_it_was_merged_into() {
        let products = [
            product("a", "kettle", Some("b")),
            product("b", "Breville kettle", None),
        ];
        assert_eq!(product_named(&products, "kettle"), Some("b".into()));
        assert_eq!(
            product_named(&products, "breville kettle"),
            Some("b".into())
        );
    }

    #[test]
    fn a_product_cant_be_merged_into_itself_even_through_others() {
        let products = [
            product("a", "Kettle", None),
            product("b", "kettle", Some("a")),
        ];
        assert_eq!(
            product_problem(&products, &product("a", "Kettle", Some("b"))),
            Some(ProductProblem::MergedIntoItself)
        );
        assert_eq!(
            product_problem(&products, &product("a", "Kettle", Some("a"))),
            Some(ProductProblem::MergedIntoItself)
        );
        assert_eq!(
            product_problem(&products, &product("b", "kettle", Some("a"))),
            None
        );
    }

    #[test]
    fn a_product_needs_a_name() {
        assert_eq!(
            product_problem(&[], &product("a", " ", None)),
            Some(ProductProblem::NoName)
        );
    }
}
