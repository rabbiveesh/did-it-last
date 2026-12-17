// How a conflict is worded for the user.
import type { ItemEdit, ProductEdit } from '@/core'

/** One competing value, as a conflict card shows it. */
export type Wording = { field: string; value: string }

export function itemEditWording(edit: ItemEdit, productName: (id: string) => string): Wording {
  switch (edit.field) {
    case 'name':
      return { field: 'Name', value: edit.value }
    case 'boughtOn':
      return { field: 'Bought on', value: edit.value }
    case 'endedOn':
      return { field: 'Done on', value: edit.value ?? 'Still going' }
    case 'product':
      return { field: 'What it is', value: edit.value ? productName(edit.value) : 'Nothing' }
  }
}

export function productEditWording(
  edit: ProductEdit,
  productName: (id: string) => string,
): Wording {
  switch (edit.field) {
    case 'name':
      return { field: 'Name', value: edit.value }
    case 'mergedInto':
      return {
        field: 'Same as',
        value: edit.value ? productName(edit.value) : 'Nothing else',
      }
  }
}
