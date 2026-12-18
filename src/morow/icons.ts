import type { MorowIconId } from './settings';

export type MorowIconVariant = {
  id: MorowIconId;
  name: string;
  asset: string;
  colors: [string, string];
};

export const MOROW_ICON_VARIANTS: MorowIconVariant[] = [
  {
    id: 'morow',
    name: 'Morow',
    asset: 'morow',
    colors: ['#3D6BE0', '#22409A'],
  },
  {
    id: 'night',
    name: 'Morow Night',
    asset: 'night',
    colors: ['#242B3D', '#0D1017'],
  },
  {
    id: 'gold',
    name: 'Morow Gold',
    asset: 'gold',
    colors: ['#F2D36B', '#C9992A'],
  },
  {
    id: 'coral',
    name: 'Morow Coral',
    asset: 'coral',
    colors: ['#FF8A7A', '#D95555'],
  },
];

export function getMorowIconVariant(id: string) {
  return MOROW_ICON_VARIANTS.find((variant) => variant.id === id) || MOROW_ICON_VARIANTS[0];
}