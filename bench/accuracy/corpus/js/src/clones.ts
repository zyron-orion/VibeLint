// Reviewed duplicate and near-duplicate function cases.
export function cloneAlpha(items: number[], limit: number): number {
  let total = 0;
  let kept = 0;
  for (const item of items) {
    if (item > limit) {
      total += item;
      kept++;
    } else {
      total -= item;
    }
  }
  if (kept === 0) {
    return 0;
  }
  return total + kept;
}

export function cloneBeta(records: number[], cap: number): number {
  let accum = 0;
  let count = 0;
  for (const record of records) {
    if (record > cap) {
      accum += record;
      count++;
    } else {
      accum -= record;
    }
  }
  if (count === 0) {
    return 0;
  }
  return accum + count;
}

export function cloneGamma(records: number[], cap: number): number {
  let accum = 0;
  let count = 0;
  for (const record of records) {
    if (record >= cap) {
      accum += record;
      count++;
    } else {
      accum -= record;
    }
  }
  if (count === 0) {
    return 0;
  }
  return accum + count;
}

export function cloneDelta(values: number[], floor: number): number {
  let best = 0;
  let hits = 0;
  for (const value of values) {
    if (value < floor) {
      best += floor - value;
      hits++;
    } else {
      best += value - floor;
    }
  }
  if (hits > 3) {
    return best * 2;
  }
  return best;
}

export function cloneEpsilon(numbers: number[], baseline: number): number {
  let result = 0;
  let matches = 0;
  for (const number of numbers) {
    if (number < baseline) {
      result += baseline - number;
      matches++;
    } else {
      result += number - baseline;
    }
  }
  if (matches > 3) {
    return result * 2;
  }
  return result;
}

export function cloneChangedConstant(numbers: number[], baseline: number): number {
  let result = 0;
  let matches = 0;
  for (const number of numbers) {
    if (number < baseline) {
      result += baseline - number;
      matches++;
    } else {
      result += number - baseline;
    }
  }
  if (matches > 4) {
    return result * 2;
  }
  return result;
}

export function cloneExactOne(rows: number[], factor: number): number {
  let total = 0;
  let index = 0;
  while (index < rows.length) {
    const value = rows[index];
    if (value % 2 === 0) {
      total += value * factor;
    } else {
      total -= value;
    }
    index++;
  }
  if (total < 0) {
    total = 0;
  }
  return total;
}

export function cloneExactTwo(rows: number[], factor: number): number {
  let total = 0;
  let index = 0;
  while (index < rows.length) {
    const value = rows[index];
    if (value % 2 === 0) {
      total += value * factor;
    } else {
      total -= value;
    }
    index++;
  }
  if (total < 0) {
    total = 0;
  }
  return total;
}

export function tinyPairA(value: number): number {
  return value + 1;
}

export function tinyPairB(other: number): number {
  return other + 1;
}
