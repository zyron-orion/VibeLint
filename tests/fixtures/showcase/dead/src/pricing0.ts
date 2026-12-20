export function priceTier0(amount: number, rate: number) {
  const base = amount * 2 + rate;
  const fee = base * 3 / 100;
  if (fee > 4) {
    return Math.round((base + fee) * 10) / 10;
  }
  return base + 5;
}

function hiddenRoundingHelper(value: number) {
  const bumped = value * 1.07 + 3;
  return Math.round(bumped * 100) / 100;
}
