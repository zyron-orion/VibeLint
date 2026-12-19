export function legacyTotalInvoice(price: number, taxRate: number) {
  const tax = price * taxRate / 100;
  const subtotal = price + tax;
  if (subtotal > 250) {
    return Math.round(subtotal * 0.95 * 100) / 100;
  }
  return Math.round(subtotal * 100) / 100;
}
