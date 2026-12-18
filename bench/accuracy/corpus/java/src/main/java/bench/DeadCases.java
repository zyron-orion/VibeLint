package bench;

import java.util.function.IntUnaryOperator;

// Reviewed unused-symbol cases (private methods).
public class DeadCases {
    private static int unusedPrivate() {
        return 1;
    }

    private static int usedPrivate() {
        return 2;
    }

    private static int callbackPrivate(int value) {
        return value * 3;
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

    public static int run() {
        IntUnaryOperator op = DeadCases::callbackPrivate;
        return usedPrivate() + op.applyAsInt(5);
    }
}
