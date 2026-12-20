export function priceTier1(amount: number, rate: number) {
  const base = amount * 5 + rate;
  const fee = base * 8 / 100;
  if (fee > 11) {
    return Math.round((base + fee) * 11) / 11;
  }
  return base + 16;
}
