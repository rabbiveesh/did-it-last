// The shape of what the app stores. Nothing current is stored as such: each kind of record
// is its own change log, and the Rust core folds it. Bump a kind's format and add a step to
// migrations.ts whenever its stored change format changes.
import type { ItemChange, ProductChange } from '@/core'

/** v2: an item can name the product it is a purchase of. */
export const ITEM_FORMAT = 2
export const PRODUCT_FORMAT = 1

/** Dates are local calendar days, `YYYY-MM-DD`. */
export type IsoDate = string

/** One change as stored: its format version, so any version of the app can read it. */
export type StoredChange<C> = { v: number; change: C }

export type StoredItemChange = StoredChange<ItemChange>
export type StoredProductChange = StoredChange<ProductChange>
