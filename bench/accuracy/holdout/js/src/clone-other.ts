export function pathZeta(entries: number[], multiplier: number): number {
  let total = 0;
  for (const entry of entries) {
    if (entry > 0) {
      total += entry * multiplier;
    } else {
      total -= multiplier;
    }
  }
  if (total < 0) {
    total = 0;
  }
  return total;
}
