<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import type { Product, ProductOp, ProductProblem } from '@/core'
import ConflictCard from '@/components/ConflictCard.vue'
import { productEditWording } from '@/conflicts'
import { lastedLabel, daysLabel } from '@/lifespan'
import { useItemsStore } from '@/stores/items'

const props = defineProps<{ id: string }>()
const items = useItemsStore()
const router = useRouter()

const history = computed(() => items.history(props.id))
const product = computed(() => history.value?.product)
const name = ref('')
const sameAs = ref<string | null>(null)

// Follows the product, also when it is renamed or merged elsewhere: the page is always the
// product's own, so separating a merged one leaves this one on screen.
watch(
  product,
  async (p) => {
    name.value = p?.name ?? ''
    if (p && p.id !== props.id) await router.replace(`/products/${p.id}`)
  },
  { immediate: true },
)

/** The other things this one could turn out to be the same as. */
const others = computed(() => items.choices.filter((p) => p.id !== product.value?.id))

const problemText: Record<ProductProblem, string> = {
  noName: 'Give it a name',
  mergedIntoItself: "It can't be the same as itself",
}
const renamed = computed<Product | undefined>(
  () => product.value && { ...product.value, name: name.value.trim() },
)
const problem = computed(() => (renamed.value ? items.problemWith(renamed.value) : undefined))

function rename() {
  if (renamed.value && !problem.value) items.saveProduct(renamed.value)
}

function merge() {
  if (!product.value || !sameAs.value) return
  items.saveProduct({ ...product.value, mergedInto: sameAs.value })
  sameAs.value = null
}

function separate(merged: Product) {
  items.saveProduct({ ...merged, mergedInto: undefined })
}

const choose = (productId: string, op: ProductOp) => items.chooseForProduct(productId, op)
</script>

<template>
  <v-card v-if="!history || !product" class="pa-6 text-center"> That isn't here any more. </v-card>
  <div v-else>
    <h1 class="text-h5 mb-1">{{ product.name }}</h1>
    <p class="text-medium-emphasis mb-4">
      {{
        history.averageLasted === undefined
          ? 'None finished yet'
          : `On average one lasts ${daysLabel(history.averageLasted)}`
      }}
    </p>

    <ConflictCard
      v-for="(conflict, n) in [product, ...history.merged].flatMap((p) =>
        items.productConflictsFor(p.id),
      )"
      :key="n"
      :conflict="conflict"
      :wording="(edit) => productEditWording(edit, items.productName)"
      @choose="(op) => choose(conflict.recordId, op)"
    />

    <v-list lines="two" bg-color="transparent" aria-label="Every one you've bought" class="mb-4">
      <v-list-item
        v-for="row in history.purchases"
        :key="row.item.id"
        :to="`/items/${row.item.id}`"
        :title="`Bought ${row.item.boughtOn}`"
      >
        <template #append>
          <v-chip :color="row.stillGoing ? 'primary' : undefined" variant="tonal">
            {{ lastedLabel(row) }}
          </v-chip>
        </template>
      </v-list-item>
    </v-list>

    <v-form class="mb-4" @submit.prevent="rename">
      <v-text-field v-model="name" label="Name" />
      <v-alert v-if="problem" type="warning" variant="tonal" class="mb-4">
        {{ problemText[problem] }}
      </v-alert>
      <v-btn
        type="submit"
        block
        variant="tonal"
        :disabled="!!problem || name.trim() === product.name"
      >
        Rename
      </v-btn>
    </v-form>

    <v-card v-if="others.length" variant="outlined" class="pa-4 mb-4">
      <p class="mb-3">Logged the same thing under another name? Put them together.</p>
      <v-autocomplete
        v-model="sameAs"
        :items="others"
        item-title="name"
        item-value="id"
        label="It's the same as"
      />
      <v-btn block color="primary" :disabled="!sameAs" @click="merge">Put together</v-btn>
    </v-card>

    <v-card v-if="history.merged.length" variant="tonal" class="pa-4">
      <p class="mb-2">Also logged as:</p>
      <div
        v-for="merged in history.merged"
        :key="merged.id"
        class="d-flex align-center justify-space-between"
      >
        <span>{{ merged.name }}</span>
        <v-btn variant="text" @click="separate(merged)">Separate</v-btn>
      </div>
    </v-card>
  </div>
</template>
