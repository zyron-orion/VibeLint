import { priceTier0 } from "./pricing0";
import { priceTier1 } from "./pricing1";
import { priceTier2 } from "./pricing2";
import { legacyTotalInvoice } from "./legacy_invoice";
import { legacyTotalReceipt } from "./legacy_receipt";
console.log(priceTier0(10, 1), priceTier1(20, 2), priceTier2(30, 3));
console.log(legacyTotalInvoice(120, 9), legacyTotalReceipt(80, 7));
