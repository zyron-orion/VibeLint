package hold;

// Holdout complexity cases (threshold strictly above 10).
public class HoldoutComplexity {
    public static int ternaryChoice(boolean flag) {
        return flag ? 1 : 0;
    }

    public static int loopAndBranch(int n) {
        int total = 0;
        for (int i = 0; i < n; i++) {
            if (i % 2 == 0) {
                total += i;
            }
        }
        while (total > 100) {
            total--;
        }
        return total;
    }

    public static int boundaryAtLimit(int n) {
        int score = 0;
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

    public static int boundaryOverLimit(int n) {
        int score = 0;
        if (n == 1) { score += 1; }
        if (n == 2) { score += 1; }
        if (n == 3) { score += 1; }
        if (n == 4) { score += 1; }
        if (n == 5) { score += 1; }
        if (n == 6) { score += 1; }
        if (n == 7) { score += 1; }
        if (n == 8) { score += 1; }
        if (n == 9) { score += 1; }
        if (n == 10) { score += 1; }
        return score;
    }
}
