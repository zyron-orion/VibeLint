package bench;

import java.util.List;
import java.util.function.Function;

// Reviewed cyclomatic-complexity cases (threshold: strictly above 10).
public class Complexity {
    public static int oneIf(int a) {
        if (a > 0) {
            return 1;
        }
        return 0;
    }

    public static int switchCases(String cmd) {
        switch (cmd) {
            case "a":
                return 1;
            case "b":
            case "c":
                return 2;
            default:
                return 0;
        }
    }

    public static int switchNestedIf(int a) {
        switch (a) {
            case 1:
                if (a > 0) {
                    return 1;
                }
                return 2;
            default:
                return 0;
        }
    }

    public static int switchArrow(int a) {
        return switch (a) {
            case 1 -> {
                if (a > 0) {
                    yield 1;
                }
                yield 2;
            }
            case 2, 3 -> 3;
            default -> 0;
        };
    }

    public static int switchExprAssign(int a) {
        int r;
        switch (a) {
            case 1:
                r = a > 0 ? 1 : 2;
                break;
            default:
                r = 0;
        }
        return r;
    }

    public static int loops(int n) {
        int total = 0;
        for (int i = 0; i < n; i++) {
            total += i;
        }
        for (int v : new int[] {1, 2}) {
            total += v;
        }
        while (total > 100) {
            total--;
        }
        do {
            total++;
        } while (total < 5);
        return total;
    }

    public static boolean boolOps(boolean a, boolean b, boolean c) {
        return a && b || c;
    }

    public static int ternary(int a) {
        return a > 0 ? 1 : 0;
    }

    public static int tryCatch(String s) {
        try {
            return Integer.parseInt(s);
        } catch (NumberFormatException e) {
            return 1;
        } catch (RuntimeException e) {
            return 2;
        }
    }

    public static int lambdaInside(int a, List<Integer> xs) {
        Function<Integer, Integer> f = x -> x > 0 ? 1 : 0;
        if (a > 0) {
            return f.apply(a);
        }
        return 0;
    }

    public static int anonymousClass(int a) {
        Function<Integer, Integer> f = new Function<Integer, Integer>() {
            @Override
            public Integer apply(Integer x) {
                if (x > 0) {
                    return 1;
                }
                return 0;
            }
        };
        if (a > 0) {
            return f.apply(a);
        }
        return 0;
    }

    public static int nestedSwitch(int a) {
        switch (a) {
            case 1:
                switch (a) {
                    case 2:
                        return 1;
                    default:
                        return 0;
                }
            default:
                return 0;
        }
    }

    public static int atLimit(int n) {
        int score = 0;
        if (n == 0) { score += 1; }
        if (n == 1) { score += 1; }
        if (n == 2) { score += 1; }
        if (n == 3) { score += 1; }
        if (n == 4) { score += 1; }
        if (n == 5) { score += 1; }
        if (n == 6) { score += 1; }
        if (n == 7) { score += 1; }
        if (n == 8) { score += 1; }
        return score;
    }

    public static int overLimit(int n) {
        int score = 0;
        if (n == 0) { score += 1; }
        if (n == 1) { score += 1; }
        if (n == 2) { score += 1; }
        if (n == 3) { score += 1; }
        if (n == 4) { score += 1; }
        if (n == 5) { score += 1; }
        if (n == 6) { score += 1; }
        if (n == 7) { score += 1; }
        if (n == 8) { score += 1; }
        if (n == 9) { score += 1; }
        return score;
    }
}
