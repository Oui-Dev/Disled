// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

import { useOverlay } from '@nuxt/ui/composables';
import ConfirmModal from '@/components/ConfirmModal.vue';

/** Asks a question over the window. Cancel, Escape and a click outside answer no. */
export function useConfirm() {
  const overlay = useOverlay();
  return async (question: InstanceType<typeof ConfirmModal>['$props']): Promise<boolean> => {
    const modal = overlay.create(ConfirmModal, { destroyOnClose: true });
    return (await modal.open(question)) === true;
  };
}
