import { beforeEach, describe, expect, it, vi } from 'vitest'
import { screen } from '@testing-library/dom'
import userEvent from '@testing-library/user-event'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { createVuetify } from 'vuetify'
import * as components from 'vuetify/components'
import * as directives from 'vuetify/directives'
import unstorageMemory from 'unstorage/drivers/memory'

import type { Account } from '@/account'
import App from '@/App.vue'
import { recordItemEdits, recordProductEdits, type ItemOp } from '@/core'
import { appendChanges, itemLog, productLog } from '@/data/repository'
import { routes } from '@/router'
import { useDriver } from '@/storage'
import { localDate } from '@/time'

// Stand-ins for Firebase: a fake account, and memory storage instead of the cloud.
const auth = vi.hoisted(() => ({ account: null as Account | null, signIn: () => {} }))
vi.mock('@/firebase', () => ({ isFirebaseConfigured: () => true }))
vi.mock('@/account', () => ({
  watchAccount: (onChange: (a: Account | null) => void) => {
    onChange(auth.account)
    auth.signIn = () => onChange((auth.account = { uid: 'u1', name: 'Test', email: null }))
    return () => {}
  },
  signInWithGoogle: async () => auth.signIn(),
  signOutOfAccount: async () => {},
}))
vi.mock('@/storage', async (original) => {
  const storage = await original<typeof import('@/storage')>()
  return { ...storage, useAccountStorage: () => {} }
})

// Each save made by these helpers gets its own moment, as on a real device.
let at = 0
const laptop = () => ({ at: ++at, device: 'laptop' })

/** Saves a product, as if logged earlier on another device. */
async function saveProduct(id: string, name: string) {
  await appendChanges(
    productLog,
    recordProductEdits([], id, [{ op: 'set', value: { field: 'name', value: name } }], laptop()),
  )
}

/** Saves a purchase of `product`, as if logged earlier on another device. */
async function savePurchase(id: string, product: string, boughtOn: string, endedOn?: string) {
  const edits: ItemOp[] = [
    { op: 'set', value: { field: 'name', value: product } },
    { op: 'set', value: { field: 'boughtOn', value: boughtOn } },
    { op: 'set', value: { field: 'product', value: product } },
  ]
  if (endedOn) edits.push({ op: 'set', value: { field: 'endedOn', value: endedOn } })
  await appendChanges(itemLog, recordItemEdits([], id, edits, laptop()))
}

async function openApp(path = '/') {
  const router = createRouter({ history: createMemoryHistory(), routes })
  await router.push(path)
  mount(App, {
    global: { plugins: [createPinia(), router, createVuetify({ components, directives })] },
    attachTo: document.body,
  })
  await flushPromises()
  return router
}

describe('the app', () => {
  beforeEach(() => {
    useDriver(unstorageMemory())
    auth.account = { uid: 'u1', name: 'Test', email: null }
  })

  it('asks a signed-out user to sign in first, then shows their list', async () => {
    auth.account = null
    await openApp()
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: /sign in with google/i }))
    await flushPromises()
    expect(await screen.findByText(/nothing here yet/i)).toBeInTheDocument()
  })

  it('opens on an empty list with one big button to add something', async () => {
    await openApp()
    expect(await screen.findByRole('link', { name: /add something/i })).toBeInTheDocument()
    expect(screen.getByText(/nothing here yet/i)).toBeInTheDocument()
  })

  it('shows a newly added item in the list, counting from the day it was bought', async () => {
    const router = await openApp('/items/new')
    const user = userEvent.setup()
    await user.type(await screen.findByLabelText('What is it?'), 'Kettle')
    await user.click(screen.getByRole('button', { name: 'Save' }))
    // The list screen loads lazily, so wait for it rather than for a fixed tick.
    expect(await screen.findByRole('list', { name: 'Your items' })).toHaveTextContent('Kettle')
    expect(router.currentRoute.value.path).toBe('/')
    expect(screen.getByText(`Bought ${localDate()}`)).toBeInTheDocument()
    expect(screen.getByText('0 days so far')).toBeInTheDocument()
  })

  it("won't save an item without a name", async () => {
    await openApp('/items/new')
    expect(await screen.findByRole('button', { name: 'Save' })).toBeDisabled()
  })

  it('asks which value to keep when an item was renamed on two devices', async () => {
    const added = recordItemEdits(
      [],
      'k',
      [
        { op: 'set', value: { field: 'name', value: 'Kettle' } },
        { op: 'set', value: { field: 'boughtOn', value: '2026-10-01' } },
      ],
      { at: 1, device: 'phone' },
    )
    const rename = (name: string, device: string, at: number) =>
      recordItemEdits(added, 'k', [{ op: 'set', value: { field: 'name', value: name } }], {
        at,
        device,
      })
    await appendChanges(itemLog, [
      ...added,
      ...rename('Red kettle', 'phone', 2),
      ...rename('Blue kettle', 'laptop', 3),
    ])

    const router = await openApp()
    expect(await screen.findByText(/changed on two devices at once/i)).toBeInTheDocument()

    await router.push('/items/k')
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'Red kettle' }))
    await flushPromises()
    expect(screen.queryByText(/which one is right/i)).not.toBeInTheDocument()
    expect(screen.getByLabelText('What is it?')).toHaveValue('Red kettle')
  })

  it('buying the same thing again shows how long the last one lasted', async () => {
    await saveProduct('kettle', 'Kettle')
    await savePurchase('old', 'kettle', '2025-01-01', '2025-03-02')

    await openApp('/items/new')
    const user = userEvent.setup()
    await user.type(await screen.findByLabelText('What is it?'), 'kettle')
    await user.click(screen.getByRole('button', { name: 'Save' }))

    expect(
      await screen.findByText(`Bought ${localDate()} · last one lasted 60 days`),
    ).toBeInTheDocument()
  })

  it('putting two names for the same thing together shows every purchase in one place', async () => {
    await saveProduct('a', 'Kettle')
    await saveProduct('b', 'Breville kettle')
    await savePurchase('one', 'a', '2025-01-01', '2025-01-31')
    await savePurchase('two', 'b', '2025-02-01', '2025-02-11')

    await openApp('/products/a')
    const user = userEvent.setup()
    await user.click(await screen.findByLabelText("It's the same as"))
    await user.click(await screen.findByText('Breville kettle', { selector: '.v-list-item-title' }))
    await user.click(screen.getByRole('button', { name: 'Put together' }))
    await flushPromises()

    expect(screen.getByRole('heading', { name: 'Breville kettle' })).toBeInTheDocument()
    expect(screen.getByText('On average one lasts 20 days')).toBeInTheDocument()
    expect(screen.getByText('Bought 2025-01-01')).toBeInTheDocument()
    expect(screen.getByText('Bought 2025-02-01')).toBeInTheDocument()

    await user.click(screen.getByRole('button', { name: 'Separate' }))
    await flushPromises()
    expect(screen.getByRole('heading', { name: 'Breville kettle' })).toBeInTheDocument()
    expect(screen.queryByText('Bought 2025-01-01')).not.toBeInTheDocument()
    expect(screen.getByText('Bought 2025-02-01')).toBeInTheDocument()
  })
})
