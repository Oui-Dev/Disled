<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  The hues across and the vividness upwards, in the colors of the lamp (src/utils/color.ts).
-->
<script setup lang="ts">
import { type Color, ColorAreaArea, ColorAreaRoot, ColorAreaThumb, type HSBColor } from 'reka-ui';
import { type ComponentPublicInstance, computed, shallowRef, useTemplateRef, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { Xy } from '@/bindings/Xy';
import { useLampStore } from '@/stores/lamp';
import { cssOf, HUES, paintSquare, pointOf, sameXy, xyOf } from '@/utils/color';

const xy = defineModel<Xy>({ required: true });

const { t, n } = useI18n();
const lamp = useLampStore();
/** Stays the same object while its values do, since every STATE brings a new copy. */
const gamut = computed<typeof lamp.gamut>((former) =>
  JSON.stringify(former) === JSON.stringify(lamp.gamut) && former ? former : lamp.gamut,
);

/** The thumb, at full brightness, as HSB: Reka's axes, hue and saturation. */
const thumb = shallowRef<HSBColor>({ space: 'hsb', h: 0, s: 0, b: 100, alpha: 1 });

// A shade that comes from elsewhere moves the thumb to the nearest point, and stays as it is.
watch(
  [xy, gamut],
  () => {
    const { h, s } = thumb.value;
    if (!sameXy(xyOf(gamut.value, h, s), xy.value)) {
      const point = pointOf(gamut.value, xy.value, h);
      thumb.value = { ...thumb.value, h: point.hue, s: point.vividness };
    }
  },
  { immediate: true },
);

/** Reka gives the axes as the hue and the saturation of HSL. The right edge, 360, is hue 0. */
function move(color: Color): void {
  // Never RGB, for a hue and a saturation.
  if (color.space === 'rgb') {
    return;
  }
  const h = Math.round(color.h) % HUES;
  const s = Math.round(color.s);
  thumb.value = { ...thumb.value, h, s };
  xy.value = xyOf(gamut.value, h, s);
}

/** What screen readers say of the thumb, as "Hue 210 degrees, vividness 60%". */
const valueText = computed(() =>
  t('colors.square.value', {
    hue: n(thumb.value.h, 'degrees'),
    vivid: n(thumb.value.s / 100, 'percent'),
  }),
);

const canvas = useTemplateRef<HTMLCanvasElement>('canvas');
watch([canvas, gamut], () => canvas.value && paintSquare(canvas.value, gamut.value));

const handle = useTemplateRef<ComponentPublicInstance>('handle');
defineExpose({ focus: () => handle.value?.$el.focus() });
</script>

<template>
  <!-- Reka's screen-reader texts are English: the attributes set here
       replace them. The square is ours, a canvas under the thumb: the
       colors of the lamp, whose gamut Reka does not know. -->
  <ColorAreaRoot :model-value="thumb" x-channel="hue" y-channel="saturation" @update:color="move">
    <ColorAreaArea
      :aria-roledescription="t('colors.square.role')"
      class="ring-accented relative h-42 rounded-lg ring select-none"
    >
      <canvas
        ref="canvas"
        aria-hidden="true"
        class="pointer-events-none absolute inset-0 size-full rounded-lg"
      />
      <!-- A white ring with a dark line shows on every point, in both themes. -->
      <ColorAreaThumb
        ref="handle"
        :aria-roledescription="t('colors.square.thumb')"
        :aria-label="t('colors.square.label')"
        :aria-valuetext="valueText"
        class="focus-visible:ring-offset-bg focus-visible:ring-inverted size-5 rounded-full border-3 border-white shadow-[0_0_0_1px_rgb(0_0_0/0.45)] focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:outline-hidden"
        :style="{ background: cssOf(xy) }"
      />
    </ColorAreaArea>
  </ColorAreaRoot>
</template>
