import { priceTier0 } from "./pricing0";
import { priceTier1 } from "./pricing1";
import { priceTier2 } from "./pricing2";
import { classifyShipment } from "./shipping_rules";
console.log(priceTier0(10, 1), priceTier1(20, 2), priceTier2(30, 3));
console.log(classifyShipment(12, 2, false));
