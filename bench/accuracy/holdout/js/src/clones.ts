// Holdout clone cases: renamed Type-2 clones, an exact Type-1 pair and negatives.
export function pathAlpha(records: number[], scale: number): number {
  let acc = 0;
  for (const record of records) {
    if (record > 0) {
      acc += record * scale;
    } else {
      acc -= scale;
    }
  }
  if (acc < 0) {
    acc = 0;
  }
  return acc;
}

export function pathBeta(values: number[], weight: number): number {
  let result = 0;
  for (const value of values) {
    if (value > 0) {
      result += value * weight;
    } else {
      result -= weight;
    }
  }
  if (result < 0) {
    result = 0;
  }
  return result;
}

export function pathGamma(values: number[], weight: number): number {
  let result = 0;
  for (const value of values) {
    if (value >= 0) {
      result += value * weight;
    } else {
      result -= weight;
    }
  }
  if (result < 0) {
    result = 0;
  }
  return result;
}

export function pathChangedLiteral(values: number[], weight: number): number {
  let result = 0;
  for (const value of values) {
    if (value > 0) {
      result += value * weight;
    } else {
      result -= weight;
    }
  }
  if (result < 1) {
    result = 0;
  }
  return result;
}

export function exactLeft(records: number[], width: number): number {
  let acc = 0;
  let idx = 0;
  while (idx < records.length) {
    const item = records[idx];
    if (item % 2 === 0) {
      acc += item * width;
    } else {
      acc -= item;
    }
    idx += 1;
  }
  if (acc < 0) {
    acc = 0;
  }
  return acc;
}

export function exactRight(records: number[], width: number): number {
  let acc = 0;
  let idx = 0;
  while (idx < records.length) {
    const item = records[idx];
    if (item % 2 === 0) {
      acc += item * width;
    } else {
      acc -= item;
    }
    idx += 1;
  }
  if (acc < 0) {
    acc = 0;
  }
  return acc;
}

export function tightLeft(items: number[]): number {
  return items[0] ?? 0;
}

export function tightRight(items: number[]): number {
  return items[0] ?? 0;
}
