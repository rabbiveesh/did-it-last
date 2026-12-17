import type { ItemChange, ProductChange } from '@/core'
import { ITEM_FORMAT, PRODUCT_FORMAT, type StoredChange } from './schema'

type Change = Record<string, unknown>
/** One step per version: steps[n] upgrades a stored change from version n to n + 1. */
type Steps = Record<number, (change: Change) => Change>

const itemSteps: Steps = {
  // v2 only added the `product` field: every v1 change is a valid v2 change.
  1: (change) => change,
}

const productSteps: Steps = {
  // None yet: v1 is the first version.
}

export class UnsupportedDataError extends Error {}

/** Upgrades one stored change of any known version to format `current`. */
function migrate(raw: unknown, current: number, steps: Steps): Change {
  const stored = raw as Partial<StoredChange<unknown>> | null
  if (typeof stored?.v !== 'number' || typeof stored.change !== 'object') {
    throw new UnsupportedDataError('A saved change has no version number')
  }
  if (stored.v > current) {
    throw new UnsupportedDataError(
      `Some changes were saved by a newer version of the app (v${stored.v}); please update the app`,
    )
  }
  let change = stored.change as Change
  for (let v = stored.v; v < current; v++) {
    const step = steps[v]
    if (!step) throw new UnsupportedDataError(`No migration from v${v}`)
    change = step(change)
  }
  return change
}

export const migrateItemChange = (raw: unknown) =>
  migrate(raw, ITEM_FORMAT, itemSteps) as unknown as ItemChange

export const migrateProductChange = (raw: unknown) =>
  migrate(raw, PRODUCT_FORMAT, productSteps) as unknown as ProductChange
