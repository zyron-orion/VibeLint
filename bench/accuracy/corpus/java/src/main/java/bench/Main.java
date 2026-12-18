package bench;

public class Main {
    public static void main(String[] args) {
        int total = 0;
        total += Complexity.oneIf(1);
        total += Complexity.switchCases("a");
        total += Complexity.switchNestedIf(1);
        total += Complexity.switchArrow(1);
        total += Complexity.switchExprAssign(1);
        total += Complexity.loops(3);
        total += Complexity.boolOps(true, true, false) ? 1 : 0;
        total += Complexity.ternary(1);
        total += Complexity.tryCatch("1");
        total += Complexity.lambdaInside(1, null);
        total += Complexity.anonymousClass(1);
        total += Complexity.nestedSwitch(1);
        total += Complexity.atLimit(3);
        total += Complexity.overLimit(3);
        int[] values = {1, 2, 3};
        total += Clones.cloneAlpha(values, 1);
        total += Clones.cloneBeta(values, 1);
        total += Clones.cloneGamma(values, 1);
        total += Clones.cloneDelta(values, 2);
        total += Clones.cloneEpsilon(values, 2);
        total += Clones.cloneChangedConstant(values, 2);
        total += Clones.cloneExactOne(values, 2);
        total += Clones.cloneExactTwo(values, 2);
        total += Clones.tinyPairA(1);
        total += Clones.tinyPairB(1);
        total += CloneOther.cloneZeta(values, 1);
        total += DeadCases.run();
        System.out.println(total);
    }
}
