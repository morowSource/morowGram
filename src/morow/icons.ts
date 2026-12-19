import type { MorowIconId } from './settings';

import iconVariants from './iconVariants.json';

export type MorowIconVariant = {
  id: MorowIconId;
  name: string;
  asset: string;
  colors: [string, string];
  foreground: string;
};

export const MOROW_ICON_VARIANTS: MorowIconVariant[] = (iconVariants as Omit<MorowIconVariant, 'asset'>[])
  .map((variant) => ({
    ...variant,
    asset: variant.id,
  }));

export function getMorowIconVariant(id: string) {
  return MOROW_ICON_VARIANTS.find((variant) => variant.id === id) || MOROW_ICON_VARIANTS[0];
}
