// Holdout complexity cases (threshold strictly above 10).
export function ternaryChoice(flag: boolean): string {
  return flag ? "a" : "b";
}

export function loopAndBranch(values: number[]): number {
  let acc = 0;
  for (const value of values) {
    if (value > 0) {
      acc += value;
    }
  }
  while (acc > 100) {
    acc -= 2;
  }
  return acc;
}

export function boundaryAtLimit(n: number): number {
  let score = 0;
  if (n === 1) score += 1;
  if (n === 2) score += 1;
  if (n === 3) score += 1;
  if (n === 4) score += 1;
  if (n === 5) score += 1;
  if (n === 6) score += 1;
  if (n === 7) score += 1;
  if (n === 8) score += 1;
  if (n === 9) score += 1;
  return score;
}

export function boundaryOverLimit(n: number): number {
  let score = 0;
  if (n === 1) score += 1;
  if (n === 2) score += 1;
  if (n === 3) score += 1;
  if (n === 4) score += 1;
  if (n === 5) score += 1;
  if (n === 6) score += 1;
  if (n === 7) score += 1;
  if (n === 8) score += 1;
  if (n === 9) score += 1;
  if (n === 10) score += 1;
  return score;
}
