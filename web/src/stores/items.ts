import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

import {
  itemEdits,
  itemRows,
  ledger,
  productChoices,
  productEdits,
  productHistory,
  productLedger,
  productNamed,
  productProblem,
  recordItemEdits,
  recordProductEdits,
  type Item,
  type ItemOp,
  type Product,
  type ProductOp,
} from '@/core'
import { deviceId, itemLog, productLog } from '@/data/repository'
import type { IsoDate } from '@/data/schema'
import { localDate } from '@/time'
import { followLog } from './changeLog'

export const useItemsStore = defineStore('items', () => {
  /** The change logs; everything else is worked out from them. */
  const itemChanges = followLog(itemLog)
  const productChanges = followLog(productLog)
  const device = ref('')
  let lastAt = 0
  const loaded = ref(false)
  const loadError = ref<string | null>(null)
  const saveError = ref<string | null>(null)
  // The current day; refreshed whenever the list opens.
  const today = ref<IsoDate>(localDate())

  const current = computed(() => ledger(itemChanges.changes.value))
  const products = computed(() => productLedger(productChanges.changes.value))
  const rows = computed(() => itemRows(current.value.items, products.value.products, today.value))
  const conflicts = computed(() => current.value.conflicts)
  const productConflicts = computed(() => products.value.conflicts)
  /** One entry per real-world thing, by name: what a purchase can be of. */
  const choices = computed(() => productChoices(products.value.products))

  async function load() {
    loaded.value = false
    loadError.value = null
    try {
      device.value = await deviceId()
      await Promise.all([itemChanges.load(), productChanges.load()])
      loaded.value = true
    } catch (e) {
      loadError.value = e instanceof Error ? e.message : String(e)
    }
  }

  /** Forgets the list and stops following it, e.g. after signing out. */
  async function clear() {
    await Promise.all([itemChanges.clear(), productChanges.clear()])
    loaded.value = false
  }

  /** When and where the next edits are made. */
  function stamp() {
    // Strictly increasing, so two edits in the same millisecond still get distinct ids.
    lastAt = Math.max(Date.now(), lastAt + 1)
    return { at: lastAt, device: device.value }
  }

  // The list changes at once; the save finishes in the background. Offline, the cloud
  // only confirms a save once the phone is back online.
  function saving(save: Promise<void>) {
    save.then(
      () => (saveError.value = null),
      (e: unknown) => (saveError.value = e instanceof Error ? e.message : String(e)),
    )
  }

  function apply(itemId: string, edits: ItemOp[]) {
    if (edits.length === 0) return
    saving(itemChanges.add(recordItemEdits(itemChanges.changes.value, itemId, edits, stamp())))
  }

  function applyToProduct(productId: string, edits: ProductOp[]) {
    if (edits.length === 0) return
    saving(
      productChanges.add(
        recordProductEdits(productChanges.changes.value, productId, edits, stamp()),
      ),
    )
  }

  const refreshToday = () => (today.value = localDate())
  const find = (id: string) => current.value.items.find((i) => i.id === id)
  const conflictsFor = (id: string) => conflicts.value.filter((c) => c.recordId === id)
  const findProduct = (id: string) => products.value.products.find((p) => p.id === id)
  /** What stops `product` being saved as it is, if anything. */
  const problemWith = (product: Product) => productProblem(products.value.products, product)
  /** What a product is called now, following merges. */
  const productName = (id: string) =>
    history(id)?.product.name ?? findProduct(id)?.name ?? 'Something no longer here'
  const productConflictsFor = (id: string) =>
    productConflicts.value.filter((c) => c.recordId === id)
  const history = (productId: string) =>
    productHistory(productId, products.value.products, current.value.items, today.value)

  /** The product called `name`, made now if there isn't one yet. */
  function productCalled(name: string): string {
    const known = productNamed(products.value.products, name)
    if (known) return known
    const made: Product = { id: crypto.randomUUID(), name }
    applyToProduct(made.id, productEdits(undefined, made))
    return made.id
  }

  /**
   * Adds a new item, or records what changed in an existing one. Its name says which
   * product it is a purchase of: one already called that, or a new one.
   */
  const save = (item: Item) =>
    apply(item.id, itemEdits(find(item.id), { ...item, product: productCalled(item.name) }))
  const remove = (id: string) => apply(id, [{ op: 'deleted', value: true }])
  /** Settles a conflict by recording the chosen value as the newest edit. */
  const choose = (itemId: string, op: ItemOp) => apply(itemId, [op])

  /** Renames, merges or separates a product. */
  const saveProduct = (product: Product) =>
    applyToProduct(product.id, productEdits(findProduct(product.id), product))
  const chooseForProduct = (productId: string, op: ProductOp) => applyToProduct(productId, [op])

  return {
    loaded,
    loadError,
    saveError,
    today,
    rows,
    conflicts,
    productConflicts,
    choices,
    load,
    clear,
    refreshToday,
    find,
    conflictsFor,
    findProduct,
    productName,
    problemWith,
    productConflictsFor,
    history,
    save,
    remove,
    choose,
    saveProduct,
    chooseForProduct,
  }
})
