import { boundaryAtLimit, boundaryOverLimit, ternaryChoice, loopAndBranch } from "./complexity";
import {
  pathAlpha,
  pathBeta,
  pathZeta,
  pathGamma,
  pathChangedLiteral,
  exactLeft,
  exactRight,
  tightLeft,
  tightRight,
} from "./clones";
import { unusedLocal, usedLocal, callbackLocal, apply, selfLocal, runDeadCases } from "./dead";

console.log(
  boundaryAtLimit(1),
  boundaryOverLimit(1),
  ternaryChoice(true),
  loopAndBranch(2),
  pathAlpha([1], 2),
  pathBeta([1], 2),
  pathZeta([1], 2),
  pathGamma([1], 2),
  pathChangedLiteral([1], 2),
  exactLeft([1], 2),
  exactRight([1], 2),
  tightLeft([1]),
  tightRight([1]),
  usedLocal(1),
  callbackLocal(1),
  apply(1, callbackLocal),
  runDeadCases(1),
);
void unusedLocal;
void selfLocal;
