package hold;

import java.util.function.IntUnaryOperator;

public class HoldoutDead {
    private static int unusedPrivate(int x) {
        return x + 1;
    }

    private static int usedPrivate(int x) {
        return x * 2;
    }

    private static int callbackPrivate(int x) {
        return x + 3;
    }

    private static int selfRecursive(int n) {
        if (n <= 0) {
            return 0;
        }
        return selfRecursive(n - 1);
    }

    public static int publicUnused() {
        return 4;
    }

    public static int deadRun() {
        IntUnaryOperator op = HoldoutDead::callbackPrivate;
        return usedPrivate(2) + op.applyAsInt(2);
    }
}
