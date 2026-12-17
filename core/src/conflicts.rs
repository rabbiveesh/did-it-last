//! What the user has to settle when two devices disagreed about a record, for any kind of
//! record in the change log.

use serde::{Deserialize, Serialize};
use tsify::Tsify;

use change_graph::{Change, Edit, Merged, Record};

/// Something the user has to settle because two devices disagreed.
#[derive(Tsify, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Conflict<C> {
    /// The same field was changed on two devices; `options` are the competing changes,
    /// newest first. The record shows the first until the user picks.
    #[serde(rename_all = "camelCase")]
    Field { record_id: String, options: Vec<C> },
    /// One device deleted the record while another was still changing (or restoring) it.
    /// The record stays until the user decides.
    #[serde(rename_all = "camelCase")]
    DeletedWhileEdited { record_id: String },
}

/// A merged record's conflicts, each competing change wrapped by `wrap`, and whether the
/// record is still shown (not deleted, or deleted while a keep-or-delete call waits).
pub fn conflicts<R: Record, C>(
    merged: Merged<R>,
    wrap: impl Fn(Change<R::Edit>) -> C,
) -> (R, Vec<Conflict<C>>, bool) {
    let mut found = Vec::new();
    let mut keep_or_delete = merged.deleted_while_edited;
    for options in merged.clashes {
        if options.iter().any(|c| matches!(c.edit, Edit::Deleted(_))) {
            // Deleted on one device, restored on another: the same keep-or-delete call.
            keep_or_delete = true;
        } else {
            found.push(Conflict::Field {
                record_id: merged.id.clone(),
                options: options.into_iter().map(&wrap).collect(),
            });
        }
    }
    if keep_or_delete {
        found.push(Conflict::DeletedWhileEdited {
            record_id: merged.id.clone(),
        });
    }
    let shown = !merged.deleted || keep_or_delete;
    (merged.record, found, shown)
}
