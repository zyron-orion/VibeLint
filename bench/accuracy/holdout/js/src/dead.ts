export function unusedLocal(value: number): number {
  return value + 1;
}

export function usedLocal(value: number): number {
  return value * 2;
}

export function callbackLocal(value: number): number {
  return value + 3;
}

export function apply(value: number, fn: (v: number) => number): number {
  return fn(value);
}

export function selfLocal(n: number): number {
  if (n <= 0) {
    return 0;
  }
  return selfLocal(n - 1);
}

export function runDeadCases(n: number): number {
  return usedLocal(n) + apply(n, callbackLocal);
}
