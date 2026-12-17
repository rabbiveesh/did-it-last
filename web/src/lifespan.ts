// How the app words lifespans.
import type { ItemRow } from '@/core'

const days = new Intl.NumberFormat('en', { style: 'unit', unit: 'day', unitDisplay: 'long' })

export const daysLabel = (n: number) => days.format(n)

export function lastedLabel(row: ItemRow): string {
  const n = daysLabel(row.daysLasted)
  return row.stillGoing ? `${n} so far` : `Lasted ${n}`
}

/** What the list says under an item: when it was bought, and how the last one did. */
export function boughtLabel(row: ItemRow): string {
  const bought = `Bought ${row.item.boughtOn}`
  return row.previousLasted === undefined
    ? bought
    : `${bought} · last one lasted ${daysLabel(row.previousLasted)}`
}
