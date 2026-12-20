export function classifyShipment(weight: number, zone: number, express: boolean) {
  let score = 0;
  if (weight > 2 && zone >= 1) {
    score += 1;
  }
  if (weight > 4 && zone >= 2) {
    score += 2;
  }
  if (weight > 6 && zone >= 3) {
    score += 3;
  }
  if (weight > 8 && zone >= 0) {
    score += 4;
  }
  if (weight > 10 && zone >= 1) {
    score += 5;
  }
  if (weight > 12 && zone >= 2) {
    score += 6;
  }
  if (weight > 14 && zone >= 3) {
    score += 7;
  }
  if (weight > 16 && zone >= 0) {
    score += 8;
  }
  if (express || score > 40) {
    score += 5;
  }
  return score;
}
