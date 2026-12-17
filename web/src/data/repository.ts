// Reads and appends the change logs through the storage module. Each kind of record has
// its own log, and each change is its own entry (`<prefix>:<id>`) that is never rewritten,
// so devices syncing later can't clobber each other: they only add entries.
import type { Unwatch } from 'unstorage'

import type { ItemChange, ProductChange } from '@/core'
import { getDeviceStorage, getStorage } from '@/storage'
import { migrateItemChange, migrateProductChange } from './migrations'
import { ITEM_FORMAT, PRODUCT_FORMAT } from './schema'

/** Where one kind of change is kept, and how to read it back in the current format. */
export type Log<C> = {
  prefix: string
  format: number
  migrate: (stored: unknown) => C
}

/** Items keep the `changes` prefix they had before there were other kinds. */
export const itemLog: Log<ItemChange> = {
  prefix: 'changes',
  format: ITEM_FORMAT,
  migrate: migrateItemChange,
}

export const productLog: Log<ProductChange> = {
  prefix: 'products',
  format: PRODUCT_FORMAT,
  migrate: migrateProductChange,
}

const DEVICE_ID = 'device-id'

/** Every change saved to `log` so far, in the current format. */
export async function loadChanges<C>(log: Log<C>): Promise<C[]> {
  const storage = getStorage()
  const keys = await storage.getKeys(log.prefix)
  return (await storage.getItems(keys)).map((entry) => log.migrate(entry.value))
}

/**
 * Calls `onAdded` with each change saved to `log` from now on, from this device or another
 * one. Returns a function that stops watching.
 */
export async function watchChanges<C>(log: Log<C>, onAdded: (change: C) => void): Promise<Unwatch> {
  const storage = getStorage()
  return storage.watch(async (event, key) => {
    if (event !== 'update' || !key.startsWith(`${log.prefix}:`)) return
    const stored = await storage.getItem(key)
    if (stored != null) onAdded(log.migrate(stored))
  })
}

export async function appendChanges<C extends { id: string }>(
  log: Log<C>,
  changes: C[],
): Promise<void> {
  await getStorage().setItems(
    changes.map((change) => ({
      key: `${log.prefix}:${change.id}`,
      value: JSON.parse(JSON.stringify({ v: log.format, change })),
    })),
  )
}

/** This browser's own id, which marks the changes made here. Made on first use. */
export async function deviceId(): Promise<string> {
  const storage = getDeviceStorage()
  const saved = await storage.getItem<string>(DEVICE_ID)
  if (saved) return saved
  const id = crypto.randomUUID()
  await storage.setItem(DEVICE_ID, id)
  return id
}
