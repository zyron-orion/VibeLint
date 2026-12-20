export function buildLegacyReport(rows: number[], factor: number) {
  const scaled = rows.map((value) => value * factor);
  const total = scaled.reduce((sum, value) => sum + value, 0);
  return { rows: scaled.length, total };
}
