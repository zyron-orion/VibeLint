export function total(price: number, rate: number) {
  const fee = price * rate / 100;
  const subtotal = price + fee;
  return Math.round(subtotal * 100) / 100;
}
