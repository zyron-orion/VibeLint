// Reviewed cyclomatic-complexity cases (threshold: strictly above 10).
export function simpleBool(a: boolean, b: boolean, c: boolean): boolean {
  return (a && b) || c;
}

export function condTernary(value: boolean): number {
  return value ? 1 : 0;
}

export function switchCases(command: string): number {
  switch (command) {
    case "start":
      return 1;
    case "stop":
      return 2;
    default:
      return 0;
  }
}

export function loopPoints(rows: number[]): number {
  let total = 0;
  for (let i = 0; i < rows.length; i++) {
    total += rows[i];
  }
  for (const row of rows) {
    total += row;
  }
  while (total > 100) {
    total -= 3;
  }
  do {
    total++;
  } while (total < 5);
  return total;
}

export function tryCatchPoints(text: string): number {
  try {
    if (text.length === 0) {
      return 0;
    }
    return Number.parseInt(text, 10);
  } catch (error) {
    return 1;
  }
}

export function nestedHelperOuter(value: number): number {
  function nestedHelper(value: number): number {
    if (value > 0) {
      return value;
    }
    return 0;
  }
  if (value > 5) {
    return nestedHelper(value);
  }
  return 0;
}

export function atLimit(n: number): number {
  let score = 0;
  if (n === 0) score += 1;
  if (n === 1) score += 1;
  if (n === 2) score += 1;
  if (n === 3) score += 1;
  if (n === 4) score += 1;
  if (n === 5) score += 1;
  if (n === 6) score += 1;
  if (n === 7) score += 1;
  if (n === 8) score += 1;
  return score;
}

export function overLimit(n: number): number {
  let score = 0;
  if (n === 0) score += 1;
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
