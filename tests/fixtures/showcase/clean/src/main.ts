import { priceTier0 } from "./pricing0";
import { priceTier1 } from "./pricing1";
import { priceTier2 } from "./pricing2";
const totals = [
  priceTier0(7, 1),
  priceTier1(20, 3),
  priceTier2(33, 5),
];
console.log(totals.reduce((sum, value) => sum + value, 0));
