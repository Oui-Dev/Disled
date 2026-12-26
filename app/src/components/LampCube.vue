<!--
  SPDX-License-Identifier: GPL-3.0-or-later
  SPDX-FileCopyrightText: 2026 The Disled contributors

  The lamp as the logo shows it.
-->
<script setup lang="ts">
import { useId } from 'vue';

defineProps<{
  /** Null for a lamp that is off or absent. */
  color: string | null;
  size: number;
}>();

const id = useId();
</script>

<template>
  <svg
    aria-hidden="true"
    viewBox="0 0 101 102"
    :width="size"
    :height="size"
    class="shrink-0"
    :class="{ 'text-(--ui-color-neutral-300) dark:text-(--ui-color-neutral-600)': !color }"
    :style="
      color && {
        color,
        filter: `drop-shadow(0 0 ${size / 7}px color-mix(in srgb, currentColor 60%, transparent))`,
      }
    "
  >
    <defs>
      <clipPath :id="`${id}-outline`">
        <path
          d="M46.5 5.9 13.5 24.9Q9.5 27.2 9.5 31.8V70.2Q9.5 74.8 13.5 77.1L46.5 96.1Q50.5 98.4 54.5 96.1L87.5 77.1Q91.5 74.8 91.5 70.2V31.8Q91.5 27.2 87.5 24.9L54.5 5.9Q50.5 3.6 46.5 5.9Z"
        />
      </clipPath>
      <linearGradient :id="`${id}-left`" x2="0" y2="1">
        <stop stop-color="white" stop-opacity="0.24" />
        <stop offset="1" stop-color="white" stop-opacity="0" />
      </linearGradient>
      <linearGradient :id="`${id}-right`" x2="0" y2="1">
        <stop stop-opacity="0.03" />
        <stop offset="1" stop-opacity="0.16" />
      </linearGradient>
    </defs>
    <g :clip-path="`url(#${id}-outline)`">
      <path d="M0 0H101V102H0Z" fill="currentColor" />
      <path d="M0 0H101V22L50.5 51 0 22Z" fill="white" fill-opacity="0.44" />
      <path d="M0 22 50.5 51V102H0Z" :fill="`url(#${id}-left)`" />
      <path d="M101 22 50.5 51V102H101Z" :fill="`url(#${id}-right)`" />
      <path d="M0 56 50.5 85V102H0Z" fill="#1d1f22" />
      <path d="M101 56 50.5 85V102H101Z" fill="#101113" />
    </g>
  </svg>
</template>
