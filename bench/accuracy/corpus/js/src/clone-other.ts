// Cross-file duplicate member for the clone group.
export function cloneZeta(entries: number[], bound: number): number {
  let sumValue = 0;
  let keptValue = 0;
  for (const entry of entries) {
    if (entry > bound) {
      sumValue += entry;
      keptValue++;
    } else {
      sumValue -= entry;
    }
  }
  if (keptValue === 0) {
    return 0;
  }
  return sumValue + keptValue;
}
