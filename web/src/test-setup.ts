// Global test setup, loaded through `setupFiles` in vitest.config.ts.
import '@testing-library/jest-dom/vitest'
import { enableAutoUnmount } from '@vue/test-utils'
import { afterEach } from 'vitest'

// jsdom lacks a few browser APIs that Vuetify uses.
class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}
globalThis.ResizeObserver ??= ResizeObserverStub as unknown as typeof ResizeObserver
// Menus (a combobox's suggestions) place themselves against the visual viewport.
if (typeof window !== 'undefined') {
  globalThis.visualViewport ??= Object.assign(new EventTarget(), {
    width: window.innerWidth,
    height: window.innerHeight,
    offsetLeft: 0,
    offsetTop: 0,
    pageLeft: 0,
    pageTop: 0,
    scale: 1,
    onresize: null,
    onscroll: null,
    onscrollend: null,
  }) as unknown as VisualViewport
}

// Unmount whatever a test mounted, then drop what Vuetify left in the body
// (the overlay container that dialogs teleport into).
enableAutoUnmount(afterEach)
afterEach(() => {
  // Tests that run in plain Node (the Firestore emulator ones) have no document.
  if (typeof document !== 'undefined') document.body.innerHTML = ''
})
