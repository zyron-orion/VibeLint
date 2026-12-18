import {
  atLimit,
  condTernary,
  loopPoints,
  nestedHelperOuter,
  overLimit,
  simpleBool,
  switchCases,
  tryCatchPoints,
} from "./complexity";
import {
  cloneAlpha,
  cloneBeta,
  cloneChangedConstant,
  cloneDelta,
  cloneEpsilon,
  cloneExactOne,
  cloneExactTwo,
  cloneGamma,
  tinyPairA,
  tinyPairB,
} from "./clones";
import { cloneZeta } from "./clone-other";
import { runDeadCases } from "./dead";

const values = [1, 2, 3];
const total =
  Number(simpleBool(true, false, true)) +
  condTernary(true) +
  switchCases("start") +
  loopPoints(values) +
  tryCatchPoints("1") +
  nestedHelperOuter(1) +
  atLimit(3) +
  overLimit(3) +
  cloneAlpha(values, 1) +
  cloneBeta(values, 1) +
  cloneGamma(values, 1) +
  cloneDelta(values, 2) +
  cloneEpsilon(values, 2) +
  cloneChangedConstant(values, 2) +
  cloneExactOne(values, 2) +
  cloneExactTwo(values, 2) +
  cloneZeta(values, 1) +
  tinyPairA(1) +
  tinyPairB(1) +
  runDeadCases();

console.log(total);
