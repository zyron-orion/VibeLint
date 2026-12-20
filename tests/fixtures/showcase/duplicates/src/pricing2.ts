export function priceTier2(amount: number, rate: number) {
  const base = amount * 8 + rate;
  const fee = base * 13 / 100;
  if (fee > 18) {
    return Math.round((base + fee) * 12) / 12;
  }
  return base + 27;
}
