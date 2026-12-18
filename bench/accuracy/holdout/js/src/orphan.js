import { helper } from "./orphan-child.js";

export function orphanEntry(value) {
  return helper(value) + 1;
}
