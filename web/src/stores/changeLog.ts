// One change log as the app holds it: everything loaded from storage, plus whatever is
// saved from now on, here or on another device.
import type { Unwatch } from 'unstorage'
import { ref, type Ref } from 'vue'

import { appendChanges, loadChanges, watchChanges, type Log } from '@/data/repository'

export function followLog<C extends { id: string }>(log: Log<C>) {
  const changes = ref([]) as Ref<C[]>
  let unwatch: Unwatch | undefined

  /** Adds a change from storage unless it is already in the log. */
  function receive(change: C) {
    if (!changes.value.some((c) => c.id === change.id)) {
      changes.value = [...changes.value, change]
    }
  }

  async function load() {
    await unwatch?.()
    changes.value = []
    // Watch first, so a change saved elsewhere during the load is not missed.
    unwatch = await watchChanges(log, receive)
    const saved = await loadChanges(log)
    const ids = new Set(saved.map((c) => c.id))
    changes.value = [...saved, ...changes.value.filter((c) => !ids.has(c.id))]
  }

  /** Forgets the log and stops following it. */
  async function clear() {
    await unwatch?.()
    unwatch = undefined
    changes.value = []
  }

  /** Shows `added` at once and saves it; the returned promise settles when it is saved. */
  function add(added: C[]): Promise<void> {
    changes.value = [...changes.value, ...added]
    return appendChanges(log, added)
  }

  return { changes, load, clear, add }
}
