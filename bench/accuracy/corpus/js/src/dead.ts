// Reviewed unused-symbol cases (non-exported functions).
function unusedLocal(): number {
  return 1;
}

function usedLocal(): number {
  return 2;
}

function callbackLocal(value: number): number {
  return value * 3;
}

function apply(fn: (value: number) => number, value: number): number {
  return fn(value);
}

function selfLocal(n: number): number {
  if (n <= 0) {
    return 0;
  }
  return selfLocal(n - 1);
}

export function runDeadCases(): number {
  return usedLocal() + apply(callbackLocal, 4);
}
